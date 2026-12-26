use chrono::{Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;
use validator::Validate;

use crate::common::{
    billing::{
        build_aging_report, compute_billing_totals, next_document_number_tx,
        resolve_org_account_tx, resolve_org_fx, AgingReport, BillingLineInput, OpenAgingRow,
        PartyStatement, SequenceKind, StatementEntry,
    },
    context::AuthContext,
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::modules::{
    accounts_payable::model::{
        Bill, BillDetail, BillFilter, BillLine, BillLineInput, CreateBillRequest,
        CreateSupplierRequest, PayBillRequest, Supplier, UpdateBillRequest, UpdateSupplierRequest,
    },
    accounts_receivable::model::{CancelDocumentRequest, PartyFilter, PaymentRecord},
    audit::{model::AuditEvent, service::AuditService},
    inventory::{model::RecordStockMovementRequest, service::InventoryService},
    journal_entries::{
        model::{JournalLineInput, ReverseJournalRequest},
        service::{JournalService, SystemJournalParams},
    },
    rbac::service::RbacService,
    taxation::service::TaxationService,
};

pub struct AccountsPayableService;

impl AccountsPayableService {
    pub async fn list_suppliers(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: PartyFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<Supplier>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "supplier:read").await?;
        let (page, per_page, offset) = pagination.normalized();
        let search = filter.search.as_ref().map(|s| format!("%{}%", s.trim()));

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM suppliers
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::boolean IS NULL OR is_active = $3)
              AND ($4::text IS NULL OR name ILIKE $4 OR code ILIKE $4 OR COALESCE(email, '') ILIKE $4)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(filter.is_active)
        .bind(&search)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, Supplier>(
            r#"
            SELECT id, tenant_id, organization_id, code, name, legal_name, email, phone, tax_id,
                   billing_address, currency_code, payment_terms_days, payable_account_id,
                   default_expense_account_id, notes, is_active, created_by, created_at, updated_at
            FROM suppliers
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::boolean IS NULL OR is_active = $3)
              AND ($4::text IS NULL OR name ILIKE $4 OR code ILIKE $4 OR COALESCE(email, '') ILIKE $4)
            ORDER BY name ASC
            LIMIT $5 OFFSET $6
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(filter.is_active)
        .bind(&search)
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

    pub async fn get_supplier(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        supplier_id: Uuid,
    ) -> Result<Supplier, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "supplier:read").await?;
        Self::fetch_supplier(pool, ctx.tenant_id, org_id, supplier_id).await
    }

    pub async fn create_supplier(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateSupplierRequest,
    ) -> Result<Supplier, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "supplier:manage").await?;

        let code = req.code.trim().to_uppercase();
        let currency_code = req
            .currency_code
            .as_deref()
            .map(|c| c.trim().to_uppercase())
            .filter(|c| !c.is_empty());

        let mut tx = pool.begin().await?;
        let exists: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM suppliers WHERE organization_id = $1 AND code = $2")
                .bind(org_id)
                .bind(&code)
                .fetch_optional(&mut *tx)
                .await?;
        if exists.is_some() {
            return Err(AppError::Conflict(format!(
                "Supplier code '{}' already exists in this organization",
                code
            )));
        }

        if let Some(acc_id) = req.payable_account_id {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(acc_id),
                "2010",
                "Payable",
            )
            .await?;
        }
        if let Some(exp_id) = req.default_expense_account_id {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(exp_id),
                "6030",
                "Expense",
            )
            .await?;
        }

        let supplier = sqlx::query_as::<_, Supplier>(
            r#"
            INSERT INTO suppliers (
                tenant_id, organization_id, code, name, legal_name, email, phone, tax_id,
                billing_address, currency_code, payment_terms_days, payable_account_id,
                default_expense_account_id, notes, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
            RETURNING id, tenant_id, organization_id, code, name, legal_name, email, phone, tax_id,
                      billing_address, currency_code, payment_terms_days, payable_account_id,
                      default_expense_account_id, notes, is_active, created_by, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&code)
        .bind(req.name.trim())
        .bind(req.legal_name.as_deref().map(str::trim))
        .bind(req.email.as_deref().map(str::trim))
        .bind(req.phone.as_deref().map(str::trim))
        .bind(req.tax_id.as_deref().map(str::trim))
        .bind(req.billing_address.as_deref().unwrap_or("").trim())
        .bind(&currency_code)
        .bind(req.payment_terms_days.unwrap_or(30))
        .bind(req.payable_account_id)
        .bind(req.default_expense_account_id)
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "supplier.created",
                resource_type: "supplier",
                resource_id: Some(supplier.id),
                previous_values: None,
                new_values: Some(json!({ "code": supplier.code, "name": supplier.name })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(supplier)
    }

    pub async fn update_supplier(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        supplier_id: Uuid,
        req: UpdateSupplierRequest,
    ) -> Result<Supplier, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "supplier:manage").await?;

        let mut tx = pool.begin().await?;
        let prev = Self::fetch_supplier(pool, ctx.tenant_id, org_id, supplier_id).await?;

        if let Some(acc_id) = req.payable_account_id {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(acc_id),
                "2010",
                "Payable",
            )
            .await?;
        }
        if let Some(exp_id) = req.default_expense_account_id {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(exp_id),
                "6030",
                "Expense",
            )
            .await?;
        }

        let updated = sqlx::query_as::<_, Supplier>(
            r#"
            UPDATE suppliers
            SET name = $4, legal_name = $5, email = $6, phone = $7, tax_id = $8,
                billing_address = $9, currency_code = $10, payment_terms_days = $11,
                payable_account_id = $12, default_expense_account_id = $13, notes = $14, is_active = $15
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            RETURNING id, tenant_id, organization_id, code, name, legal_name, email, phone, tax_id,
                      billing_address, currency_code, payment_terms_days, payable_account_id,
                      default_expense_account_id, notes, is_active, created_by, created_at, updated_at
            "#,
        )
        .bind(supplier_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(
            req.name
                .as_deref()
                .map(str::trim)
                .unwrap_or(&prev.name),
        )
        .bind(req.legal_name.or(prev.legal_name))
        .bind(req.email.or(prev.email))
        .bind(req.phone.or(prev.phone))
        .bind(req.tax_id.or(prev.tax_id))
        .bind(
            req.billing_address
                .as_deref()
                .map(str::trim)
                .unwrap_or(&prev.billing_address),
        )
        .bind(
            req.currency_code
                .map(|c| c.trim().to_uppercase())
                .or(prev.currency_code),
        )
        .bind(req.payment_terms_days.unwrap_or(prev.payment_terms_days))
        .bind(req.payable_account_id.or(prev.payable_account_id))
        .bind(
            req.default_expense_account_id
                .or(prev.default_expense_account_id),
        )
        .bind(
            req.notes
                .as_deref()
                .map(str::trim)
                .unwrap_or(&prev.notes),
        )
        .bind(req.is_active.unwrap_or(prev.is_active))
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "supplier.updated",
                resource_type: "supplier",
                resource_id: Some(updated.id),
                previous_values: Some(json!({ "name": prev.name, "is_active": prev.is_active })),
                new_values: Some(json!({ "name": updated.name, "is_active": updated.is_active })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(updated)
    }

    pub async fn list_bills(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: BillFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<Bill>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "bill:read").await?;
        let (page, per_page, offset) = pagination.normalized();

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM bills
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

        let items = sqlx::query_as::<_, Bill>(
            r#"
            SELECT b.id, b.tenant_id, b.organization_id, b.supplier_id, s.name AS supplier_name,
                   b.bill_number, b.supplier_invoice_number, b.issue_date, b.due_date,
                   b.currency_code, b.exchange_rate, b.subtotal, b.tax_total, b.total_amount,
                   b.amount_paid, b.functional_total, b.status, b.notes,
                   b.payable_account_id, b.journal_entry_id, b.created_by, b.approved_by,
                   b.approved_at, b.cancelled_at, b.created_at, b.updated_at
            FROM bills b
            JOIN suppliers s ON s.id = b.supplier_id
            WHERE b.tenant_id = $1 AND b.organization_id = $2
              AND ($3::text IS NULL OR b.status = $3)
              AND ($4::uuid IS NULL OR b.supplier_id = $4)
            ORDER BY b.issue_date DESC, b.created_at DESC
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

    pub async fn get_bill(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        bill_id: Uuid,
    ) -> Result<BillDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "bill:read").await?;
        Self::fetch_bill_detail(pool, ctx.tenant_id, org_id, bill_id).await
    }

    pub async fn create_bill(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateBillRequest,
    ) -> Result<BillDetail, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "bill:create").await?;

        let supplier = Self::fetch_supplier(pool, ctx.tenant_id, org_id, req.supplier_id).await?;
        if !supplier.is_active {
            return Err(AppError::Validation("Supplier is inactive".to_string()));
        }

        let due_date = req
            .due_date
            .unwrap_or_else(|| req.issue_date + Duration::days(supplier.payment_terms_days as i64));
        if due_date < req.issue_date {
            return Err(AppError::Validation(
                "due_date cannot be before issue_date".to_string(),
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
        let mut resolved_lines = Vec::with_capacity(req.lines.len());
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
            resolved_lines.push((l.tax_code_id, l.inventory_item_id));
            billing_inputs.push(BillingLineInput {
                description: l.description.clone(),
                quantity: l.quantity,
                unit_price: l.unit_price,
                tax_rate: rate,
                account_id: l.expense_account_id,
            });
        }
        let totals = compute_billing_totals(&billing_inputs, fx_rate, tx_dp, fn_dp)?;
        for line in &totals.lines {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(line.account_id),
                "6030",
                "Expense",
            )
            .await?;
        }
        if let Some(ap_id) = req.payable_account_id {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(ap_id),
                "2010",
                "Payable",
            )
            .await?;
        }

        let bill_number =
            next_document_number_tx(&mut tx, SequenceKind::Bill, org_id, req.issue_date).await?;

        let bill_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO bills (
                tenant_id, organization_id, supplier_id, bill_number, supplier_invoice_number,
                issue_date, due_date, currency_code, exchange_rate, subtotal, tax_total,
                total_amount, functional_total, status, notes, payable_account_id, created_by
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, 'draft', $14, $15, $16
            )
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(supplier.id)
        .bind(&bill_number)
        .bind(req.supplier_invoice_number.as_deref().map(str::trim))
        .bind(req.issue_date)
        .bind(due_date)
        .bind(&doc_ccy)
        .bind(fx_rate)
        .bind(totals.subtotal)
        .bind(totals.tax_total)
        .bind(totals.total_amount)
        .bind(totals.functional_total)
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(req.payable_account_id.or(supplier.payable_account_id))
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        Self::insert_lines_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            bill_id,
            &totals.lines,
            &resolved_lines,
        )
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bill.created",
                resource_type: "bill",
                resource_id: Some(bill_id),
                previous_values: None,
                new_values: Some(json!({
                    "bill_number": bill_number,
                    "supplier_id": supplier.id,
                    "currency_code": doc_ccy,
                    "total_amount": totals.total_amount.to_string()
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_bill_detail(pool, ctx.tenant_id, org_id, bill_id).await
    }

    pub async fn update_bill(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        bill_id: Uuid,
        req: UpdateBillRequest,
    ) -> Result<BillDetail, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "bill:create").await?;

        let mut tx = pool.begin().await?;
        let prev = Self::fetch_bill_for_update_tx(&mut tx, ctx.tenant_id, org_id, bill_id).await?;
        if prev.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft bills can be modified (status: '{}')",
                prev.status
            )));
        }

        let supplier_id = req.supplier_id.unwrap_or(prev.supplier_id);
        let supplier = Self::fetch_supplier(pool, ctx.tenant_id, org_id, supplier_id).await?;
        let issue_date = req.issue_date.unwrap_or(prev.issue_date);
        let due_date = req.due_date.unwrap_or(prev.due_date);
        if due_date < issue_date {
            return Err(AppError::Validation(
                "due_date cannot be before issue_date".to_string(),
            ));
        }

        let existing_lines = Self::fetch_bill_lines(pool, bill_id).await?;
        let line_inputs: Vec<BillLineInput> = match req.lines {
            Some(lines) => lines,
            None => existing_lines
                .iter()
                .map(|l| BillLineInput {
                    description: l.description.clone(),
                    quantity: l.quantity,
                    unit_price: l.unit_price,
                    tax_rate: l.tax_rate,
                    tax_code_id: l.tax_code_id,
                    inventory_item_id: l.inventory_item_id,
                    expense_account_id: l.expense_account_id,
                })
                .collect(),
        };

        let req_ccy = req
            .currency_code
            .unwrap_or_else(|| prev.currency_code.clone());
        let (_fn_ccy, doc_ccy, fx_rate, tx_dp, fn_dp) = resolve_org_fx(
            pool,
            ctx.tenant_id,
            org_id,
            Some(&req_ccy),
            issue_date,
            req.exchange_rate.or(Some(prev.exchange_rate)),
        )
        .await?;

        let mut resolved_lines = Vec::with_capacity(line_inputs.len());
        let mut billing_inputs = Vec::with_capacity(line_inputs.len());
        for l in &line_inputs {
            let rate = if let Some(tid) = l.tax_code_id {
                TaxationService::resolve_effective_rate_tx(
                    &mut tx,
                    ctx.tenant_id,
                    org_id,
                    tid,
                    issue_date,
                    false,
                )
                .await?
                .0
            } else {
                l.tax_rate
            };
            resolved_lines.push((l.tax_code_id, l.inventory_item_id));
            billing_inputs.push(BillingLineInput {
                description: l.description.clone(),
                quantity: l.quantity,
                unit_price: l.unit_price,
                tax_rate: rate,
                account_id: l.expense_account_id,
            });
        }
        let totals = compute_billing_totals(&billing_inputs, fx_rate, tx_dp, fn_dp)?;

        for line in &totals.lines {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(line.account_id),
                "6030",
                "Expense",
            )
            .await?;
        }

        sqlx::query(
            r#"
            UPDATE bills
            SET supplier_id = $4, supplier_invoice_number = $5, issue_date = $6, due_date = $7,
                currency_code = $8, exchange_rate = $9, subtotal = $10, tax_total = $11,
                total_amount = $12, functional_total = $13, notes = $14, payable_account_id = $15
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(bill_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(supplier.id)
        .bind(req.supplier_invoice_number.or(prev.supplier_invoice_number))
        .bind(issue_date)
        .bind(due_date)
        .bind(&doc_ccy)
        .bind(fx_rate)
        .bind(totals.subtotal)
        .bind(totals.tax_total)
        .bind(totals.total_amount)
        .bind(totals.functional_total)
        .bind(req.notes.as_deref().map(str::trim).unwrap_or(&prev.notes))
        .bind(req.payable_account_id.or(prev.payable_account_id))
        .execute(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM bill_lines WHERE bill_id = $1")
            .bind(bill_id)
            .execute(&mut *tx)
            .await?;
        Self::insert_lines_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            bill_id,
            &totals.lines,
            &resolved_lines,
        )
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bill.updated",
                resource_type: "bill",
                resource_id: Some(bill_id),
                previous_values: Some(json!({ "total_amount": prev.total_amount.to_string() })),
                new_values: Some(json!({ "total_amount": totals.total_amount.to_string() })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_bill_detail(pool, ctx.tenant_id, org_id, bill_id).await
    }

    /// Approves a draft supplier bill and atomically posts a balanced double-entry journal:
    /// Debit Expense/Asset (`line_subtotal`), Debit Input Tax (`tax_total`), Credit Accounts Payable (`total_amount`).
    pub async fn approve_bill(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        bill_id: Uuid,
    ) -> Result<BillDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "bill:approve").await?;

        let mut tx = pool.begin().await?;
        let bill = Self::fetch_bill_for_update_tx(&mut tx, ctx.tenant_id, org_id, bill_id).await?;
        if bill.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft bills can be approved (status: '{}')",
                bill.status
            )));
        }

        let lines = Self::fetch_bill_lines_tx(&mut tx, bill_id).await?;
        if lines.is_empty() || bill.total_amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Bill must have valid positive lines before approval".to_string(),
            ));
        }

        let ap_account_id = resolve_org_account_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            bill.payable_account_id,
            "2010",
            "Accounts Payable",
        )
        .await?;

        let mut journal_lines = Vec::with_capacity(lines.len() + 2);
        for l in &lines {
            journal_lines.push(JournalLineInput {
                account_id: l.expense_account_id,
                description: Some(l.description.clone()),
                debit_amount: l.line_subtotal,
                credit_amount: Decimal::ZERO,
            });
        }

        if bill.tax_total > Decimal::ZERO {
            let tax_account_id = resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                None,
                "2200",
                "Input Tax / Tax Payable",
            )
            .await?;
            journal_lines.push(JournalLineInput {
                account_id: tax_account_id,
                description: Some(format!("Input Tax on {}", bill.bill_number)),
                debit_amount: bill.tax_total,
                credit_amount: Decimal::ZERO,
            });
        }

        journal_lines.push(JournalLineInput {
            account_id: ap_account_id,
            description: Some(format!(
                "AP Bill {} — {}",
                bill.bill_number, bill.supplier_name
            )),
            debit_amount: Decimal::ZERO,
            credit_amount: bill.total_amount,
        });

        let journal_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: bill.issue_date,
                posting_date: bill.issue_date,
                currency_code: bill.currency_code.clone(),
                exchange_rate: bill.exchange_rate,
                exchange_rate_date: Some(bill.issue_date),
                exchange_rate_source: "bill_approval".to_string(),
                reference_number: bill
                    .supplier_invoice_number
                    .clone()
                    .or_else(|| Some(bill.bill_number.clone())),
                description: format!(
                    "Supplier Bill {} ({})",
                    bill.bill_number, bill.supplier_name
                ),
                source_type: "bill".to_string(),
                source_id: bill.id,
                lines: journal_lines,
            },
        )
        .await?;

        sqlx::query(
            r#"
            UPDATE bills
            SET status = 'approved', payable_account_id = $4, journal_entry_id = $5,
                approved_by = $6, approved_at = NOW()
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(bill.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(ap_account_id)
        .bind(journal_id)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        for l in &lines {
            if let Some(item_id) = l.inventory_item_id {
                let item_inv_acc: Option<Uuid> = sqlx::query_scalar(
                    "SELECT inventory_account_id FROM inventory_items WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
                )
                .bind(item_id)
                .bind(ctx.tenant_id)
                .bind(org_id)
                .fetch_optional(&mut *tx)
                .await?
                .flatten();

                let already_debited_inventory =
                    item_inv_acc == Some(l.expense_account_id) || l.expense_account_code == "1200";
                let unit_cost = ((l.line_subtotal * bill.exchange_rate) / l.quantity).round_dp(4);

                InventoryService::record_movement_internal_tx(
                    &mut tx,
                    ctx,
                    org_id,
                    item_id,
                    RecordStockMovementRequest {
                        movement_type: "purchase_receipt".to_string(),
                        movement_date: bill.issue_date,
                        quantity: l.quantity,
                        unit_cost: Some(unit_cost),
                        reference: Some(bill.bill_number.clone()),
                        notes: Some(format!("Received via Bill {}", bill.bill_number)),
                        offset_account_id: if already_debited_inventory {
                            None
                        } else {
                            Some(l.expense_account_id)
                        },
                    },
                    !already_debited_inventory,
                    Some(journal_id),
                )
                .await?;
            }
        }

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bill.approved",
                resource_type: "bill",
                resource_id: Some(bill.id),
                previous_values: Some(json!({ "status": bill.status })),
                new_values: Some(json!({ "status": "approved", "journal_entry_id": journal_id })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_bill_detail(pool, ctx.tenant_id, org_id, bill.id).await
    }

    /// Pays an approved supplier bill (partial or full) and posts AP Debit / Cash Credit journal atomically.
    pub async fn pay_bill(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        bill_id: Uuid,
        req: PayBillRequest,
    ) -> Result<BillDetail, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "bill:pay").await?;

        if req.amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Payment amount must be greater than zero".to_string(),
            ));
        }

        let mut tx = pool.begin().await?;
        let bill = Self::fetch_bill_for_update_tx(&mut tx, ctx.tenant_id, org_id, bill_id).await?;
        if !matches!(bill.status.as_str(), "approved" | "partially_paid") {
            return Err(AppError::Conflict(format!(
                "Cannot pay bill in status '{}'",
                bill.status
            )));
        }

        let remaining = bill.total_amount - bill.amount_paid;
        if req.amount > remaining {
            return Err(AppError::Validation(format!(
                "Payment amount ({}) exceeds remaining bill balance ({})",
                req.amount, remaining
            )));
        }

        let cash_account_id = resolve_org_account_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.cash_account_id,
            "1010",
            "Cash and Cash Equivalents",
        )
        .await?;
        let ap_account_id = resolve_org_account_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            bill.payable_account_id,
            "2010",
            "Accounts Payable",
        )
        .await?;

        let (_fn_ccy, _doc_ccy, fx_rate, _tx_dp, fn_dp) = resolve_org_fx(
            pool,
            ctx.tenant_id,
            org_id,
            Some(&bill.currency_code),
            req.payment_date,
            req.exchange_rate.or(Some(bill.exchange_rate)),
        )
        .await?;
        let functional_amount = (req.amount * fx_rate).round_dp(fn_dp);
        let payment_number =
            next_document_number_tx(&mut tx, SequenceKind::Payment, org_id, req.payment_date)
                .await?;
        let payment_method = req
            .payment_method
            .unwrap_or_else(|| "bank_transfer".to_string())
            .trim()
            .to_lowercase();

        let journal_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: req.payment_date,
                posting_date: req.payment_date,
                currency_code: bill.currency_code.clone(),
                exchange_rate: fx_rate,
                exchange_rate_date: Some(req.payment_date),
                exchange_rate_source: "supplier_payment".to_string(),
                reference_number: Some(payment_number.clone()),
                description: format!(
                    "Supplier payment {} for Bill {} ({})",
                    payment_number, bill.bill_number, bill.supplier_name
                ),
                source_type: "bill_payment".to_string(),
                source_id: bill.id,
                lines: vec![
                    JournalLineInput {
                        account_id: ap_account_id,
                        description: Some(format!("Settle AP Bill {}", bill.bill_number)),
                        debit_amount: req.amount,
                        credit_amount: Decimal::ZERO,
                    },
                    JournalLineInput {
                        account_id: cash_account_id,
                        description: Some(format!(
                            "Payment {} ({})",
                            payment_number, bill.bill_number
                        )),
                        debit_amount: Decimal::ZERO,
                        credit_amount: req.amount,
                    },
                ],
            },
        )
        .await?;

        sqlx::query(
            r#"
            INSERT INTO payments (
                tenant_id, organization_id, payment_number, payment_type, bill_id,
                payment_date, currency_code, exchange_rate, amount, functional_amount,
                payment_method, reference, notes, cash_account_id, journal_entry_id, created_by
            )
            VALUES (
                $1, $2, $3, 'supplier_payment', $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15
            )
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&payment_number)
        .bind(bill.id)
        .bind(req.payment_date)
        .bind(&bill.currency_code)
        .bind(fx_rate)
        .bind(req.amount)
        .bind(functional_amount)
        .bind(&payment_method)
        .bind(req.reference.as_deref().map(str::trim))
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(cash_account_id)
        .bind(journal_id)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        let new_paid = bill.amount_paid + req.amount;
        let new_status = if new_paid >= bill.total_amount {
            "paid"
        } else {
            "partially_paid"
        };

        sqlx::query(
            "UPDATE bills SET amount_paid = $4, status = $5 WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(bill.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(new_paid)
        .bind(new_status)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bill.payment_recorded",
                resource_type: "bill",
                resource_id: Some(bill.id),
                previous_values: Some(json!({
                    "status": bill.status,
                    "amount_paid": bill.amount_paid.to_string()
                })),
                new_values: Some(json!({
                    "status": new_status,
                    "amount_paid": new_paid.to_string(),
                    "payment_number": payment_number,
                    "journal_entry_id": journal_id
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_bill_detail(pool, ctx.tenant_id, org_id, bill.id).await
    }

    pub async fn cancel_bill(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        bill_id: Uuid,
        req: CancelDocumentRequest,
    ) -> Result<BillDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "bill:cancel").await?;

        let mut tx = pool.begin().await?;
        let bill = Self::fetch_bill_for_update_tx(&mut tx, ctx.tenant_id, org_id, bill_id).await?;
        if bill.status == "cancelled" {
            return Err(AppError::Conflict("Bill is already cancelled".to_string()));
        }
        if bill.amount_paid > Decimal::ZERO {
            return Err(AppError::Conflict(
                "Bills with recorded payments cannot be cancelled".to_string(),
            ));
        }

        if let Some(je_id) = bill.journal_entry_id {
            JournalService::reverse_tx(
                &mut tx,
                ctx,
                org_id,
                je_id,
                ReverseJournalRequest {
                    reversal_date: Some(bill.issue_date),
                    reason: Some(
                        req.reason
                            .unwrap_or_else(|| format!("Cancelled bill {}", bill.bill_number)),
                    ),
                },
            )
            .await?;
        }

        sqlx::query(
            "UPDATE bills SET status = 'cancelled', cancelled_at = NOW() WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(bill.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bill.cancelled",
                resource_type: "bill",
                resource_id: Some(bill.id),
                previous_values: Some(json!({ "status": bill.status })),
                new_values: Some(json!({ "status": "cancelled" })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_bill_detail(pool, ctx.tenant_id, org_id, bill.id).await
    }

    async fn fetch_supplier(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        supplier_id: Uuid,
    ) -> Result<Supplier, AppError> {
        sqlx::query_as::<_, Supplier>(
            r#"
            SELECT id, tenant_id, organization_id, code, name, legal_name, email, phone, tax_id,
                   billing_address, currency_code, payment_terms_days, payable_account_id,
                   default_expense_account_id, notes, is_active, created_by, created_at, updated_at
            FROM suppliers
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(supplier_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Supplier not found".to_string()))
    }

    async fn fetch_bill_for_update_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        bill_id: Uuid,
    ) -> Result<Bill, AppError> {
        sqlx::query_as::<_, Bill>(
            r#"
            SELECT b.id, b.tenant_id, b.organization_id, b.supplier_id, s.name AS supplier_name,
                   b.bill_number, b.supplier_invoice_number, b.issue_date, b.due_date,
                   b.currency_code, b.exchange_rate, b.subtotal, b.tax_total, b.total_amount,
                   b.amount_paid, b.functional_total, b.status, b.notes,
                   b.payable_account_id, b.journal_entry_id, b.created_by, b.approved_by,
                   b.approved_at, b.cancelled_at, b.created_at, b.updated_at
            FROM bills b
            JOIN suppliers s ON s.id = b.supplier_id
            WHERE b.id = $1 AND b.tenant_id = $2 AND b.organization_id = $3
            FOR UPDATE OF b
            "#,
        )
        .bind(bill_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Bill not found".to_string()))
    }

    async fn fetch_bill_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        bill_id: Uuid,
    ) -> Result<BillDetail, AppError> {
        let bill = sqlx::query_as::<_, Bill>(
            r#"
            SELECT b.id, b.tenant_id, b.organization_id, b.supplier_id, s.name AS supplier_name,
                   b.bill_number, b.supplier_invoice_number, b.issue_date, b.due_date,
                   b.currency_code, b.exchange_rate, b.subtotal, b.tax_total, b.total_amount,
                   b.amount_paid, b.functional_total, b.status, b.notes,
                   b.payable_account_id, b.journal_entry_id, b.created_by, b.approved_by,
                   b.approved_at, b.cancelled_at, b.created_at, b.updated_at
            FROM bills b
            JOIN suppliers s ON s.id = b.supplier_id
            WHERE b.id = $1 AND b.tenant_id = $2 AND b.organization_id = $3
            "#,
        )
        .bind(bill_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Bill not found".to_string()))?;

        let lines = Self::fetch_bill_lines(pool, bill_id).await?;
        let payments = sqlx::query_as::<_, PaymentRecord>(
            r#"
            SELECT id, tenant_id, organization_id, payment_number, payment_type, invoice_id, bill_id,
                   payment_date, currency_code, exchange_rate, amount, functional_amount,
                   payment_method, reference, notes, cash_account_id, journal_entry_id, created_by, created_at
            FROM payments
            WHERE bill_id = $1
            ORDER BY payment_date ASC, created_at ASC
            "#,
        )
        .bind(bill_id)
        .fetch_all(pool)
        .await?;

        Ok(BillDetail {
            bill,
            lines,
            payments,
        })
    }

    async fn fetch_bill_lines(pool: &PgPool, bill_id: Uuid) -> Result<Vec<BillLine>, AppError> {
        let lines = sqlx::query_as::<_, BillLine>(
            r#"
            SELECT bl.id, bl.tenant_id, bl.organization_id, bl.bill_id, bl.line_number,
                   bl.description, bl.quantity, bl.unit_price, bl.tax_rate, bl.tax_amount,
                   bl.line_subtotal, bl.line_total, bl.expense_account_id, bl.tax_code_id,
                   bl.inventory_item_id,
                   coa.code AS expense_account_code, coa.name AS expense_account_name,
                   bl.created_at
            FROM bill_lines bl
            JOIN chart_of_accounts coa ON coa.id = bl.expense_account_id
            WHERE bl.bill_id = $1
            ORDER BY bl.line_number ASC
            "#,
        )
        .bind(bill_id)
        .fetch_all(pool)
        .await?;
        Ok(lines)
    }

    async fn fetch_bill_lines_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        bill_id: Uuid,
    ) -> Result<Vec<BillLine>, AppError> {
        let lines = sqlx::query_as::<_, BillLine>(
            r#"
            SELECT bl.id, bl.tenant_id, bl.organization_id, bl.bill_id, bl.line_number,
                   bl.description, bl.quantity, bl.unit_price, bl.tax_rate, bl.tax_amount,
                   bl.line_subtotal, bl.line_total, bl.expense_account_id, bl.tax_code_id,
                   bl.inventory_item_id,
                   coa.code AS expense_account_code, coa.name AS expense_account_name,
                   bl.created_at
            FROM bill_lines bl
            JOIN chart_of_accounts coa ON coa.id = bl.expense_account_id
            WHERE bl.bill_id = $1
            ORDER BY bl.line_number ASC
            "#,
        )
        .bind(bill_id)
        .fetch_all(&mut **tx)
        .await?;
        Ok(lines)
    }

    async fn insert_lines_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        bill_id: Uuid,
        lines: &[crate::common::billing::ComputedBillingLine],
        line_meta: &[(Option<Uuid>, Option<Uuid>)],
    ) -> Result<(), AppError> {
        for (idx, l) in lines.iter().enumerate() {
            let (tax_code_id, inv_item_id) = line_meta.get(idx).copied().unwrap_or((None, None));
            if let Some(item_id) = inv_item_id {
                let exists: Option<Uuid> = sqlx::query_scalar(
                    "SELECT id FROM inventory_items WHERE id = $1 AND tenant_id = $2 AND organization_id = $3 AND is_active = TRUE",
                )
                .bind(item_id)
                .bind(tenant_id)
                .bind(org_id)
                .fetch_optional(&mut **tx)
                .await?;
                if exists.is_none() {
                    return Err(AppError::Validation(format!(
                        "Line {}: Inventory item not found or inactive",
                        l.line_number
                    )));
                }
            }
            sqlx::query(
                r#"
                INSERT INTO bill_lines (
                    tenant_id, organization_id, bill_id, line_number, description,
                    quantity, unit_price, tax_rate, tax_amount, line_subtotal, line_total,
                    expense_account_id, tax_code_id, inventory_item_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
                "#,
            )
            .bind(tenant_id)
            .bind(org_id)
            .bind(bill_id)
            .bind(l.line_number)
            .bind(&l.description)
            .bind(l.quantity)
            .bind(l.unit_price)
            .bind(l.tax_rate)
            .bind(l.tax_amount)
            .bind(l.line_subtotal)
            .bind(l.line_total)
            .bind(l.account_id)
            .bind(tax_code_id)
            .bind(inv_item_id)
            .execute(&mut **tx)
            .await?;
        }
        Ok(())
    }

    pub async fn get_aging(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        as_of_date: Option<NaiveDate>,
    ) -> Result<AgingReport, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "bill:read").await?;
        let as_of = as_of_date.unwrap_or_else(|| Utc::now().date_naive());

        let (fn_ccy, fn_dp): (String, i16) = sqlx::query_as(
            r#"
            SELECT o.functional_currency, c.decimal_places
            FROM organizations o
            JOIN currencies c ON c.code = o.functional_currency
            WHERE o.id = $1 AND o.tenant_id = $2
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".to_string()))?;

        let rows = sqlx::query_as::<_, OpenAgingRow>(
            r#"
            SELECT b.id AS document_id, b.bill_number AS document_number,
                   b.supplier_id AS party_id, s.code AS party_code, s.name AS party_name,
                   b.issue_date, b.due_date, b.currency_code, b.exchange_rate,
                   b.total_amount, b.amount_paid, b.status
            FROM bills b
            JOIN suppliers s ON s.id = b.supplier_id
            WHERE b.tenant_id = $1 AND b.organization_id = $2
              AND b.status IN ('approved', 'partially_paid')
              AND b.issue_date <= $3
            ORDER BY b.due_date ASC, b.bill_number ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(as_of)
        .fetch_all(pool)
        .await?;

        Ok(build_aging_report(
            org_id,
            fn_ccy,
            fn_dp as u32,
            as_of,
            rows,
        ))
    }

    pub async fn get_supplier_statement(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        supplier_id: Uuid,
        start_date: Option<NaiveDate>,
        end_date: Option<NaiveDate>,
    ) -> Result<PartyStatement, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "supplier:read").await?;
        let supplier = Self::fetch_supplier(pool, ctx.tenant_id, org_id, supplier_id).await?;
        let org_ccy: String =
            sqlx::query_scalar("SELECT functional_currency FROM organizations WHERE id = $1")
                .bind(org_id)
                .fetch_one(pool)
                .await?;
        let ccy = supplier.currency_code.clone().unwrap_or(org_ccy);

        #[derive(sqlx::FromRow)]
        struct RawStmtRow {
            entry_date: NaiveDate,
            entry_type: String,
            reference: String,
            description: String,
            currency_code: String,
            debit_amount: Decimal,
            credit_amount: Decimal,
            status: String,
        }

        let rows = sqlx::query_as::<_, RawStmtRow>(
            r#"
            SELECT issue_date AS entry_date, 'bill' AS entry_type, bill_number AS reference,
                   COALESCE(NULLIF(notes, ''), COALESCE(supplier_invoice_number, 'Supplier Bill')) AS description,
                   currency_code, 0::NUMERIC(19, 4) AS debit_amount, total_amount AS credit_amount,
                   status
            FROM bills
            WHERE tenant_id = $1 AND organization_id = $2 AND supplier_id = $3
              AND status NOT IN ('draft', 'cancelled')
              AND ($4::date IS NULL OR issue_date >= $4)
              AND ($5::date IS NULL OR issue_date <= $5)
            UNION ALL
            SELECT p.payment_date AS entry_date, 'payment' AS entry_type, p.payment_number AS reference,
                   COALESCE(NULLIF(p.reference, ''), 'Payment for ' || b.bill_number) AS description,
                   p.currency_code, p.amount AS debit_amount, 0::NUMERIC(19, 4) AS credit_amount,
                   'posted' AS status
            FROM payments p
            JOIN bills b ON b.id = p.bill_id
            WHERE p.tenant_id = $1 AND p.organization_id = $2 AND b.supplier_id = $3
              AND ($4::date IS NULL OR p.payment_date >= $4)
              AND ($5::date IS NULL OR p.payment_date <= $5)
            ORDER BY entry_date ASC, entry_type ASC, reference ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(supplier_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(pool)
        .await?;

        // AP balance (credits = bills owed, debits = vendor payments made)
        let mut running = Decimal::ZERO;
        let mut total_billed = Decimal::ZERO;
        let mut total_paid = Decimal::ZERO;
        let mut entries = Vec::with_capacity(rows.len());

        for r in rows {
            running += r.credit_amount - r.debit_amount;
            total_billed += r.credit_amount;
            total_paid += r.debit_amount;
            entries.push(StatementEntry {
                entry_date: r.entry_date,
                entry_type: r.entry_type,
                reference: r.reference,
                description: r.description,
                currency_code: r.currency_code,
                debit_amount: r.debit_amount,
                credit_amount: r.credit_amount,
                running_balance: running,
                status: r.status,
            });
        }

        Ok(PartyStatement {
            organization_id: org_id,
            party_id: supplier.id,
            party_code: supplier.code,
            party_name: supplier.name,
            currency_code: ccy,
            start_date,
            end_date,
            total_invoiced: total_billed,
            total_paid,
            closing_balance: running,
            entries,
        })
    }
}
