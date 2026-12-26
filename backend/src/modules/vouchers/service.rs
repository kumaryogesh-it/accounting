use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;
use validator::Validate;

use crate::common::{
    billing::{next_document_number_tx, resolve_org_account_tx, resolve_org_fx, SequenceKind},
    context::AuthContext,
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::modules::{
    accounts_payable::{model::PayBillRequest, service::AccountsPayableService},
    accounts_receivable::{model::RecordInvoicePaymentRequest, service::AccountsReceivableService},
    audit::{model::AuditEvent, service::AuditService},
    journal_entries::{
        model::JournalLineInput,
        service::{JournalService, SystemJournalParams},
    },
    rbac::service::RbacService,
};

use super::model::{CreatePaymentVoucherRequest, PaymentVoucher, PaymentVoucherFilter};

pub struct VouchersService;

impl VouchersService {
    /// Lists incoming customer receipts and outgoing supplier/direct payment vouchers.
    pub async fn list_payment_vouchers(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: PaymentVoucherFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<PaymentVoucher>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "payment:read").await?;
        let (page, per_page, offset) = pagination.normalized();

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM payments p
            LEFT JOIN invoices inv ON inv.id = p.invoice_id
            LEFT JOIN bills b ON b.id = p.bill_id
            WHERE p.tenant_id = $1 AND p.organization_id = $2
              AND ($3::text IS NULL OR p.payment_type = $3)
              AND ($4::uuid IS NULL OR COALESCE(p.customer_id, inv.customer_id) = $4)
              AND ($5::uuid IS NULL OR COALESCE(p.supplier_id, b.supplier_id) = $5)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.payment_type)
        .bind(filter.customer_id)
        .bind(filter.supplier_id)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, PaymentVoucher>(
            r#"
            SELECT p.id, p.tenant_id, p.organization_id, p.payment_number, p.payment_type,
                   p.invoice_id, inv.invoice_number,
                   p.bill_id, b.bill_number,
                   COALESCE(p.customer_id, inv.customer_id) AS customer_id,
                   c.name AS customer_name,
                   COALESCE(p.supplier_id, b.supplier_id) AS supplier_id,
                   s.name AS supplier_name,
                   p.payment_date, p.currency_code, p.exchange_rate, p.amount, p.functional_amount,
                   p.payment_method, p.reference, p.notes,
                   p.cash_account_id, ca.code AS cash_account_code, ca.name AS cash_account_name,
                   p.offset_account_id, oa.code AS offset_account_code, oa.name AS offset_account_name,
                   p.journal_entry_id, p.created_by, p.created_at
            FROM payments p
            JOIN chart_of_accounts ca ON ca.id = p.cash_account_id
            LEFT JOIN chart_of_accounts oa ON oa.id = p.offset_account_id
            LEFT JOIN invoices inv ON inv.id = p.invoice_id
            LEFT JOIN bills b ON b.id = p.bill_id
            LEFT JOIN customers c ON c.id = COALESCE(p.customer_id, inv.customer_id)
            LEFT JOIN suppliers s ON s.id = COALESCE(p.supplier_id, b.supplier_id)
            WHERE p.tenant_id = $1 AND p.organization_id = $2
              AND ($3::text IS NULL OR p.payment_type = $3)
              AND ($4::uuid IS NULL OR COALESCE(p.customer_id, inv.customer_id) = $4)
              AND ($5::uuid IS NULL OR COALESCE(p.supplier_id, b.supplier_id) = $5)
            ORDER BY p.payment_date DESC, p.created_at DESC
            LIMIT $6 OFFSET $7
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.payment_type)
        .bind(filter.customer_id)
        .bind(filter.supplier_id)
        .bind(per_page)
        .bind(offset)
        .fetch_all(pool)
        .await?;

        Ok(PaginatedResponse {
            items,
            page,
            per_page,
            total: total.0,
        })
    }

    /// Creates an outgoing Payment (`supplier_payment`) or incoming Receipt (`customer_receipt`).
    /// - If `bill_id` or `invoice_id` is provided, delegates to `AccountsPayableService::pay_bill`
    ///   or `AccountsReceivableService::record_payment` so bill/invoice balances stay exact.
    /// - Otherwise posts a standalone balanced GL voucher (advance to/from party OR direct GL offset).
    pub async fn create_payment_voucher(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreatePaymentVoucherRequest,
    ) -> Result<PaymentVoucher, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "payment:create").await?;

        if req.amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Voucher amount must be greater than zero".to_string(),
            ));
        }

        let ptype = req.payment_type.trim().to_string();
        match ptype.as_str() {
            "supplier_payment" => {
                if req.invoice_id.is_some() || req.customer_id.is_some() {
                    return Err(AppError::Validation(
                        "supplier_payment cannot reference invoice_id or customer_id".to_string(),
                    ));
                }
                if let Some(bill_id) = req.bill_id {
                    let detail = AccountsPayableService::pay_bill(
                        pool,
                        ctx,
                        org_id,
                        bill_id,
                        PayBillRequest {
                            payment_date: req.payment_date,
                            amount: req.amount,
                            cash_account_id: req.cash_account_id,
                            exchange_rate: req.exchange_rate,
                            payment_method: req.payment_method,
                            reference: req.reference,
                            notes: req.notes,
                        },
                    )
                    .await?;
                    let payment = detail.payments.into_iter().next().ok_or_else(|| {
                        AppError::Internal("Expected created bill payment record".to_string())
                    })?;
                    return Self::fetch_voucher_by_id(pool, ctx.tenant_id, org_id, payment.id)
                        .await;
                }

                Self::create_standalone_payment_or_receipt(pool, ctx, org_id, &ptype, req).await
            }
            "customer_receipt" => {
                if req.bill_id.is_some() || req.supplier_id.is_some() {
                    return Err(AppError::Validation(
                        "customer_receipt cannot reference bill_id or supplier_id".to_string(),
                    ));
                }
                if let Some(invoice_id) = req.invoice_id {
                    let detail = AccountsReceivableService::record_payment(
                        pool,
                        ctx,
                        org_id,
                        invoice_id,
                        RecordInvoicePaymentRequest {
                            payment_date: req.payment_date,
                            amount: req.amount,
                            cash_account_id: req.cash_account_id,
                            exchange_rate: req.exchange_rate,
                            payment_method: req.payment_method,
                            reference: req.reference,
                            notes: req.notes,
                        },
                    )
                    .await?;
                    let payment = detail.payments.into_iter().next().ok_or_else(|| {
                        AppError::Internal("Expected created customer receipt record".to_string())
                    })?;
                    return Self::fetch_voucher_by_id(pool, ctx.tenant_id, org_id, payment.id)
                        .await;
                }

                Self::create_standalone_payment_or_receipt(pool, ctx, org_id, &ptype, req).await
            }
            other => Err(AppError::Validation(format!(
                "Invalid payment_type '{}' (expected 'supplier_payment' or 'customer_receipt')",
                other
            ))),
        }
    }

    async fn create_standalone_payment_or_receipt(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        ptype: &str,
        req: CreatePaymentVoucherRequest,
    ) -> Result<PaymentVoucher, AppError> {
        let is_receipt = ptype == "customer_receipt";
        let (party_name, party_ccy, party_ctrl): (Option<String>, Option<String>, Option<Uuid>) =
            if is_receipt {
                if let Some(cid) = req.customer_id {
                    let c = AccountsReceivableService::get_customer(pool, ctx, org_id, cid).await?;
                    (Some(c.name), c.currency_code, c.receivable_account_id)
                } else {
                    if req.offset_account_id.is_none() {
                        return Err(AppError::Validation(
                            "Provide either invoice_id, customer_id, or offset_account_id for a receipt voucher"
                                .to_string(),
                        ));
                    }
                    (None, None, None)
                }
            } else if let Some(sid) = req.supplier_id {
                let s = AccountsPayableService::get_supplier(pool, ctx, org_id, sid).await?;
                (Some(s.name), s.currency_code, s.payable_account_id)
            } else {
                if req.offset_account_id.is_none() {
                    return Err(AppError::Validation(
                        "Provide either bill_id, supplier_id, or offset_account_id for a payment voucher"
                            .to_string(),
                    ));
                }
                (None, None, None)
            };

        let req_ccy = req.currency_code.clone().or(party_ccy);
        let (_fn_ccy, doc_ccy, fx_rate, _tx_dp, fn_dp) = resolve_org_fx(
            pool,
            ctx.tenant_id,
            org_id,
            req_ccy.as_deref(),
            req.payment_date,
            req.exchange_rate,
        )
        .await?;
        let functional_amount = (req.amount * fx_rate).round_dp(fn_dp);

        let mut tx = pool.begin().await?;
        let cash_account_id = resolve_org_account_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.cash_account_id,
            "1010",
            "Cash and Cash Equivalents",
        )
        .await?;

        let offset_account_id = resolve_org_account_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.offset_account_id.or(party_ctrl),
            if is_receipt { "1100" } else { "2010" },
            if is_receipt {
                "Receipt Offset Account"
            } else {
                "Payment Offset Account"
            },
        )
        .await?;

        if cash_account_id == offset_account_id {
            return Err(AppError::Validation(
                "Cash/Bank account and offset account cannot be identical".to_string(),
            ));
        }

        let seq_kind = if is_receipt {
            SequenceKind::Receipt
        } else {
            SequenceKind::Payment
        };
        let voucher_number =
            next_document_number_tx(&mut tx, seq_kind, org_id, req.payment_date).await?;
        let method = req
            .payment_method
            .unwrap_or_else(|| "bank_transfer".to_string())
            .trim()
            .to_lowercase();

        let desc_target = party_name.as_deref().unwrap_or("Direct GL Voucher");
        let journal_desc = if is_receipt {
            format!("Receipt Voucher {} ({})", voucher_number, desc_target)
        } else {
            format!("Payment Voucher {} ({})", voucher_number, desc_target)
        };

        let lines = if is_receipt {
            vec![
                JournalLineInput {
                    account_id: cash_account_id,
                    description: Some(format!("Receipt {} ({})", voucher_number, desc_target)),
                    debit_amount: req.amount,
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: offset_account_id,
                    description: Some(format!("Credit {} ({})", voucher_number, desc_target)),
                    debit_amount: Decimal::ZERO,
                    credit_amount: req.amount,
                },
            ]
        } else {
            vec![
                JournalLineInput {
                    account_id: offset_account_id,
                    description: Some(format!("Payment {} ({})", voucher_number, desc_target)),
                    debit_amount: req.amount,
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: cash_account_id,
                    description: Some(format!("Disbursement {} ({})", voucher_number, desc_target)),
                    debit_amount: Decimal::ZERO,
                    credit_amount: req.amount,
                },
            ]
        };

        let journal_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: req.payment_date,
                posting_date: req.payment_date,
                currency_code: doc_ccy.clone(),
                exchange_rate: fx_rate,
                exchange_rate_date: Some(req.payment_date),
                exchange_rate_source: if is_receipt {
                    "receipt_voucher".to_string()
                } else {
                    "payment_voucher".to_string()
                },
                reference_number: Some(voucher_number.clone()),
                description: journal_desc,
                source_type: if is_receipt {
                    "receipt_voucher".to_string()
                } else {
                    "payment_voucher".to_string()
                },
                source_id: org_id,
                lines,
            },
        )
        .await?;

        let payment_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO payments (
                tenant_id, organization_id, payment_number, payment_type,
                customer_id, supplier_id, offset_account_id,
                payment_date, currency_code, exchange_rate, amount, functional_amount,
                payment_method, reference, notes, cash_account_id, journal_entry_id, created_by
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18
            )
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&voucher_number)
        .bind(ptype)
        .bind(req.customer_id)
        .bind(req.supplier_id)
        .bind(Some(offset_account_id))
        .bind(req.payment_date)
        .bind(&doc_ccy)
        .bind(fx_rate)
        .bind(req.amount)
        .bind(functional_amount)
        .bind(&method)
        .bind(req.reference.as_deref().map(str::trim))
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(cash_account_id)
        .bind(journal_id)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: if is_receipt {
                    "receipt.voucher_created"
                } else {
                    "payment.voucher_created"
                },
                resource_type: "payment",
                resource_id: Some(payment_id),
                previous_values: None,
                new_values: Some(json!({
                    "payment_number": voucher_number,
                    "payment_type": ptype,
                    "amount": req.amount.to_string(),
                    "currency_code": doc_ccy,
                    "journal_entry_id": journal_id
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_voucher_by_id(pool, ctx.tenant_id, org_id, payment_id).await
    }

    async fn fetch_voucher_by_id(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        payment_id: Uuid,
    ) -> Result<PaymentVoucher, AppError> {
        sqlx::query_as::<_, PaymentVoucher>(
            r#"
            SELECT p.id, p.tenant_id, p.organization_id, p.payment_number, p.payment_type,
                   p.invoice_id, inv.invoice_number,
                   p.bill_id, b.bill_number,
                   COALESCE(p.customer_id, inv.customer_id) AS customer_id,
                   c.name AS customer_name,
                   COALESCE(p.supplier_id, b.supplier_id) AS supplier_id,
                   s.name AS supplier_name,
                   p.payment_date, p.currency_code, p.exchange_rate, p.amount, p.functional_amount,
                   p.payment_method, p.reference, p.notes,
                   p.cash_account_id, ca.code AS cash_account_code, ca.name AS cash_account_name,
                   p.offset_account_id, oa.code AS offset_account_code, oa.name AS offset_account_name,
                   p.journal_entry_id, p.created_by, p.created_at
            FROM payments p
            JOIN chart_of_accounts ca ON ca.id = p.cash_account_id
            LEFT JOIN chart_of_accounts oa ON oa.id = p.offset_account_id
            LEFT JOIN invoices inv ON inv.id = p.invoice_id
            LEFT JOIN bills b ON b.id = p.bill_id
            LEFT JOIN customers c ON c.id = COALESCE(p.customer_id, inv.customer_id)
            LEFT JOIN suppliers s ON s.id = COALESCE(p.supplier_id, b.supplier_id)
            WHERE p.id = $1 AND p.tenant_id = $2 AND p.organization_id = $3
            "#,
        )
        .bind(payment_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Payment voucher not found".to_string()))
    }
}
