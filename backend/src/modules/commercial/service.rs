use chrono::{Duration, NaiveDate};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::common::{
    billing::{
        compute_billing_totals, next_document_number_tx, resolve_org_account_tx, resolve_org_fx,
        BillingLineInput, ComputedBillingLine, SequenceKind,
    },
    context::AuthContext,
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::modules::{
    accounts_payable::{model::BillDetail, service::AccountsPayableService},
    accounts_receivable::{model::InvoiceDetail, service::AccountsReceivableService},
    audit::{model::AuditEvent, service::AuditService},
    journal_entries::{
        model::JournalLineInput,
        service::{JournalService, SystemJournalParams},
    },
    rbac::service::RbacService,
    taxation::service::TaxationService,
};

use super::model::{
    ApplyCreditNoteRequest, ApplyDebitNoteRequest, CreateCreditNoteRequest, CreateDebitNoteRequest,
    CreatePurchaseOrderRequest, CreateQuoteRequest, CreditNote, CreditNoteApplication,
    CreditNoteDetail, CreditNoteFilter, CreditNoteLine, DebitNote, DebitNoteApplication,
    DebitNoteDetail, DebitNoteFilter, DebitNoteLine, PurchaseOrder, PurchaseOrderDetail,
    PurchaseOrderFilter, PurchaseOrderLine, Quote, QuoteDetail, QuoteFilter, QuoteLine,
};

pub struct CommercialService;

impl CommercialService {
    // =========================================================================
    // Sales Quotes / Estimates
    // =========================================================================

    pub async fn list_quotes(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: QuoteFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<Quote>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "quote:read").await?;
        let (page, per_page, offset) = pagination.normalized();

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM quotes
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::text IS NULL OR status = $3)
              AND ($4::uuid IS NULL OR customer_id = $4)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.status)
        .bind(filter.customer_id)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, Quote>(
            r#"
            SELECT q.id, q.tenant_id, q.organization_id, q.customer_id, c.name AS customer_name,
                   q.quote_number, q.reference_number, q.issue_date, q.expiry_date,
                   q.currency_code, q.exchange_rate, q.subtotal, q.tax_total, q.total_amount,
                   q.functional_total, q.status, q.notes, q.converted_invoice_id,
                   q.created_by, q.sent_at, q.accepted_at, q.created_at, q.updated_at
            FROM quotes q
            JOIN customers c ON c.id = q.customer_id
            WHERE q.tenant_id = $1 AND q.organization_id = $2
              AND ($3::text IS NULL OR q.status = $3)
              AND ($4::uuid IS NULL OR q.customer_id = $4)
            ORDER BY q.issue_date DESC, q.created_at DESC
            LIMIT $5 OFFSET $6
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.status)
        .bind(filter.customer_id)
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

    pub async fn get_quote(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        quote_id: Uuid,
    ) -> Result<QuoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "quote:read").await?;
        Self::fetch_quote_detail(pool, ctx.tenant_id, org_id, quote_id).await
    }

    pub async fn create_quote(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateQuoteRequest,
    ) -> Result<QuoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "quote:manage").await?;

        let customer =
            AccountsReceivableService::get_customer(pool, ctx, org_id, req.customer_id).await?;
        let expiry_date = req
            .expiry_date
            .unwrap_or_else(|| req.issue_date + Duration::days(30));
        if expiry_date < req.issue_date {
            return Err(AppError::Validation(
                "expiry_date cannot be before issue_date".to_string(),
            ));
        }

        let req_ccy = req
            .currency_code
            .clone()
            .or_else(|| customer.currency_code.clone());
        let (_fn_ccy, doc_ccy, fx_rate, tx_dp, fn_dp) = resolve_org_fx(
            pool,
            ctx.tenant_id,
            org_id,
            req_ccy.as_deref(),
            req.issue_date,
            req.exchange_rate,
        )
        .await?;

        let mut tx = pool.begin().await?;
        let mut line_meta = Vec::with_capacity(req.lines.len());
        let mut billing_inputs = Vec::with_capacity(req.lines.len());
        for l in &req.lines {
            let rate = if let Some(tid) = l.tax_code_id {
                TaxationService::resolve_effective_rate_tx(
                    &mut tx,
                    ctx.tenant_id,
                    org_id,
                    tid,
                    req.issue_date,
                    false,
                )
                .await?
                .0
            } else {
                l.tax_rate
            };
            if let Some(item_id) = l.inventory_item_id {
                Self::verify_inventory_item_tx(&mut tx, ctx.tenant_id, org_id, item_id).await?;
            }
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(l.revenue_account_id),
                "4010",
                "Revenue",
            )
            .await?;

            line_meta.push((l.tax_code_id, l.inventory_item_id));
            billing_inputs.push(BillingLineInput {
                description: l.description.clone(),
                quantity: l.quantity,
                unit_price: l.unit_price,
                tax_rate: rate,
                account_id: l.revenue_account_id,
            });
        }

        let totals = compute_billing_totals(&billing_inputs, fx_rate, tx_dp, fn_dp)?;
        let quote_number =
            next_document_number_tx(&mut tx, SequenceKind::Quote, org_id, req.issue_date).await?;

        let quote_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO quotes (
                tenant_id, organization_id, customer_id, quote_number, reference_number,
                issue_date, expiry_date, currency_code, exchange_rate, subtotal, tax_total,
                total_amount, functional_total, status, notes, created_by
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, 'draft', $14, $15
            )
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(customer.id)
        .bind(&quote_number)
        .bind(req.reference_number.as_deref().map(str::trim))
        .bind(req.issue_date)
        .bind(expiry_date)
        .bind(&doc_ccy)
        .bind(fx_rate)
        .bind(totals.subtotal)
        .bind(totals.tax_total)
        .bind(totals.total_amount)
        .bind(totals.functional_total)
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        Self::insert_quote_lines_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            quote_id,
            &totals.lines,
            &line_meta,
        )
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "quote.created",
                resource_type: "quote",
                resource_id: Some(quote_id),
                previous_values: None,
                new_values: Some(json!({
                    "quote_number": quote_number,
                    "total_amount": totals.total_amount.to_string(),
                    "currency_code": doc_ccy
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_quote_detail(pool, ctx.tenant_id, org_id, quote_id).await
    }

    pub async fn transition_quote(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        quote_id: Uuid,
        action: &str,
    ) -> Result<QuoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "quote:manage").await?;

        let mut tx = pool.begin().await?;
        let quote =
            Self::fetch_quote_for_update_tx(&mut tx, ctx.tenant_id, org_id, quote_id).await?;
        let prev_status = quote.status.clone();

        let next_status = match (action, prev_status.as_str()) {
            ("send", "draft") => "sent",
            ("accept", "draft" | "sent") => "accepted",
            ("decline", "draft" | "sent") => "declined",
            _ => {
                return Err(AppError::Conflict(format!(
                    "Cannot '{}' quote from status '{}'",
                    action, prev_status
                )))
            }
        };

        sqlx::query(
            r#"
            UPDATE quotes
            SET status = $4,
                sent_at = CASE WHEN $5 = 'send' THEN NOW() ELSE sent_at END,
                accepted_at = CASE WHEN $5 = 'accept' THEN NOW() ELSE accepted_at END
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(quote_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(next_status)
        .bind(action)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: match action {
                    "send" => "quote.sent",
                    "accept" => "quote.accepted",
                    _ => "quote.declined",
                },
                resource_type: "quote",
                resource_id: Some(quote_id),
                previous_values: Some(json!({ "status": prev_status })),
                new_values: Some(json!({ "status": next_status })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_quote_detail(pool, ctx.tenant_id, org_id, quote_id).await
    }

    /// Converts an accepted/sent/draft sales quote into a draft Sales Invoice atomically.
    pub async fn convert_quote_to_invoice(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        quote_id: Uuid,
        issue_date: Option<NaiveDate>,
    ) -> Result<InvoiceDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "quote:manage").await?;
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:create").await?;

        let mut tx = pool.begin().await?;
        let quote =
            Self::fetch_quote_for_update_tx(&mut tx, ctx.tenant_id, org_id, quote_id).await?;
        if !matches!(quote.status.as_str(), "draft" | "sent" | "accepted") {
            return Err(AppError::Conflict(format!(
                "Cannot convert quote with status '{}' to an invoice",
                quote.status
            )));
        }
        let q_lines = Self::fetch_quote_lines_tx(&mut tx, quote_id).await?;
        if q_lines.is_empty() {
            return Err(AppError::Validation(
                "Quote has no lines to convert".to_string(),
            ));
        }

        let cust_terms: i32 = sqlx::query_scalar(
            "SELECT payment_terms_days FROM customers WHERE id = $1 AND tenant_id = $2",
        )
        .bind(quote.customer_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;
        let cust_ar: Option<Uuid> = sqlx::query_scalar(
            "SELECT receivable_account_id FROM customers WHERE id = $1 AND tenant_id = $2",
        )
        .bind(quote.customer_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;

        let inv_issue = issue_date.unwrap_or(quote.issue_date);
        let inv_due = inv_issue + Duration::days(i64::from(cust_terms.max(0)));
        let invoice_number =
            next_document_number_tx(&mut tx, SequenceKind::Invoice, org_id, inv_issue).await?;

        let invoice_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO invoices (
                tenant_id, organization_id, customer_id, invoice_number, reference_number,
                issue_date, due_date, currency_code, exchange_rate, subtotal, tax_total,
                total_amount, functional_total, status, notes, receivable_account_id,
                quote_id, created_by
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, 'draft', $14, $15, $16, $17
            )
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(quote.customer_id)
        .bind(&invoice_number)
        .bind(
            quote
                .reference_number
                .clone()
                .or_else(|| Some(quote.quote_number.clone())),
        )
        .bind(inv_issue)
        .bind(inv_due)
        .bind(&quote.currency_code)
        .bind(quote.exchange_rate)
        .bind(quote.subtotal)
        .bind(quote.tax_total)
        .bind(quote.total_amount)
        .bind(quote.functional_total)
        .bind(if quote.notes.is_empty() {
            format!("Converted from Quote {}", quote.quote_number)
        } else {
            quote.notes.clone()
        })
        .bind(cust_ar)
        .bind(quote.id)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        for l in &q_lines {
            sqlx::query(
                r#"
                INSERT INTO invoice_lines (
                    tenant_id, organization_id, invoice_id, line_number, description,
                    quantity, unit_price, tax_rate, tax_code_id, line_subtotal,
                    tax_amount, line_total, revenue_account_id, inventory_item_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(invoice_id)
            .bind(l.line_number)
            .bind(&l.description)
            .bind(l.quantity)
            .bind(l.unit_price)
            .bind(l.tax_rate)
            .bind(l.tax_code_id)
            .bind(l.line_subtotal)
            .bind(l.tax_amount)
            .bind(l.line_total)
            .bind(l.revenue_account_id)
            .bind(l.inventory_item_id)
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query(
            r#"
            UPDATE quotes
            SET status = 'converted', converted_invoice_id = $4,
                accepted_at = COALESCE(accepted_at, NOW())
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(quote.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(invoice_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "quote.converted_to_invoice",
                resource_type: "quote",
                resource_id: Some(quote.id),
                previous_values: Some(json!({ "status": quote.status })),
                new_values: Some(json!({
                    "status": "converted",
                    "invoice_id": invoice_id,
                    "invoice_number": invoice_number
                })),
            },
        )
        .await?;

        tx.commit().await?;
        AccountsReceivableService::get_invoice(pool, ctx, org_id, invoice_id).await
    }

    // =========================================================================
    // Purchase Orders
    // =========================================================================

    pub async fn list_purchase_orders(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: PurchaseOrderFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<PurchaseOrder>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "purchase_order:read").await?;
        let (page, per_page, offset) = pagination.normalized();

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM purchase_orders
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::text IS NULL OR status = $3)
              AND ($4::uuid IS NULL OR supplier_id = $4)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.status)
        .bind(filter.supplier_id)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, PurchaseOrder>(
            r#"
            SELECT po.id, po.tenant_id, po.organization_id, po.supplier_id, s.name AS supplier_name,
                   po.po_number, po.reference_number, po.issue_date, po.expected_date,
                   po.currency_code, po.exchange_rate, po.subtotal, po.tax_total, po.total_amount,
                   po.functional_total, po.status, po.notes, po.converted_bill_id,
                   po.created_by, po.approved_by, po.approved_at, po.created_at, po.updated_at
            FROM purchase_orders po
            JOIN suppliers s ON s.id = po.supplier_id
            WHERE po.tenant_id = $1 AND po.organization_id = $2
              AND ($3::text IS NULL OR po.status = $3)
              AND ($4::uuid IS NULL OR po.supplier_id = $4)
            ORDER BY po.issue_date DESC, po.created_at DESC
            LIMIT $5 OFFSET $6
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.status)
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

    pub async fn get_purchase_order(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        po_id: Uuid,
    ) -> Result<PurchaseOrderDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "purchase_order:read").await?;
        Self::fetch_po_detail(pool, ctx.tenant_id, org_id, po_id).await
    }

    pub async fn create_purchase_order(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreatePurchaseOrderRequest,
    ) -> Result<PurchaseOrderDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "purchase_order:manage").await?;

        let supplier =
            AccountsPayableService::get_supplier(pool, ctx, org_id, req.supplier_id).await?;
        let expected_date = req
            .expected_date
            .unwrap_or_else(|| req.issue_date + Duration::days(14));
        if expected_date < req.issue_date {
            return Err(AppError::Validation(
                "expected_date cannot be before issue_date".to_string(),
            ));
        }

        let req_ccy = req
            .currency_code
            .clone()
            .or_else(|| supplier.currency_code.clone());
        let (_fn_ccy, doc_ccy, fx_rate, tx_dp, fn_dp) = resolve_org_fx(
            pool,
            ctx.tenant_id,
            org_id,
            req_ccy.as_deref(),
            req.issue_date,
            req.exchange_rate,
        )
        .await?;

        let mut tx = pool.begin().await?;
        let mut line_meta = Vec::with_capacity(req.lines.len());
        let mut billing_inputs = Vec::with_capacity(req.lines.len());
        for l in &req.lines {
            let rate = if let Some(tid) = l.tax_code_id {
                TaxationService::resolve_effective_rate_tx(
                    &mut tx,
                    ctx.tenant_id,
                    org_id,
                    tid,
                    req.issue_date,
                    false,
                )
                .await?
                .0
            } else {
                l.tax_rate
            };
            if let Some(item_id) = l.inventory_item_id {
                Self::verify_inventory_item_tx(&mut tx, ctx.tenant_id, org_id, item_id).await?;
            }
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(l.expense_account_id),
                "6030",
                "Expense",
            )
            .await?;

            line_meta.push((l.tax_code_id, l.inventory_item_id));
            billing_inputs.push(BillingLineInput {
                description: l.description.clone(),
                quantity: l.quantity,
                unit_price: l.unit_price,
                tax_rate: rate,
                account_id: l.expense_account_id,
            });
        }

        let totals = compute_billing_totals(&billing_inputs, fx_rate, tx_dp, fn_dp)?;
        let po_number =
            next_document_number_tx(&mut tx, SequenceKind::PurchaseOrder, org_id, req.issue_date)
                .await?;

        let po_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO purchase_orders (
                tenant_id, organization_id, supplier_id, po_number, reference_number,
                issue_date, expected_date, currency_code, exchange_rate, subtotal, tax_total,
                total_amount, functional_total, status, notes, created_by
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, 'draft', $14, $15
            )
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(supplier.id)
        .bind(&po_number)
        .bind(req.reference_number.as_deref().map(str::trim))
        .bind(req.issue_date)
        .bind(expected_date)
        .bind(&doc_ccy)
        .bind(fx_rate)
        .bind(totals.subtotal)
        .bind(totals.tax_total)
        .bind(totals.total_amount)
        .bind(totals.functional_total)
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        Self::insert_po_lines_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            po_id,
            &totals.lines,
            &line_meta,
        )
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "purchase_order.created",
                resource_type: "purchase_order",
                resource_id: Some(po_id),
                previous_values: None,
                new_values: Some(json!({
                    "po_number": po_number,
                    "total_amount": totals.total_amount.to_string(),
                    "currency_code": doc_ccy
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_po_detail(pool, ctx.tenant_id, org_id, po_id).await
    }

    pub async fn approve_purchase_order(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        po_id: Uuid,
    ) -> Result<PurchaseOrderDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "purchase_order:approve").await?;

        let mut tx = pool.begin().await?;
        let po = Self::fetch_po_for_update_tx(&mut tx, ctx.tenant_id, org_id, po_id).await?;
        if !matches!(po.status.as_str(), "draft" | "sent") {
            return Err(AppError::Conflict(format!(
                "Only draft or sent purchase orders can be approved (status: '{}')",
                po.status
            )));
        }

        sqlx::query(
            r#"
            UPDATE purchase_orders
            SET status = 'approved', approved_by = $4, approved_at = NOW()
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(po_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "purchase_order.approved",
                resource_type: "purchase_order",
                resource_id: Some(po_id),
                previous_values: Some(json!({ "status": po.status })),
                new_values: Some(json!({ "status": "approved" })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_po_detail(pool, ctx.tenant_id, org_id, po_id).await
    }

    pub async fn cancel_purchase_order(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        po_id: Uuid,
    ) -> Result<PurchaseOrderDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "purchase_order:manage").await?;

        let mut tx = pool.begin().await?;
        let po = Self::fetch_po_for_update_tx(&mut tx, ctx.tenant_id, org_id, po_id).await?;
        if matches!(po.status.as_str(), "converted" | "cancelled") {
            return Err(AppError::Conflict(format!(
                "Cannot cancel purchase order with status '{}'",
                po.status
            )));
        }

        sqlx::query(
            "UPDATE purchase_orders SET status = 'cancelled' WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(po_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "purchase_order.cancelled",
                resource_type: "purchase_order",
                resource_id: Some(po_id),
                previous_values: Some(json!({ "status": po.status })),
                new_values: Some(json!({ "status": "cancelled" })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_po_detail(pool, ctx.tenant_id, org_id, po_id).await
    }

    /// Converts an approved/draft/sent Purchase Order into a draft Supplier Bill atomically.
    pub async fn convert_po_to_bill(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        po_id: Uuid,
        issue_date: Option<NaiveDate>,
    ) -> Result<BillDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "purchase_order:manage").await?;
        RbacService::require_permission(pool, ctx, Some(org_id), "bill:create").await?;

        let mut tx = pool.begin().await?;
        let po = Self::fetch_po_for_update_tx(&mut tx, ctx.tenant_id, org_id, po_id).await?;
        if !matches!(
            po.status.as_str(),
            "draft" | "sent" | "approved" | "received"
        ) {
            return Err(AppError::Conflict(format!(
                "Cannot convert purchase order with status '{}' to a bill",
                po.status
            )));
        }
        let po_lines = Self::fetch_po_lines_tx(&mut tx, po_id).await?;
        if po_lines.is_empty() {
            return Err(AppError::Validation(
                "Purchase order has no lines to convert".to_string(),
            ));
        }

        let (sup_terms, sup_ap): (i32, Option<Uuid>) = sqlx::query_as(
            "SELECT payment_terms_days, payable_account_id FROM suppliers WHERE id = $1 AND tenant_id = $2",
        )
        .bind(po.supplier_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;

        let bill_issue = issue_date.unwrap_or(po.issue_date);
        let bill_due = bill_issue + Duration::days(i64::from(sup_terms.max(0)));
        let bill_number =
            next_document_number_tx(&mut tx, SequenceKind::Bill, org_id, bill_issue).await?;

        let bill_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO bills (
                tenant_id, organization_id, supplier_id, bill_number, supplier_invoice_number,
                issue_date, due_date, currency_code, exchange_rate, subtotal, tax_total,
                total_amount, functional_total, status, notes, payable_account_id,
                purchase_order_id, created_by
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, 'draft', $14, $15, $16, $17
            )
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(po.supplier_id)
        .bind(&bill_number)
        .bind(
            po.reference_number
                .clone()
                .or_else(|| Some(po.po_number.clone())),
        )
        .bind(bill_issue)
        .bind(bill_due)
        .bind(&po.currency_code)
        .bind(po.exchange_rate)
        .bind(po.subtotal)
        .bind(po.tax_total)
        .bind(po.total_amount)
        .bind(po.functional_total)
        .bind(if po.notes.is_empty() {
            format!("Converted from Purchase Order {}", po.po_number)
        } else {
            po.notes.clone()
        })
        .bind(sup_ap)
        .bind(po.id)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        for l in &po_lines {
            sqlx::query(
                r#"
                INSERT INTO bill_lines (
                    tenant_id, organization_id, bill_id, line_number, description,
                    quantity, unit_price, tax_rate, tax_code_id, line_subtotal,
                    tax_amount, line_total, expense_account_id, inventory_item_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(bill_id)
            .bind(l.line_number)
            .bind(&l.description)
            .bind(l.quantity)
            .bind(l.unit_price)
            .bind(l.tax_rate)
            .bind(l.tax_code_id)
            .bind(l.line_subtotal)
            .bind(l.tax_amount)
            .bind(l.line_total)
            .bind(l.expense_account_id)
            .bind(l.inventory_item_id)
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query(
            r#"
            UPDATE purchase_orders
            SET status = 'converted', converted_bill_id = $4
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(po.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(bill_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "purchase_order.converted_to_bill",
                resource_type: "purchase_order",
                resource_id: Some(po.id),
                previous_values: Some(json!({ "status": po.status })),
                new_values: Some(json!({
                    "status": "converted",
                    "bill_id": bill_id,
                    "bill_number": bill_number
                })),
            },
        )
        .await?;

        tx.commit().await?;
        AccountsPayableService::get_bill(pool, ctx, org_id, bill_id).await
    }

    // =========================================================================
    // Credit Notes (Sales Credit Notes & Vendor Credits)
    // =========================================================================

    pub async fn list_credit_notes(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: CreditNoteFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<CreditNote>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "credit_note:read").await?;
        let (page, per_page, offset) = pagination.normalized();

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM credit_notes
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::text IS NULL OR credit_type = $3)
              AND ($4::text IS NULL OR status = $4)
              AND ($5::uuid IS NULL OR customer_id = $5)
              AND ($6::uuid IS NULL OR supplier_id = $6)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.credit_type)
        .bind(&filter.status)
        .bind(filter.customer_id)
        .bind(filter.supplier_id)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, CreditNote>(
            r#"
            SELECT cn.id, cn.tenant_id, cn.organization_id, cn.credit_type,
                   cn.credit_note_number, cn.customer_id, cn.supplier_id,
                   COALESCE(c.name, s.name, '') AS party_name,
                   cn.invoice_id, cn.bill_id, cn.reference_number, cn.issue_date,
                   cn.currency_code, cn.exchange_rate, cn.subtotal, cn.tax_total,
                   cn.total_amount, cn.amount_applied, cn.functional_total, cn.status,
                   cn.reason, cn.control_account_id, cn.journal_entry_id,
                   cn.created_by, cn.approved_by, cn.approved_at, cn.created_at, cn.updated_at
            FROM credit_notes cn
            LEFT JOIN customers c ON c.id = cn.customer_id
            LEFT JOIN suppliers s ON s.id = cn.supplier_id
            WHERE cn.tenant_id = $1 AND cn.organization_id = $2
              AND ($3::text IS NULL OR cn.credit_type = $3)
              AND ($4::text IS NULL OR cn.status = $4)
              AND ($5::uuid IS NULL OR cn.customer_id = $5)
              AND ($6::uuid IS NULL OR cn.supplier_id = $6)
            ORDER BY cn.issue_date DESC, cn.created_at DESC
            LIMIT $7 OFFSET $8
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.credit_type)
        .bind(&filter.status)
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

    pub async fn get_credit_note(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        cn_id: Uuid,
    ) -> Result<CreditNoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "credit_note:read").await?;
        Self::fetch_credit_note_detail(pool, ctx.tenant_id, org_id, cn_id).await
    }

    pub async fn create_credit_note(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateCreditNoteRequest,
    ) -> Result<CreditNoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "credit_note:manage").await?;

        let credit_type = req.credit_type.trim();
        let (customer_id, supplier_id, party_ccy, party_ctrl): (
            Option<Uuid>,
            Option<Uuid>,
            Option<String>,
            Option<Uuid>,
        ) = match credit_type {
            "sales_credit" => {
                let cid = req.customer_id.ok_or_else(|| {
                    AppError::Validation("customer_id is required for sales_credit".to_string())
                })?;
                if req.supplier_id.is_some() || req.bill_id.is_some() {
                    return Err(AppError::Validation(
                        "sales_credit cannot reference supplier_id or bill_id".to_string(),
                    ));
                }
                let customer =
                    AccountsReceivableService::get_customer(pool, ctx, org_id, cid).await?;
                if let Some(inv_id) = req.invoice_id {
                    let inv =
                        AccountsReceivableService::get_invoice(pool, ctx, org_id, inv_id).await?;
                    if inv.invoice.customer_id != cid {
                        return Err(AppError::Validation(
                            "invoice_id does not belong to customer_id".to_string(),
                        ));
                    }
                }
                (
                    Some(cid),
                    None,
                    customer.currency_code,
                    customer.receivable_account_id,
                )
            }
            "vendor_credit" => {
                let sid = req.supplier_id.ok_or_else(|| {
                    AppError::Validation("supplier_id is required for vendor_credit".to_string())
                })?;
                if req.customer_id.is_some() || req.invoice_id.is_some() {
                    return Err(AppError::Validation(
                        "vendor_credit cannot reference customer_id or invoice_id".to_string(),
                    ));
                }
                let supplier = AccountsPayableService::get_supplier(pool, ctx, org_id, sid).await?;
                if let Some(bill_id) = req.bill_id {
                    let bill = AccountsPayableService::get_bill(pool, ctx, org_id, bill_id).await?;
                    if bill.bill.supplier_id != sid {
                        return Err(AppError::Validation(
                            "bill_id does not belong to supplier_id".to_string(),
                        ));
                    }
                }
                (
                    None,
                    Some(sid),
                    supplier.currency_code,
                    supplier.payable_account_id,
                )
            }
            other => {
                return Err(AppError::Validation(format!(
                    "Invalid credit_type '{}' (expected sales_credit or vendor_credit)",
                    other
                )))
            }
        };

        let req_ccy = req.currency_code.clone().or(party_ccy);
        let (_fn_ccy, doc_ccy, fx_rate, tx_dp, fn_dp) = resolve_org_fx(
            pool,
            ctx.tenant_id,
            org_id,
            req_ccy.as_deref(),
            req.issue_date,
            req.exchange_rate,
        )
        .await?;

        let mut tx = pool.begin().await?;
        let mut line_tax_ids = Vec::with_capacity(req.lines.len());
        let mut billing_inputs = Vec::with_capacity(req.lines.len());
        for l in &req.lines {
            let rate = if let Some(tid) = l.tax_code_id {
                TaxationService::resolve_effective_rate_tx(
                    &mut tx,
                    ctx.tenant_id,
                    org_id,
                    tid,
                    req.issue_date,
                    false,
                )
                .await?
                .0
            } else {
                l.tax_rate
            };
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(l.account_id),
                if credit_type == "sales_credit" {
                    "4010"
                } else {
                    "6030"
                },
                if credit_type == "sales_credit" {
                    "Revenue"
                } else {
                    "Expense"
                },
            )
            .await?;

            line_tax_ids.push(l.tax_code_id);
            billing_inputs.push(BillingLineInput {
                description: l.description.clone(),
                quantity: l.quantity,
                unit_price: l.unit_price,
                tax_rate: rate,
                account_id: l.account_id,
            });
        }

        let totals = compute_billing_totals(&billing_inputs, fx_rate, tx_dp, fn_dp)?;
        let ctrl_id = if let Some(cid) = req.control_account_id {
            Some(
                resolve_org_account_tx(
                    &mut tx,
                    ctx.tenant_id,
                    org_id,
                    Some(cid),
                    if credit_type == "sales_credit" {
                        "1100"
                    } else {
                        "2010"
                    },
                    "Control Account",
                )
                .await?,
            )
        } else {
            party_ctrl
        };

        let cn_number =
            next_document_number_tx(&mut tx, SequenceKind::CreditNote, org_id, req.issue_date)
                .await?;

        let cn_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO credit_notes (
                tenant_id, organization_id, credit_type, credit_note_number,
                customer_id, supplier_id, invoice_id, bill_id, reference_number,
                issue_date, currency_code, exchange_rate, subtotal, tax_total,
                total_amount, functional_total, status, reason, control_account_id, created_by
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16,
                'draft', $17, $18, $19
            )
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(credit_type)
        .bind(&cn_number)
        .bind(customer_id)
        .bind(supplier_id)
        .bind(req.invoice_id)
        .bind(req.bill_id)
        .bind(req.reference_number.as_deref().map(str::trim))
        .bind(req.issue_date)
        .bind(&doc_ccy)
        .bind(fx_rate)
        .bind(totals.subtotal)
        .bind(totals.tax_total)
        .bind(totals.total_amount)
        .bind(totals.functional_total)
        .bind(req.reason.as_deref().unwrap_or("").trim())
        .bind(ctrl_id)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        for (line, tax_code_id) in totals.lines.iter().zip(line_tax_ids.iter()) {
            sqlx::query(
                r#"
                INSERT INTO credit_note_lines (
                    tenant_id, organization_id, credit_note_id, line_number, description,
                    quantity, unit_price, tax_rate, tax_code_id, line_subtotal,
                    tax_amount, line_total, account_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(cn_id)
            .bind(line.line_number)
            .bind(&line.description)
            .bind(line.quantity)
            .bind(line.unit_price)
            .bind(line.tax_rate)
            .bind(*tax_code_id)
            .bind(line.line_subtotal)
            .bind(line.tax_amount)
            .bind(line.line_total)
            .bind(line.account_id)
            .execute(&mut *tx)
            .await?;
        }

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "credit_note.created",
                resource_type: "credit_note",
                resource_id: Some(cn_id),
                previous_values: None,
                new_values: Some(json!({
                    "credit_type": credit_type,
                    "credit_note_number": cn_number,
                    "total_amount": totals.total_amount.to_string()
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_credit_note_detail(pool, ctx.tenant_id, org_id, cn_id).await
    }

    /// Approves a draft credit note and atomically posts its balanced double-entry journal:
    /// - `sales_credit`: DR Revenue/Sales Returns + DR Output Tax 2200 / CR Accounts Receivable 1100
    /// - `vendor_credit`: DR Accounts Payable 2010 / CR Expense/Purchase Returns + CR Input Tax 2200
    pub async fn approve_credit_note(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        cn_id: Uuid,
    ) -> Result<CreditNoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "credit_note:approve").await?;

        let mut tx = pool.begin().await?;
        let cn = Self::fetch_cn_for_update_tx(&mut tx, ctx.tenant_id, org_id, cn_id).await?;
        if cn.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft credit notes can be approved (status: '{}')",
                cn.status
            )));
        }

        let lines = Self::fetch_cn_lines_tx(&mut tx, cn_id).await?;
        if lines.is_empty() || cn.total_amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Credit note must have valid positive lines".to_string(),
            ));
        }

        let (control_account_id, mut journal_lines) = if cn.credit_type == "sales_credit" {
            let ar_id = resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                cn.control_account_id,
                "1100",
                "Accounts Receivable",
            )
            .await?;

            let mut jlines = Vec::new();
            for l in &lines {
                jlines.push(JournalLineInput {
                    account_id: l.account_id,
                    description: Some(format!(
                        "Sales Credit {} — {}",
                        cn.credit_note_number, l.description
                    )),
                    debit_amount: l.line_subtotal,
                    credit_amount: Decimal::ZERO,
                });
            }
            if cn.tax_total > Decimal::ZERO {
                let tax_id = resolve_org_account_tx(
                    &mut tx,
                    ctx.tenant_id,
                    org_id,
                    None,
                    "2200",
                    "Sales Tax / VAT Payable",
                )
                .await?;
                jlines.push(JournalLineInput {
                    account_id: tax_id,
                    description: Some(format!("Output Tax Credit on {}", cn.credit_note_number)),
                    debit_amount: cn.tax_total,
                    credit_amount: Decimal::ZERO,
                });
            }
            jlines.push(JournalLineInput {
                account_id: ar_id,
                description: Some(format!(
                    "AR Credit Note {} — {}",
                    cn.credit_note_number, cn.party_name
                )),
                debit_amount: Decimal::ZERO,
                credit_amount: cn.total_amount,
            });
            (ar_id, jlines)
        } else {
            let ap_id = resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                cn.control_account_id,
                "2010",
                "Accounts Payable",
            )
            .await?;

            let mut jlines = vec![JournalLineInput {
                account_id: ap_id,
                description: Some(format!(
                    "Vendor Credit {} — {}",
                    cn.credit_note_number, cn.party_name
                )),
                debit_amount: cn.total_amount,
                credit_amount: Decimal::ZERO,
            }];
            for l in &lines {
                jlines.push(JournalLineInput {
                    account_id: l.account_id,
                    description: Some(format!(
                        "Vendor Credit {} — {}",
                        cn.credit_note_number, l.description
                    )),
                    debit_amount: Decimal::ZERO,
                    credit_amount: l.line_subtotal,
                });
            }
            if cn.tax_total > Decimal::ZERO {
                let tax_id = resolve_org_account_tx(
                    &mut tx,
                    ctx.tenant_id,
                    org_id,
                    None,
                    "2200",
                    "Sales Tax / VAT Payable",
                )
                .await?;
                jlines.push(JournalLineInput {
                    account_id: tax_id,
                    description: Some(format!(
                        "Input Tax Credit Reversal on {}",
                        cn.credit_note_number
                    )),
                    debit_amount: Decimal::ZERO,
                    credit_amount: cn.tax_total,
                });
            }
            (ap_id, jlines)
        };

        let _ = &mut journal_lines;
        let journal_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: cn.issue_date,
                posting_date: cn.issue_date,
                currency_code: cn.currency_code.clone(),
                exchange_rate: cn.exchange_rate,
                exchange_rate_date: Some(cn.issue_date),
                exchange_rate_source: "credit_note_approval".to_string(),
                reference_number: Some(cn.credit_note_number.clone()),
                description: format!(
                    "{} {} ({})",
                    if cn.credit_type == "sales_credit" {
                        "Sales Credit Note"
                    } else {
                        "Vendor Credit"
                    },
                    cn.credit_note_number,
                    cn.party_name
                ),
                source_type: "credit_note".to_string(),
                source_id: cn.id,
                lines: journal_lines,
            },
        )
        .await?;

        sqlx::query(
            r#"
            UPDATE credit_notes
            SET status = 'approved', control_account_id = $4, journal_entry_id = $5,
                approved_by = $6, approved_at = NOW()
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(cn.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(control_account_id)
        .bind(journal_id)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "credit_note.approved",
                resource_type: "credit_note",
                resource_id: Some(cn.id),
                previous_values: Some(json!({ "status": cn.status })),
                new_values: Some(json!({ "status": "approved", "journal_entry_id": journal_id })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_credit_note_detail(pool, ctx.tenant_id, org_id, cn_id).await
    }

    /// Applies an approved credit note against an open Customer Invoice or Supplier Bill,
    /// reducing its open balance atomically without posting duplicate GL revenue/expense lines.
    pub async fn apply_credit_note(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        cn_id: Uuid,
        req: ApplyCreditNoteRequest,
    ) -> Result<CreditNoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "credit_note:manage").await?;

        if req.amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Applied credit amount must be greater than zero".to_string(),
            ));
        }

        let mut tx = pool.begin().await?;
        let cn = Self::fetch_cn_for_update_tx(&mut tx, ctx.tenant_id, org_id, cn_id).await?;
        if !matches!(cn.status.as_str(), "approved" | "partially_applied") {
            return Err(AppError::Conflict(format!(
                "Credit note must be approved before applying (status: '{}')",
                cn.status
            )));
        }

        let remaining_credit = cn.total_amount - cn.amount_applied;
        if req.amount > remaining_credit {
            return Err(AppError::Validation(format!(
                "Requested credit amount ({}) exceeds available credit balance ({})",
                req.amount, remaining_credit
            )));
        }

        let applied_date = req.applied_date.unwrap_or(cn.issue_date);
        let target_type: &str;

        if cn.credit_type == "sales_credit" {
            target_type = "invoice";
            let row: Option<(Uuid, String, String, Decimal, Decimal)> = sqlx::query_as(
                r#"
                SELECT customer_id, currency_code, status, total_amount, amount_paid
                FROM invoices
                WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
                FOR UPDATE
                "#,
            )
            .bind(req.target_id)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .fetch_optional(&mut *tx)
            .await?;

            let (cust_id, inv_ccy, inv_status, inv_total, inv_paid) =
                row.ok_or_else(|| AppError::NotFound("Target invoice not found".to_string()))?;
            if Some(cust_id) != cn.customer_id {
                return Err(AppError::Validation(
                    "Target invoice belongs to a different customer".to_string(),
                ));
            }
            if inv_ccy != cn.currency_code {
                return Err(AppError::Validation(format!(
                    "Currency mismatch: credit note is {} while invoice is {}",
                    cn.currency_code, inv_ccy
                )));
            }
            if !matches!(inv_status.as_str(), "approved" | "sent" | "partially_paid") {
                return Err(AppError::Conflict(format!(
                    "Target invoice cannot accept credit in status '{}'",
                    inv_status
                )));
            }
            let inv_remaining = inv_total - inv_paid;
            if req.amount > inv_remaining {
                return Err(AppError::Validation(format!(
                    "Credit amount ({}) exceeds open invoice balance ({})",
                    req.amount, inv_remaining
                )));
            }
            let new_paid = inv_paid + req.amount;
            let new_inv_status = if new_paid >= inv_total {
                "paid"
            } else {
                "partially_paid"
            };
            sqlx::query(
                "UPDATE invoices SET amount_paid = $4, status = $5 WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
            )
            .bind(req.target_id)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(new_paid)
            .bind(new_inv_status)
            .execute(&mut *tx)
            .await?;
        } else {
            target_type = "bill";
            let row: Option<(Uuid, String, String, Decimal, Decimal)> = sqlx::query_as(
                r#"
                SELECT supplier_id, currency_code, status, total_amount, amount_paid
                FROM bills
                WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
                FOR UPDATE
                "#,
            )
            .bind(req.target_id)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .fetch_optional(&mut *tx)
            .await?;

            let (sup_id, bill_ccy, bill_status, bill_total, bill_paid) =
                row.ok_or_else(|| AppError::NotFound("Target bill not found".to_string()))?;
            if Some(sup_id) != cn.supplier_id {
                return Err(AppError::Validation(
                    "Target bill belongs to a different supplier".to_string(),
                ));
            }
            if bill_ccy != cn.currency_code {
                return Err(AppError::Validation(format!(
                    "Currency mismatch: vendor credit is {} while bill is {}",
                    cn.currency_code, bill_ccy
                )));
            }
            if !matches!(bill_status.as_str(), "approved" | "partially_paid") {
                return Err(AppError::Conflict(format!(
                    "Target bill cannot accept credit in status '{}'",
                    bill_status
                )));
            }
            let bill_remaining = bill_total - bill_paid;
            if req.amount > bill_remaining {
                return Err(AppError::Validation(format!(
                    "Credit amount ({}) exceeds open bill balance ({})",
                    req.amount, bill_remaining
                )));
            }
            let new_paid = bill_paid + req.amount;
            let new_bill_status = if new_paid >= bill_total {
                "paid"
            } else {
                "partially_paid"
            };
            sqlx::query(
                "UPDATE bills SET amount_paid = $4, status = $5 WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
            )
            .bind(req.target_id)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(new_paid)
            .bind(new_bill_status)
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query(
            r#"
            INSERT INTO credit_note_applications (
                tenant_id, organization_id, credit_note_id, target_type, target_id,
                applied_amount, applied_date, applied_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(cn.id)
        .bind(target_type)
        .bind(req.target_id)
        .bind(req.amount)
        .bind(applied_date)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        let new_applied = cn.amount_applied + req.amount;
        let new_cn_status = if new_applied >= cn.total_amount {
            "applied"
        } else {
            "partially_applied"
        };
        sqlx::query(
            "UPDATE credit_notes SET amount_applied = $4, status = $5 WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(cn.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(new_applied)
        .bind(new_cn_status)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "credit_note.applied",
                resource_type: "credit_note",
                resource_id: Some(cn.id),
                previous_values: Some(json!({ "amount_applied": cn.amount_applied.to_string() })),
                new_values: Some(json!({
                    "target_type": target_type,
                    "target_id": req.target_id,
                    "applied_amount": req.amount.to_string(),
                    "status": new_cn_status
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_credit_note_detail(pool, ctx.tenant_id, org_id, cn_id).await
    }

    pub async fn void_credit_note(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        cn_id: Uuid,
    ) -> Result<CreditNoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "credit_note:manage").await?;

        let mut tx = pool.begin().await?;
        let cn = Self::fetch_cn_for_update_tx(&mut tx, ctx.tenant_id, org_id, cn_id).await?;
        if cn.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft credit notes can be voided directly (status: '{}')",
                cn.status
            )));
        }

        sqlx::query(
            "UPDATE credit_notes SET status = 'void' WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(cn_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "credit_note.voided",
                resource_type: "credit_note",
                resource_id: Some(cn_id),
                previous_values: Some(json!({ "status": cn.status })),
                new_values: Some(json!({ "status": "void" })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_credit_note_detail(pool, ctx.tenant_id, org_id, cn_id).await
    }

    // =========================================================================
    // Internal helpers
    // =========================================================================

    async fn verify_inventory_item_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        item_id: Uuid,
    ) -> Result<(), AppError> {
        let ok: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM inventory_items WHERE id = $1 AND tenant_id = $2 AND organization_id = $3 AND is_active = TRUE",
        )
        .bind(item_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?;
        if ok.is_none() {
            return Err(AppError::Validation(
                "Inventory item not found or inactive in this organization".to_string(),
            ));
        }
        Ok(())
    }

    async fn insert_quote_lines_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        quote_id: Uuid,
        lines: &[ComputedBillingLine],
        meta: &[(Option<Uuid>, Option<Uuid>)],
    ) -> Result<(), AppError> {
        for (line, (tax_code_id, inv_item_id)) in lines.iter().zip(meta.iter()) {
            sqlx::query(
                r#"
                INSERT INTO quote_lines (
                    tenant_id, organization_id, quote_id, line_number, description,
                    quantity, unit_price, tax_rate, tax_code_id, line_subtotal,
                    tax_amount, line_total, revenue_account_id, inventory_item_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
                "#,
            )
            .bind(tenant_id)
            .bind(org_id)
            .bind(quote_id)
            .bind(line.line_number)
            .bind(&line.description)
            .bind(line.quantity)
            .bind(line.unit_price)
            .bind(line.tax_rate)
            .bind(*tax_code_id)
            .bind(line.line_subtotal)
            .bind(line.tax_amount)
            .bind(line.line_total)
            .bind(line.account_id)
            .bind(*inv_item_id)
            .execute(&mut **tx)
            .await?;
        }
        Ok(())
    }

    async fn insert_po_lines_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        po_id: Uuid,
        lines: &[ComputedBillingLine],
        meta: &[(Option<Uuid>, Option<Uuid>)],
    ) -> Result<(), AppError> {
        for (line, (tax_code_id, inv_item_id)) in lines.iter().zip(meta.iter()) {
            sqlx::query(
                r#"
                INSERT INTO purchase_order_lines (
                    tenant_id, organization_id, purchase_order_id, line_number, description,
                    quantity, unit_price, tax_rate, tax_code_id, line_subtotal,
                    tax_amount, line_total, expense_account_id, inventory_item_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
                "#,
            )
            .bind(tenant_id)
            .bind(org_id)
            .bind(po_id)
            .bind(line.line_number)
            .bind(&line.description)
            .bind(line.quantity)
            .bind(line.unit_price)
            .bind(line.tax_rate)
            .bind(*tax_code_id)
            .bind(line.line_subtotal)
            .bind(line.tax_amount)
            .bind(line.line_total)
            .bind(line.account_id)
            .bind(*inv_item_id)
            .execute(&mut **tx)
            .await?;
        }
        Ok(())
    }

    async fn fetch_quote_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        quote_id: Uuid,
    ) -> Result<QuoteDetail, AppError> {
        let quote = sqlx::query_as::<_, Quote>(
            r#"
            SELECT q.id, q.tenant_id, q.organization_id, q.customer_id, c.name AS customer_name,
                   q.quote_number, q.reference_number, q.issue_date, q.expiry_date,
                   q.currency_code, q.exchange_rate, q.subtotal, q.tax_total, q.total_amount,
                   q.functional_total, q.status, q.notes, q.converted_invoice_id,
                   q.created_by, q.sent_at, q.accepted_at, q.created_at, q.updated_at
            FROM quotes q
            JOIN customers c ON c.id = q.customer_id
            WHERE q.id = $1 AND q.tenant_id = $2 AND q.organization_id = $3
            "#,
        )
        .bind(quote_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Quote not found".to_string()))?;

        let lines = sqlx::query_as::<_, QuoteLine>(
            r#"
            SELECT id, quote_id, line_number, description, quantity, unit_price, tax_rate,
                   tax_code_id, line_subtotal, tax_amount, line_total, revenue_account_id,
                   inventory_item_id
            FROM quote_lines
            WHERE quote_id = $1
            ORDER BY line_number ASC
            "#,
        )
        .bind(quote_id)
        .fetch_all(pool)
        .await?;

        Ok(QuoteDetail { quote, lines })
    }

    async fn fetch_quote_for_update_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        quote_id: Uuid,
    ) -> Result<Quote, AppError> {
        sqlx::query_as::<_, Quote>(
            r#"
            SELECT q.id, q.tenant_id, q.organization_id, q.customer_id, c.name AS customer_name,
                   q.quote_number, q.reference_number, q.issue_date, q.expiry_date,
                   q.currency_code, q.exchange_rate, q.subtotal, q.tax_total, q.total_amount,
                   q.functional_total, q.status, q.notes, q.converted_invoice_id,
                   q.created_by, q.sent_at, q.accepted_at, q.created_at, q.updated_at
            FROM quotes q
            JOIN customers c ON c.id = q.customer_id
            WHERE q.id = $1 AND q.tenant_id = $2 AND q.organization_id = $3
            FOR UPDATE OF q
            "#,
        )
        .bind(quote_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Quote not found".to_string()))
    }

    async fn fetch_quote_lines_tx(
        tx: &mut Transaction<'_, Postgres>,
        quote_id: Uuid,
    ) -> Result<Vec<QuoteLine>, AppError> {
        sqlx::query_as::<_, QuoteLine>(
            r#"
            SELECT id, quote_id, line_number, description, quantity, unit_price, tax_rate,
                   tax_code_id, line_subtotal, tax_amount, line_total, revenue_account_id,
                   inventory_item_id
            FROM quote_lines
            WHERE quote_id = $1
            ORDER BY line_number ASC
            "#,
        )
        .bind(quote_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(Into::into)
    }

    async fn fetch_po_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        po_id: Uuid,
    ) -> Result<PurchaseOrderDetail, AppError> {
        let purchase_order = sqlx::query_as::<_, PurchaseOrder>(
            r#"
            SELECT po.id, po.tenant_id, po.organization_id, po.supplier_id, s.name AS supplier_name,
                   po.po_number, po.reference_number, po.issue_date, po.expected_date,
                   po.currency_code, po.exchange_rate, po.subtotal, po.tax_total, po.total_amount,
                   po.functional_total, po.status, po.notes, po.converted_bill_id,
                   po.created_by, po.approved_by, po.approved_at, po.created_at, po.updated_at
            FROM purchase_orders po
            JOIN suppliers s ON s.id = po.supplier_id
            WHERE po.id = $1 AND po.tenant_id = $2 AND po.organization_id = $3
            "#,
        )
        .bind(po_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Purchase order not found".to_string()))?;

        let lines = sqlx::query_as::<_, PurchaseOrderLine>(
            r#"
            SELECT id, purchase_order_id, line_number, description, quantity, unit_price, tax_rate,
                   tax_code_id, line_subtotal, tax_amount, line_total, expense_account_id,
                   inventory_item_id
            FROM purchase_order_lines
            WHERE purchase_order_id = $1
            ORDER BY line_number ASC
            "#,
        )
        .bind(po_id)
        .fetch_all(pool)
        .await?;

        Ok(PurchaseOrderDetail {
            purchase_order,
            lines,
        })
    }

    async fn fetch_po_for_update_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        po_id: Uuid,
    ) -> Result<PurchaseOrder, AppError> {
        sqlx::query_as::<_, PurchaseOrder>(
            r#"
            SELECT po.id, po.tenant_id, po.organization_id, po.supplier_id, s.name AS supplier_name,
                   po.po_number, po.reference_number, po.issue_date, po.expected_date,
                   po.currency_code, po.exchange_rate, po.subtotal, po.tax_total, po.total_amount,
                   po.functional_total, po.status, po.notes, po.converted_bill_id,
                   po.created_by, po.approved_by, po.approved_at, po.created_at, po.updated_at
            FROM purchase_orders po
            JOIN suppliers s ON s.id = po.supplier_id
            WHERE po.id = $1 AND po.tenant_id = $2 AND po.organization_id = $3
            FOR UPDATE OF po
            "#,
        )
        .bind(po_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Purchase order not found".to_string()))
    }

    async fn fetch_po_lines_tx(
        tx: &mut Transaction<'_, Postgres>,
        po_id: Uuid,
    ) -> Result<Vec<PurchaseOrderLine>, AppError> {
        sqlx::query_as::<_, PurchaseOrderLine>(
            r#"
            SELECT id, purchase_order_id, line_number, description, quantity, unit_price, tax_rate,
                   tax_code_id, line_subtotal, tax_amount, line_total, expense_account_id,
                   inventory_item_id
            FROM purchase_order_lines
            WHERE purchase_order_id = $1
            ORDER BY line_number ASC
            "#,
        )
        .bind(po_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(Into::into)
    }

    async fn fetch_credit_note_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        cn_id: Uuid,
    ) -> Result<CreditNoteDetail, AppError> {
        let credit_note = sqlx::query_as::<_, CreditNote>(
            r#"
            SELECT cn.id, cn.tenant_id, cn.organization_id, cn.credit_type,
                   cn.credit_note_number, cn.customer_id, cn.supplier_id,
                   COALESCE(c.name, s.name, '') AS party_name,
                   cn.invoice_id, cn.bill_id, cn.reference_number, cn.issue_date,
                   cn.currency_code, cn.exchange_rate, cn.subtotal, cn.tax_total,
                   cn.total_amount, cn.amount_applied, cn.functional_total, cn.status,
                   cn.reason, cn.control_account_id, cn.journal_entry_id,
                   cn.created_by, cn.approved_by, cn.approved_at, cn.created_at, cn.updated_at
            FROM credit_notes cn
            LEFT JOIN customers c ON c.id = cn.customer_id
            LEFT JOIN suppliers s ON s.id = cn.supplier_id
            WHERE cn.id = $1 AND cn.tenant_id = $2 AND cn.organization_id = $3
            "#,
        )
        .bind(cn_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Credit note not found".to_string()))?;

        let lines = sqlx::query_as::<_, CreditNoteLine>(
            r#"
            SELECT id, credit_note_id, line_number, description, quantity, unit_price, tax_rate,
                   tax_code_id, line_subtotal, tax_amount, line_total, account_id
            FROM credit_note_lines
            WHERE credit_note_id = $1
            ORDER BY line_number ASC
            "#,
        )
        .bind(cn_id)
        .fetch_all(pool)
        .await?;

        let applications = sqlx::query_as::<_, CreditNoteApplication>(
            r#"
            SELECT id, credit_note_id, target_type, target_id, applied_amount,
                   applied_date, applied_by, created_at
            FROM credit_note_applications
            WHERE credit_note_id = $1
            ORDER BY created_at DESC
            "#,
        )
        .bind(cn_id)
        .fetch_all(pool)
        .await?;

        Ok(CreditNoteDetail {
            credit_note,
            lines,
            applications,
        })
    }

    async fn fetch_cn_for_update_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        cn_id: Uuid,
    ) -> Result<CreditNote, AppError> {
        sqlx::query_as::<_, CreditNote>(
            r#"
            SELECT cn.id, cn.tenant_id, cn.organization_id, cn.credit_type,
                   cn.credit_note_number, cn.customer_id, cn.supplier_id,
                   COALESCE(c.name, s.name, '') AS party_name,
                   cn.invoice_id, cn.bill_id, cn.reference_number, cn.issue_date,
                   cn.currency_code, cn.exchange_rate, cn.subtotal, cn.tax_total,
                   cn.total_amount, cn.amount_applied, cn.functional_total, cn.status,
                   cn.reason, cn.control_account_id, cn.journal_entry_id,
                   cn.created_by, cn.approved_by, cn.approved_at, cn.created_at, cn.updated_at
            FROM credit_notes cn
            LEFT JOIN customers c ON c.id = cn.customer_id
            LEFT JOIN suppliers s ON s.id = cn.supplier_id
            WHERE cn.id = $1 AND cn.tenant_id = $2 AND cn.organization_id = $3
            FOR UPDATE OF cn
            "#,
        )
        .bind(cn_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Credit note not found".to_string()))
    }

    async fn fetch_cn_lines_tx(
        tx: &mut Transaction<'_, Postgres>,
        cn_id: Uuid,
    ) -> Result<Vec<CreditNoteLine>, AppError> {
        sqlx::query_as::<_, CreditNoteLine>(
            r#"
            SELECT id, credit_note_id, line_number, description, quantity, unit_price, tax_rate,
                   tax_code_id, line_subtotal, tax_amount, line_total, account_id
            FROM credit_note_lines
            WHERE credit_note_id = $1
            ORDER BY line_number ASC
            "#,
        )
        .bind(cn_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(Into::into)
    }

    // =========================================================================
    // Debit Notes (Purchase/Vendor Debit Notes & Supplementary Sales Debit Notes)
    // =========================================================================

    pub async fn list_debit_notes(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: DebitNoteFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<DebitNote>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "debit_note:read").await?;
        let (page, per_page, offset) = pagination.normalized();

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM debit_notes
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::text IS NULL OR debit_type = $3)
              AND ($4::text IS NULL OR status = $4)
              AND ($5::uuid IS NULL OR customer_id = $5)
              AND ($6::uuid IS NULL OR supplier_id = $6)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.debit_type)
        .bind(&filter.status)
        .bind(filter.customer_id)
        .bind(filter.supplier_id)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, DebitNote>(
            r#"
            SELECT dn.id, dn.tenant_id, dn.organization_id, dn.debit_type,
                   dn.debit_note_number, dn.customer_id, dn.supplier_id,
                   COALESCE(s.name, c.name, '') AS party_name,
                   dn.invoice_id, dn.bill_id, dn.reference_number, dn.issue_date,
                   dn.currency_code, dn.exchange_rate, dn.subtotal, dn.tax_total,
                   dn.total_amount, dn.amount_applied, dn.functional_total, dn.status,
                   dn.reason, dn.control_account_id, dn.journal_entry_id,
                   dn.created_by, dn.approved_by, dn.approved_at, dn.created_at, dn.updated_at
            FROM debit_notes dn
            LEFT JOIN suppliers s ON s.id = dn.supplier_id
            LEFT JOIN customers c ON c.id = dn.customer_id
            WHERE dn.tenant_id = $1 AND dn.organization_id = $2
              AND ($3::text IS NULL OR dn.debit_type = $3)
              AND ($4::text IS NULL OR dn.status = $4)
              AND ($5::uuid IS NULL OR dn.customer_id = $5)
              AND ($6::uuid IS NULL OR dn.supplier_id = $6)
            ORDER BY dn.issue_date DESC, dn.created_at DESC
            LIMIT $7 OFFSET $8
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.debit_type)
        .bind(&filter.status)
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

    pub async fn get_debit_note(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        dn_id: Uuid,
    ) -> Result<DebitNoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "debit_note:read").await?;
        Self::fetch_debit_note_detail(pool, ctx.tenant_id, org_id, dn_id).await
    }

    pub async fn create_debit_note(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateDebitNoteRequest,
    ) -> Result<DebitNoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "debit_note:manage").await?;

        let debit_type = req.debit_type.trim();
        let (customer_id, supplier_id, party_ccy, party_ctrl): (
            Option<Uuid>,
            Option<Uuid>,
            Option<String>,
            Option<Uuid>,
        ) = match debit_type {
            "vendor_debit" => {
                let sid = req.supplier_id.ok_or_else(|| {
                    AppError::Validation("supplier_id is required for vendor_debit".to_string())
                })?;
                if req.customer_id.is_some() || req.invoice_id.is_some() {
                    return Err(AppError::Validation(
                        "vendor_debit cannot reference customer_id or invoice_id".to_string(),
                    ));
                }
                let supplier = AccountsPayableService::get_supplier(pool, ctx, org_id, sid).await?;
                if let Some(bill_id) = req.bill_id {
                    let bill = AccountsPayableService::get_bill(pool, ctx, org_id, bill_id).await?;
                    if bill.bill.supplier_id != sid {
                        return Err(AppError::Validation(
                            "bill_id does not belong to supplier_id".to_string(),
                        ));
                    }
                }
                (
                    None,
                    Some(sid),
                    supplier.currency_code,
                    supplier.payable_account_id,
                )
            }
            "sales_debit" => {
                let cid = req.customer_id.ok_or_else(|| {
                    AppError::Validation("customer_id is required for sales_debit".to_string())
                })?;
                if req.supplier_id.is_some() || req.bill_id.is_some() {
                    return Err(AppError::Validation(
                        "sales_debit cannot reference supplier_id or bill_id".to_string(),
                    ));
                }
                let customer =
                    AccountsReceivableService::get_customer(pool, ctx, org_id, cid).await?;
                if let Some(inv_id) = req.invoice_id {
                    let inv =
                        AccountsReceivableService::get_invoice(pool, ctx, org_id, inv_id).await?;
                    if inv.invoice.customer_id != cid {
                        return Err(AppError::Validation(
                            "invoice_id does not belong to customer_id".to_string(),
                        ));
                    }
                }
                (
                    Some(cid),
                    None,
                    customer.currency_code,
                    customer.receivable_account_id,
                )
            }
            other => {
                return Err(AppError::Validation(format!(
                    "Invalid debit_type '{}' (expected vendor_debit or sales_debit)",
                    other
                )))
            }
        };

        let req_ccy = req.currency_code.clone().or(party_ccy);
        let (_fn_ccy, doc_ccy, fx_rate, tx_dp, fn_dp) = resolve_org_fx(
            pool,
            ctx.tenant_id,
            org_id,
            req_ccy.as_deref(),
            req.issue_date,
            req.exchange_rate,
        )
        .await?;

        let mut tx = pool.begin().await?;
        let mut line_tax_ids = Vec::with_capacity(req.lines.len());
        let mut billing_inputs = Vec::with_capacity(req.lines.len());
        for l in &req.lines {
            let rate = if let Some(tid) = l.tax_code_id {
                TaxationService::resolve_effective_rate_tx(
                    &mut tx,
                    ctx.tenant_id,
                    org_id,
                    tid,
                    req.issue_date,
                    debit_type == "sales_debit",
                )
                .await?
                .0
            } else {
                l.tax_rate
            };
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(l.account_id),
                if debit_type == "vendor_debit" {
                    "6030"
                } else {
                    "4010"
                },
                if debit_type == "vendor_debit" {
                    "Expense"
                } else {
                    "Revenue"
                },
            )
            .await?;

            line_tax_ids.push(l.tax_code_id);
            billing_inputs.push(BillingLineInput {
                description: l.description.clone(),
                quantity: l.quantity,
                unit_price: l.unit_price,
                tax_rate: rate,
                account_id: l.account_id,
            });
        }

        let totals = compute_billing_totals(&billing_inputs, fx_rate, tx_dp, fn_dp)?;
        let ctrl_id = if let Some(cid) = req.control_account_id {
            Some(
                resolve_org_account_tx(
                    &mut tx,
                    ctx.tenant_id,
                    org_id,
                    Some(cid),
                    if debit_type == "vendor_debit" {
                        "2010"
                    } else {
                        "1100"
                    },
                    "Control Account",
                )
                .await?,
            )
        } else {
            party_ctrl
        };

        let dn_number =
            next_document_number_tx(&mut tx, SequenceKind::DebitNote, org_id, req.issue_date)
                .await?;

        let dn_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO debit_notes (
                tenant_id, organization_id, debit_type, debit_note_number,
                customer_id, supplier_id, invoice_id, bill_id, reference_number,
                issue_date, currency_code, exchange_rate, subtotal, tax_total,
                total_amount, functional_total, status, reason, control_account_id, created_by
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16,
                'draft', $17, $18, $19
            )
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(debit_type)
        .bind(&dn_number)
        .bind(customer_id)
        .bind(supplier_id)
        .bind(req.invoice_id)
        .bind(req.bill_id)
        .bind(req.reference_number.as_deref().map(str::trim))
        .bind(req.issue_date)
        .bind(&doc_ccy)
        .bind(fx_rate)
        .bind(totals.subtotal)
        .bind(totals.tax_total)
        .bind(totals.total_amount)
        .bind(totals.functional_total)
        .bind(req.reason.as_deref().unwrap_or("").trim())
        .bind(ctrl_id)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        for (line, tax_code_id) in totals.lines.iter().zip(line_tax_ids.iter()) {
            sqlx::query(
                r#"
                INSERT INTO debit_note_lines (
                    tenant_id, organization_id, debit_note_id, line_number, description,
                    quantity, unit_price, tax_rate, tax_code_id, line_subtotal,
                    tax_amount, line_total, account_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(dn_id)
            .bind(line.line_number)
            .bind(&line.description)
            .bind(line.quantity)
            .bind(line.unit_price)
            .bind(line.tax_rate)
            .bind(*tax_code_id)
            .bind(line.line_subtotal)
            .bind(line.tax_amount)
            .bind(line.line_total)
            .bind(line.account_id)
            .execute(&mut *tx)
            .await?;
        }

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "debit_note.created",
                resource_type: "debit_note",
                resource_id: Some(dn_id),
                previous_values: None,
                new_values: Some(json!({
                    "debit_type": debit_type,
                    "debit_note_number": dn_number,
                    "total_amount": totals.total_amount.to_string()
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_debit_note_detail(pool, ctx.tenant_id, org_id, dn_id).await
    }

    /// Approves a draft debit note and atomically posts its balanced double-entry journal:
    /// - `vendor_debit`: DR Accounts Payable 2010 / CR Purchase Returns/Expense + CR Input Tax 2200
    /// - `sales_debit`: DR Accounts Receivable 1100 / CR Revenue/Other Income + CR Output Tax 2200
    pub async fn approve_debit_note(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        dn_id: Uuid,
    ) -> Result<DebitNoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "debit_note:approve").await?;

        let mut tx = pool.begin().await?;
        let dn = Self::fetch_dn_for_update_tx(&mut tx, ctx.tenant_id, org_id, dn_id).await?;
        if dn.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft debit notes can be approved (status: '{}')",
                dn.status
            )));
        }

        let lines = Self::fetch_dn_lines_tx(&mut tx, dn_id).await?;
        if lines.is_empty() || dn.total_amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Debit note must have valid positive lines".to_string(),
            ));
        }

        let (control_account_id, journal_lines) = if dn.debit_type == "vendor_debit" {
            let ap_id = resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                dn.control_account_id,
                "2010",
                "Accounts Payable",
            )
            .await?;

            let mut jlines = vec![JournalLineInput {
                account_id: ap_id,
                description: Some(format!(
                    "Purchase Debit Note {} — {}",
                    dn.debit_note_number, dn.party_name
                )),
                debit_amount: dn.total_amount,
                credit_amount: Decimal::ZERO,
            }];
            for l in &lines {
                jlines.push(JournalLineInput {
                    account_id: l.account_id,
                    description: Some(format!(
                        "Debit Note {} — {}",
                        dn.debit_note_number, l.description
                    )),
                    debit_amount: Decimal::ZERO,
                    credit_amount: l.line_subtotal,
                });
            }
            if dn.tax_total > Decimal::ZERO {
                let tax_id = resolve_org_account_tx(
                    &mut tx,
                    ctx.tenant_id,
                    org_id,
                    None,
                    "2200",
                    "Sales Tax / VAT Payable",
                )
                .await?;
                jlines.push(JournalLineInput {
                    account_id: tax_id,
                    description: Some(format!("Input Tax Adjustment on {}", dn.debit_note_number)),
                    debit_amount: Decimal::ZERO,
                    credit_amount: dn.tax_total,
                });
            }
            (ap_id, jlines)
        } else {
            let ar_id = resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                dn.control_account_id,
                "1100",
                "Accounts Receivable",
            )
            .await?;

            let mut jlines = vec![JournalLineInput {
                account_id: ar_id,
                description: Some(format!(
                    "Sales Debit Note {} — {}",
                    dn.debit_note_number, dn.party_name
                )),
                debit_amount: dn.total_amount,
                credit_amount: Decimal::ZERO,
            }];
            for l in &lines {
                jlines.push(JournalLineInput {
                    account_id: l.account_id,
                    description: Some(format!(
                        "Sales Debit {} — {}",
                        dn.debit_note_number, l.description
                    )),
                    debit_amount: Decimal::ZERO,
                    credit_amount: l.line_subtotal,
                });
            }
            if dn.tax_total > Decimal::ZERO {
                let tax_id = resolve_org_account_tx(
                    &mut tx,
                    ctx.tenant_id,
                    org_id,
                    None,
                    "2200",
                    "Sales Tax / VAT Payable",
                )
                .await?;
                jlines.push(JournalLineInput {
                    account_id: tax_id,
                    description: Some(format!("Output Tax Debit Note {}", dn.debit_note_number)),
                    debit_amount: Decimal::ZERO,
                    credit_amount: dn.tax_total,
                });
            }
            (ar_id, jlines)
        };

        let journal_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: dn.issue_date,
                posting_date: dn.issue_date,
                currency_code: dn.currency_code.clone(),
                exchange_rate: dn.exchange_rate,
                exchange_rate_date: Some(dn.issue_date),
                exchange_rate_source: "debit_note_approval".to_string(),
                reference_number: Some(dn.debit_note_number.clone()),
                description: format!(
                    "{} {} ({})",
                    if dn.debit_type == "vendor_debit" {
                        "Purchase Debit Note"
                    } else {
                        "Sales Debit Note"
                    },
                    dn.debit_note_number,
                    dn.party_name
                ),
                source_type: "debit_note".to_string(),
                source_id: dn.id,
                lines: journal_lines,
            },
        )
        .await?;

        sqlx::query(
            r#"
            UPDATE debit_notes
            SET status = 'approved', control_account_id = $4, journal_entry_id = $5,
                approved_by = $6, approved_at = NOW()
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(dn.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(control_account_id)
        .bind(journal_id)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "debit_note.approved",
                resource_type: "debit_note",
                resource_id: Some(dn.id),
                previous_values: Some(json!({ "status": dn.status })),
                new_values: Some(json!({ "status": "approved", "journal_entry_id": journal_id })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_debit_note_detail(pool, ctx.tenant_id, org_id, dn_id).await
    }

    /// Applies an approved vendor debit note against an open Supplier Bill, reducing its payable balance.
    pub async fn apply_debit_note(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        dn_id: Uuid,
        req: ApplyDebitNoteRequest,
    ) -> Result<DebitNoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "debit_note:manage").await?;

        if req.amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Applied debit note amount must be greater than zero".to_string(),
            ));
        }

        let mut tx = pool.begin().await?;
        let dn = Self::fetch_dn_for_update_tx(&mut tx, ctx.tenant_id, org_id, dn_id).await?;
        if dn.debit_type != "vendor_debit" {
            return Err(AppError::Validation(
                "Only purchase/vendor debit notes can be offset against supplier bills".to_string(),
            ));
        }
        if !matches!(dn.status.as_str(), "approved" | "partially_applied") {
            return Err(AppError::Conflict(format!(
                "Debit note must be approved before applying (status: '{}')",
                dn.status
            )));
        }

        let remaining_debit = dn.total_amount - dn.amount_applied;
        if req.amount > remaining_debit {
            return Err(AppError::Validation(format!(
                "Requested amount ({}) exceeds remaining debit note balance ({})",
                req.amount, remaining_debit
            )));
        }

        let row: Option<(Uuid, String, String, Decimal, Decimal)> = sqlx::query_as(
            r#"
            SELECT supplier_id, currency_code, status, total_amount, amount_paid
            FROM bills
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(req.target_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?;

        let (sup_id, bill_ccy, bill_status, bill_total, bill_paid) =
            row.ok_or_else(|| AppError::NotFound("Target bill not found".to_string()))?;
        if Some(sup_id) != dn.supplier_id {
            return Err(AppError::Validation(
                "Target bill belongs to a different supplier".to_string(),
            ));
        }
        if bill_ccy != dn.currency_code {
            return Err(AppError::Validation(format!(
                "Currency mismatch: debit note is {} while bill is {}",
                dn.currency_code, bill_ccy
            )));
        }
        if !matches!(bill_status.as_str(), "approved" | "partially_paid") {
            return Err(AppError::Conflict(format!(
                "Target bill cannot accept debit offset in status '{}'",
                bill_status
            )));
        }
        let bill_remaining = bill_total - bill_paid;
        if req.amount > bill_remaining {
            return Err(AppError::Validation(format!(
                "Debit note amount ({}) exceeds open bill balance ({})",
                req.amount, bill_remaining
            )));
        }

        let applied_date = req.applied_date.unwrap_or(dn.issue_date);
        let new_paid = bill_paid + req.amount;
        let new_bill_status = if new_paid >= bill_total {
            "paid"
        } else {
            "partially_paid"
        };
        sqlx::query(
            "UPDATE bills SET amount_paid = $4, status = $5 WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(req.target_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(new_paid)
        .bind(new_bill_status)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO debit_note_applications (
                tenant_id, organization_id, debit_note_id, target_type, target_id,
                applied_amount, applied_date, applied_by
            )
            VALUES ($1, $2, $3, 'bill', $4, $5, $6, $7)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(dn.id)
        .bind(req.target_id)
        .bind(req.amount)
        .bind(applied_date)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        let new_applied = dn.amount_applied + req.amount;
        let new_dn_status = if new_applied >= dn.total_amount {
            "applied"
        } else {
            "partially_applied"
        };
        sqlx::query(
            "UPDATE debit_notes SET amount_applied = $4, status = $5 WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(dn.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(new_applied)
        .bind(new_dn_status)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "debit_note.applied",
                resource_type: "debit_note",
                resource_id: Some(dn.id),
                previous_values: Some(json!({ "amount_applied": dn.amount_applied.to_string() })),
                new_values: Some(json!({
                    "target_type": "bill",
                    "target_id": req.target_id,
                    "applied_amount": req.amount.to_string(),
                    "status": new_dn_status
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_debit_note_detail(pool, ctx.tenant_id, org_id, dn_id).await
    }

    pub async fn void_debit_note(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        dn_id: Uuid,
    ) -> Result<DebitNoteDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "debit_note:manage").await?;

        let mut tx = pool.begin().await?;
        let dn = Self::fetch_dn_for_update_tx(&mut tx, ctx.tenant_id, org_id, dn_id).await?;
        if dn.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft debit notes can be voided directly (status: '{}')",
                dn.status
            )));
        }

        sqlx::query(
            "UPDATE debit_notes SET status = 'void' WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(dn_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "debit_note.voided",
                resource_type: "debit_note",
                resource_id: Some(dn_id),
                previous_values: Some(json!({ "status": dn.status })),
                new_values: Some(json!({ "status": "void" })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_debit_note_detail(pool, ctx.tenant_id, org_id, dn_id).await
    }

    async fn fetch_debit_note_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        dn_id: Uuid,
    ) -> Result<DebitNoteDetail, AppError> {
        let debit_note = sqlx::query_as::<_, DebitNote>(
            r#"
            SELECT dn.id, dn.tenant_id, dn.organization_id, dn.debit_type,
                   dn.debit_note_number, dn.customer_id, dn.supplier_id,
                   COALESCE(s.name, c.name, '') AS party_name,
                   dn.invoice_id, dn.bill_id, dn.reference_number, dn.issue_date,
                   dn.currency_code, dn.exchange_rate, dn.subtotal, dn.tax_total,
                   dn.total_amount, dn.amount_applied, dn.functional_total, dn.status,
                   dn.reason, dn.control_account_id, dn.journal_entry_id,
                   dn.created_by, dn.approved_by, dn.approved_at, dn.created_at, dn.updated_at
            FROM debit_notes dn
            LEFT JOIN suppliers s ON s.id = dn.supplier_id
            LEFT JOIN customers c ON c.id = dn.customer_id
            WHERE dn.id = $1 AND dn.tenant_id = $2 AND dn.organization_id = $3
            "#,
        )
        .bind(dn_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Debit note not found".to_string()))?;

        let lines = sqlx::query_as::<_, DebitNoteLine>(
            r#"
            SELECT id, debit_note_id, line_number, description, quantity, unit_price, tax_rate,
                   tax_code_id, line_subtotal, tax_amount, line_total, account_id
            FROM debit_note_lines
            WHERE debit_note_id = $1
            ORDER BY line_number ASC
            "#,
        )
        .bind(dn_id)
        .fetch_all(pool)
        .await?;

        let applications = sqlx::query_as::<_, DebitNoteApplication>(
            r#"
            SELECT id, debit_note_id, target_type, target_id, applied_amount,
                   applied_date, applied_by, created_at
            FROM debit_note_applications
            WHERE debit_note_id = $1
            ORDER BY created_at DESC
            "#,
        )
        .bind(dn_id)
        .fetch_all(pool)
        .await?;

        Ok(DebitNoteDetail {
            debit_note,
            lines,
            applications,
        })
    }

    async fn fetch_dn_for_update_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        dn_id: Uuid,
    ) -> Result<DebitNote, AppError> {
        sqlx::query_as::<_, DebitNote>(
            r#"
            SELECT dn.id, dn.tenant_id, dn.organization_id, dn.debit_type,
                   dn.debit_note_number, dn.customer_id, dn.supplier_id,
                   COALESCE(s.name, c.name, '') AS party_name,
                   dn.invoice_id, dn.bill_id, dn.reference_number, dn.issue_date,
                   dn.currency_code, dn.exchange_rate, dn.subtotal, dn.tax_total,
                   dn.total_amount, dn.amount_applied, dn.functional_total, dn.status,
                   dn.reason, dn.control_account_id, dn.journal_entry_id,
                   dn.created_by, dn.approved_by, dn.approved_at, dn.created_at, dn.updated_at
            FROM debit_notes dn
            LEFT JOIN suppliers s ON s.id = dn.supplier_id
            LEFT JOIN customers c ON c.id = dn.customer_id
            WHERE dn.id = $1 AND dn.tenant_id = $2 AND dn.organization_id = $3
            FOR UPDATE OF dn
            "#,
        )
        .bind(dn_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Debit note not found".to_string()))
    }

    async fn fetch_dn_lines_tx(
        tx: &mut Transaction<'_, Postgres>,
        dn_id: Uuid,
    ) -> Result<Vec<DebitNoteLine>, AppError> {
        sqlx::query_as::<_, DebitNoteLine>(
            r#"
            SELECT id, debit_note_id, line_number, description, quantity, unit_price, tax_rate,
                   tax_code_id, line_subtotal, tax_amount, line_total, account_id
            FROM debit_note_lines
            WHERE debit_note_id = $1
            ORDER BY line_number ASC
            "#,
        )
        .bind(dn_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(Into::into)
    }
}
