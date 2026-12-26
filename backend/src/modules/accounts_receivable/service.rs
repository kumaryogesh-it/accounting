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
    export::{render_pdf, ExportTable},
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::modules::{
    accounts_receivable::model::{
        CancelDocumentRequest, CreateCustomerRequest, CreateInvoiceRequest, Customer, Invoice,
        InvoiceDetail, InvoiceFilter, InvoiceLine, InvoiceLineInput, PartyFilter, PaymentRecord,
        RecordInvoicePaymentRequest, UpdateCustomerRequest, UpdateInvoiceRequest,
    },
    audit::{model::AuditEvent, service::AuditService},
    inventory::{model::RecordStockMovementRequest, service::InventoryService},
    journal_entries::{
        model::{JournalLineInput, ReverseJournalRequest},
        service::{JournalService, SystemJournalParams},
    },
    rbac::service::RbacService,
    taxation::service::TaxationService,
};

pub struct AccountsReceivableService;

impl AccountsReceivableService {
    pub async fn list_customers(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: PartyFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<Customer>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "customer:read").await?;
        let (page, per_page, offset) = pagination.normalized();
        let search = filter.search.as_ref().map(|s| format!("%{}%", s.trim()));

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM customers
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

        let items = sqlx::query_as::<_, Customer>(
            r#"
            SELECT id, tenant_id, organization_id, code, name, legal_name, email, phone, tax_id,
                   billing_address, currency_code, payment_terms_days, receivable_account_id,
                   notes, is_active, created_by, created_at, updated_at
            FROM customers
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

    pub async fn get_customer(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        customer_id: Uuid,
    ) -> Result<Customer, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "customer:read").await?;
        Self::fetch_customer(pool, ctx.tenant_id, org_id, customer_id).await
    }

    pub async fn create_customer(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateCustomerRequest,
    ) -> Result<Customer, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "customer:manage").await?;

        let code = req.code.trim().to_uppercase();
        let currency_code = req
            .currency_code
            .as_deref()
            .map(|c| c.trim().to_uppercase())
            .filter(|c| !c.is_empty());

        let mut tx = pool.begin().await?;
        let exists: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM customers WHERE organization_id = $1 AND code = $2")
                .bind(org_id)
                .bind(&code)
                .fetch_optional(&mut *tx)
                .await?;
        if exists.is_some() {
            return Err(AppError::Conflict(format!(
                "Customer code '{}' already exists in this organization",
                code
            )));
        }

        if let Some(acc_id) = req.receivable_account_id {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(acc_id),
                "1100",
                "Receivable",
            )
            .await?;
        }

        let customer = sqlx::query_as::<_, Customer>(
            r#"
            INSERT INTO customers (
                tenant_id, organization_id, code, name, legal_name, email, phone, tax_id,
                billing_address, currency_code, payment_terms_days, receivable_account_id,
                notes, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            RETURNING id, tenant_id, organization_id, code, name, legal_name, email, phone, tax_id,
                      billing_address, currency_code, payment_terms_days, receivable_account_id,
                      notes, is_active, created_by, created_at, updated_at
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
        .bind(req.receivable_account_id)
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "customer.created",
                resource_type: "customer",
                resource_id: Some(customer.id),
                previous_values: None,
                new_values: Some(json!({ "code": customer.code, "name": customer.name })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(customer)
    }

    pub async fn update_customer(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        customer_id: Uuid,
        req: UpdateCustomerRequest,
    ) -> Result<Customer, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "customer:manage").await?;

        let mut tx = pool.begin().await?;
        let prev = Self::fetch_customer(pool, ctx.tenant_id, org_id, customer_id).await?;

        if let Some(acc_id) = req.receivable_account_id {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(acc_id),
                "1100",
                "Receivable",
            )
            .await?;
        }

        let updated = sqlx::query_as::<_, Customer>(
            r#"
            UPDATE customers
            SET name = $4, legal_name = $5, email = $6, phone = $7, tax_id = $8,
                billing_address = $9, currency_code = $10, payment_terms_days = $11,
                receivable_account_id = $12, notes = $13, is_active = $14
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            RETURNING id, tenant_id, organization_id, code, name, legal_name, email, phone, tax_id,
                      billing_address, currency_code, payment_terms_days, receivable_account_id,
                      notes, is_active, created_by, created_at, updated_at
            "#,
        )
        .bind(customer_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.name.as_deref().map(str::trim).unwrap_or(&prev.name))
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
        .bind(req.receivable_account_id.or(prev.receivable_account_id))
        .bind(req.notes.as_deref().map(str::trim).unwrap_or(&prev.notes))
        .bind(req.is_active.unwrap_or(prev.is_active))
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "customer.updated",
                resource_type: "customer",
                resource_id: Some(updated.id),
                previous_values: Some(json!({ "name": prev.name, "is_active": prev.is_active })),
                new_values: Some(json!({ "name": updated.name, "is_active": updated.is_active })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(updated)
    }

    pub async fn list_invoices(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: InvoiceFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<Invoice>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:read").await?;
        let (page, per_page, offset) = pagination.normalized();

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM invoices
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

        let items = sqlx::query_as::<_, Invoice>(
            r#"
            SELECT i.id, i.tenant_id, i.organization_id, i.customer_id, c.name AS customer_name,
                   i.invoice_number, i.reference_number, i.issue_date, i.due_date,
                   i.currency_code, i.exchange_rate, i.subtotal, i.tax_total, i.total_amount,
                   i.amount_paid, i.functional_total, i.status, i.notes,
                   i.receivable_account_id, i.journal_entry_id, i.created_by, i.approved_by,
                   i.approved_at, i.sent_at, i.cancelled_at, i.created_at, i.updated_at
            FROM invoices i
            JOIN customers c ON c.id = i.customer_id
            WHERE i.tenant_id = $1 AND i.organization_id = $2
              AND ($3::text IS NULL OR i.status = $3)
              AND ($4::uuid IS NULL OR i.customer_id = $4)
            ORDER BY i.issue_date DESC, i.created_at DESC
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

    pub async fn get_invoice(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        invoice_id: Uuid,
    ) -> Result<InvoiceDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:read").await?;
        Self::fetch_invoice_detail(pool, ctx.tenant_id, org_id, invoice_id).await
    }

    pub async fn create_invoice(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateInvoiceRequest,
    ) -> Result<InvoiceDetail, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:create").await?;

        let customer = Self::fetch_customer(pool, ctx.tenant_id, org_id, req.customer_id).await?;
        if !customer.is_active {
            return Err(AppError::Validation("Customer is inactive".to_string()));
        }

        let due_date = req
            .due_date
            .unwrap_or_else(|| req.issue_date + Duration::days(customer.payment_terms_days as i64));
        if due_date < req.issue_date {
            return Err(AppError::Validation(
                "due_date cannot be before issue_date".to_string(),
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
                    true,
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
                account_id: l.revenue_account_id,
            });
        }
        let totals = compute_billing_totals(&billing_inputs, fx_rate, tx_dp, fn_dp)?;
        for line in &totals.lines {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(line.account_id),
                "4010",
                "Revenue",
            )
            .await?;
        }
        if let Some(ar_id) = req.receivable_account_id {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(ar_id),
                "1100",
                "Receivable",
            )
            .await?;
        }

        let invoice_number =
            next_document_number_tx(&mut tx, SequenceKind::Invoice, org_id, req.issue_date).await?;

        let invoice_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO invoices (
                tenant_id, organization_id, customer_id, invoice_number, reference_number,
                issue_date, due_date, currency_code, exchange_rate, subtotal, tax_total,
                total_amount, functional_total, status, notes, receivable_account_id, created_by
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, 'draft', $14, $15, $16
            )
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(customer.id)
        .bind(&invoice_number)
        .bind(req.reference_number.as_deref().map(str::trim))
        .bind(req.issue_date)
        .bind(due_date)
        .bind(&doc_ccy)
        .bind(fx_rate)
        .bind(totals.subtotal)
        .bind(totals.tax_total)
        .bind(totals.total_amount)
        .bind(totals.functional_total)
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(req.receivable_account_id.or(customer.receivable_account_id))
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        Self::insert_lines_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            invoice_id,
            &totals.lines,
            &resolved_lines,
        )
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "invoice.created",
                resource_type: "invoice",
                resource_id: Some(invoice_id),
                previous_values: None,
                new_values: Some(json!({
                    "invoice_number": invoice_number,
                    "customer_id": customer.id,
                    "currency_code": doc_ccy,
                    "total_amount": totals.total_amount.to_string()
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_invoice_detail(pool, ctx.tenant_id, org_id, invoice_id).await
    }

    pub async fn update_invoice(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        invoice_id: Uuid,
        req: UpdateInvoiceRequest,
    ) -> Result<InvoiceDetail, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:create").await?;

        let mut tx = pool.begin().await?;
        let prev =
            Self::fetch_invoice_for_update_tx(&mut tx, ctx.tenant_id, org_id, invoice_id).await?;
        if prev.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft invoices can be modified (status: '{}')",
                prev.status
            )));
        }

        let customer_id = req.customer_id.unwrap_or(prev.customer_id);
        let customer = Self::fetch_customer(pool, ctx.tenant_id, org_id, customer_id).await?;
        let issue_date = req.issue_date.unwrap_or(prev.issue_date);
        let due_date = req.due_date.unwrap_or(prev.due_date);
        if due_date < issue_date {
            return Err(AppError::Validation(
                "due_date cannot be before issue_date".to_string(),
            ));
        }

        let existing_lines = Self::fetch_invoice_lines(pool, invoice_id).await?;
        let line_inputs: Vec<InvoiceLineInput> = match req.lines {
            Some(lines) => lines,
            None => existing_lines
                .iter()
                .map(|l| InvoiceLineInput {
                    description: l.description.clone(),
                    quantity: l.quantity,
                    unit_price: l.unit_price,
                    tax_rate: l.tax_rate,
                    tax_code_id: l.tax_code_id,
                    inventory_item_id: l.inventory_item_id,
                    revenue_account_id: l.revenue_account_id,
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
                    true,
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
                account_id: l.revenue_account_id,
            });
        }
        let totals = compute_billing_totals(&billing_inputs, fx_rate, tx_dp, fn_dp)?;

        for line in &totals.lines {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(line.account_id),
                "4010",
                "Revenue",
            )
            .await?;
        }

        sqlx::query(
            r#"
            UPDATE invoices
            SET customer_id = $4, reference_number = $5, issue_date = $6, due_date = $7,
                currency_code = $8, exchange_rate = $9, subtotal = $10, tax_total = $11,
                total_amount = $12, functional_total = $13, notes = $14, receivable_account_id = $15
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(invoice_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(customer.id)
        .bind(req.reference_number.or(prev.reference_number))
        .bind(issue_date)
        .bind(due_date)
        .bind(&doc_ccy)
        .bind(fx_rate)
        .bind(totals.subtotal)
        .bind(totals.tax_total)
        .bind(totals.total_amount)
        .bind(totals.functional_total)
        .bind(req.notes.as_deref().map(str::trim).unwrap_or(&prev.notes))
        .bind(req.receivable_account_id.or(prev.receivable_account_id))
        .execute(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM invoice_lines WHERE invoice_id = $1")
            .bind(invoice_id)
            .execute(&mut *tx)
            .await?;
        Self::insert_lines_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            invoice_id,
            &totals.lines,
            &resolved_lines,
        )
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "invoice.updated",
                resource_type: "invoice",
                resource_id: Some(invoice_id),
                previous_values: Some(json!({ "total_amount": prev.total_amount.to_string() })),
                new_values: Some(json!({ "total_amount": totals.total_amount.to_string() })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_invoice_detail(pool, ctx.tenant_id, org_id, invoice_id).await
    }

    /// Approves a draft invoice and atomically posts a balanced double-entry journal:
    /// Debit Accounts Receivable (`total_amount`), Credit Revenue (`line_subtotal`), Credit Output Tax (`tax_total`).
    pub async fn approve_invoice(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        invoice_id: Uuid,
    ) -> Result<InvoiceDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:approve").await?;

        let mut tx = pool.begin().await?;
        let inv =
            Self::fetch_invoice_for_update_tx(&mut tx, ctx.tenant_id, org_id, invoice_id).await?;
        if inv.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft invoices can be approved (status: '{}')",
                inv.status
            )));
        }

        let lines = Self::fetch_invoice_lines_tx(&mut tx, invoice_id).await?;
        if lines.is_empty() || inv.total_amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Invoice must have valid positive lines before approval".to_string(),
            ));
        }

        let ar_account_id = resolve_org_account_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            inv.receivable_account_id,
            "1100",
            "Accounts Receivable",
        )
        .await?;

        let mut journal_lines = vec![JournalLineInput {
            account_id: ar_account_id,
            description: Some(format!(
                "AR Invoice {} — {}",
                inv.invoice_number, inv.customer_name
            )),
            debit_amount: inv.total_amount,
            credit_amount: Decimal::ZERO,
        }];

        for l in &lines {
            journal_lines.push(JournalLineInput {
                account_id: l.revenue_account_id,
                description: Some(l.description.clone()),
                debit_amount: Decimal::ZERO,
                credit_amount: l.line_subtotal,
            });
        }

        if inv.tax_total > Decimal::ZERO {
            let tax_account_id = resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                None,
                "2200",
                "Sales Tax / VAT Payable",
            )
            .await?;
            journal_lines.push(JournalLineInput {
                account_id: tax_account_id,
                description: Some(format!("Output Tax on {}", inv.invoice_number)),
                debit_amount: Decimal::ZERO,
                credit_amount: inv.tax_total,
            });
        }

        let journal_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: inv.issue_date,
                posting_date: inv.issue_date,
                currency_code: inv.currency_code.clone(),
                exchange_rate: inv.exchange_rate,
                exchange_rate_date: Some(inv.issue_date),
                exchange_rate_source: "invoice_approval".to_string(),
                reference_number: Some(inv.invoice_number.clone()),
                description: format!(
                    "Sales Invoice {} ({})",
                    inv.invoice_number, inv.customer_name
                ),
                source_type: "invoice".to_string(),
                source_id: inv.id,
                lines: journal_lines,
            },
        )
        .await?;

        sqlx::query(
            r#"
            UPDATE invoices
            SET status = 'approved', receivable_account_id = $4, journal_entry_id = $5,
                approved_by = $6, approved_at = NOW()
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(inv.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(ar_account_id)
        .bind(journal_id)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        for l in &lines {
            if let Some(item_id) = l.inventory_item_id {
                InventoryService::record_movement_tx(
                    &mut tx,
                    ctx,
                    org_id,
                    item_id,
                    RecordStockMovementRequest {
                        movement_type: "sale_issue".to_string(),
                        movement_date: inv.issue_date,
                        quantity: l.quantity,
                        unit_cost: None,
                        reference: Some(inv.invoice_number.clone()),
                        notes: Some(format!("Sold via Invoice {}", inv.invoice_number)),
                        offset_account_id: None,
                    },
                )
                .await?;
            }
        }

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "invoice.approved",
                resource_type: "invoice",
                resource_id: Some(inv.id),
                previous_values: Some(json!({ "status": inv.status })),
                new_values: Some(json!({ "status": "approved", "journal_entry_id": journal_id })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_invoice_detail(pool, ctx.tenant_id, org_id, inv.id).await
    }

    pub async fn send_invoice(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        invoice_id: Uuid,
    ) -> Result<InvoiceDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:send").await?;

        let mut tx = pool.begin().await?;
        let inv =
            Self::fetch_invoice_for_update_tx(&mut tx, ctx.tenant_id, org_id, invoice_id).await?;
        if inv.status != "approved" {
            return Err(AppError::Conflict(format!(
                "Invoice must be approved before sending (status: '{}')",
                inv.status
            )));
        }

        sqlx::query(
            "UPDATE invoices SET status = 'sent', sent_at = NOW() WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(inv.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "invoice.sent",
                resource_type: "invoice",
                resource_id: Some(inv.id),
                previous_values: Some(json!({ "status": inv.status })),
                new_values: Some(json!({ "status": "sent" })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_invoice_detail(pool, ctx.tenant_id, org_id, inv.id).await
    }

    /// Records a customer payment (partial or full) and posts Cash Debit / AR Credit journal atomically.
    pub async fn record_payment(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        invoice_id: Uuid,
        req: RecordInvoicePaymentRequest,
    ) -> Result<InvoiceDetail, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:pay").await?;

        if req.amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Payment amount must be greater than zero".to_string(),
            ));
        }

        let mut tx = pool.begin().await?;
        let inv =
            Self::fetch_invoice_for_update_tx(&mut tx, ctx.tenant_id, org_id, invoice_id).await?;
        if !matches!(inv.status.as_str(), "approved" | "sent" | "partially_paid") {
            return Err(AppError::Conflict(format!(
                "Cannot record payment for invoice in status '{}'",
                inv.status
            )));
        }

        let remaining = inv.total_amount - inv.amount_paid;
        if req.amount > remaining {
            return Err(AppError::Validation(format!(
                "Payment amount ({}) exceeds remaining invoice balance ({})",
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
        let ar_account_id = resolve_org_account_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            inv.receivable_account_id,
            "1100",
            "Accounts Receivable",
        )
        .await?;

        let (_fn_ccy, _doc_ccy, fx_rate, _tx_dp, fn_dp) = resolve_org_fx(
            pool,
            ctx.tenant_id,
            org_id,
            Some(&inv.currency_code),
            req.payment_date,
            req.exchange_rate.or(Some(inv.exchange_rate)),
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
                currency_code: inv.currency_code.clone(),
                exchange_rate: fx_rate,
                exchange_rate_date: Some(req.payment_date),
                exchange_rate_source: "customer_receipt".to_string(),
                reference_number: Some(payment_number.clone()),
                description: format!(
                    "Customer receipt {} for Invoice {} ({})",
                    payment_number, inv.invoice_number, inv.customer_name
                ),
                source_type: "invoice_payment".to_string(),
                source_id: inv.id,
                lines: vec![
                    JournalLineInput {
                        account_id: cash_account_id,
                        description: Some(format!(
                            "Receipt {} ({})",
                            payment_number, inv.invoice_number
                        )),
                        debit_amount: req.amount,
                        credit_amount: Decimal::ZERO,
                    },
                    JournalLineInput {
                        account_id: ar_account_id,
                        description: Some(format!("Clear AR Invoice {}", inv.invoice_number)),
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
                tenant_id, organization_id, payment_number, payment_type, invoice_id,
                payment_date, currency_code, exchange_rate, amount, functional_amount,
                payment_method, reference, notes, cash_account_id, journal_entry_id, created_by
            )
            VALUES (
                $1, $2, $3, 'customer_receipt', $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15
            )
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&payment_number)
        .bind(inv.id)
        .bind(req.payment_date)
        .bind(&inv.currency_code)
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

        let new_paid = inv.amount_paid + req.amount;
        let new_status = if new_paid >= inv.total_amount {
            "paid"
        } else {
            "partially_paid"
        };

        sqlx::query(
            "UPDATE invoices SET amount_paid = $4, status = $5 WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(inv.id)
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
                action: "invoice.payment_recorded",
                resource_type: "invoice",
                resource_id: Some(inv.id),
                previous_values: Some(json!({
                    "status": inv.status,
                    "amount_paid": inv.amount_paid.to_string()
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
        Self::fetch_invoice_detail(pool, ctx.tenant_id, org_id, inv.id).await
    }

    pub async fn cancel_invoice(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        invoice_id: Uuid,
        req: CancelDocumentRequest,
    ) -> Result<InvoiceDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:cancel").await?;

        let mut tx = pool.begin().await?;
        let inv =
            Self::fetch_invoice_for_update_tx(&mut tx, ctx.tenant_id, org_id, invoice_id).await?;
        if inv.status == "cancelled" {
            return Err(AppError::Conflict(
                "Invoice is already cancelled".to_string(),
            ));
        }
        if inv.amount_paid > Decimal::ZERO {
            return Err(AppError::Conflict(
                "Invoices with recorded payments cannot be cancelled".to_string(),
            ));
        }

        if let Some(je_id) = inv.journal_entry_id {
            JournalService::reverse_tx(
                &mut tx,
                ctx,
                org_id,
                je_id,
                ReverseJournalRequest {
                    reversal_date: Some(inv.issue_date),
                    reason: Some(
                        req.reason
                            .unwrap_or_else(|| format!("Cancelled invoice {}", inv.invoice_number)),
                    ),
                },
            )
            .await?;
        }

        sqlx::query(
            "UPDATE invoices SET status = 'cancelled', cancelled_at = NOW() WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(inv.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "invoice.cancelled",
                resource_type: "invoice",
                resource_id: Some(inv.id),
                previous_values: Some(json!({ "status": inv.status })),
                new_values: Some(json!({ "status": "cancelled" })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_invoice_detail(pool, ctx.tenant_id, org_id, inv.id).await
    }

    async fn fetch_customer(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        customer_id: Uuid,
    ) -> Result<Customer, AppError> {
        sqlx::query_as::<_, Customer>(
            r#"
            SELECT id, tenant_id, organization_id, code, name, legal_name, email, phone, tax_id,
                   billing_address, currency_code, payment_terms_days, receivable_account_id,
                   notes, is_active, created_by, created_at, updated_at
            FROM customers
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(customer_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Customer not found".to_string()))
    }

    async fn fetch_invoice_for_update_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        invoice_id: Uuid,
    ) -> Result<Invoice, AppError> {
        sqlx::query_as::<_, Invoice>(
            r#"
            SELECT i.id, i.tenant_id, i.organization_id, i.customer_id, c.name AS customer_name,
                   i.invoice_number, i.reference_number, i.issue_date, i.due_date,
                   i.currency_code, i.exchange_rate, i.subtotal, i.tax_total, i.total_amount,
                   i.amount_paid, i.functional_total, i.status, i.notes,
                   i.receivable_account_id, i.journal_entry_id, i.created_by, i.approved_by,
                   i.approved_at, i.sent_at, i.cancelled_at, i.created_at, i.updated_at
            FROM invoices i
            JOIN customers c ON c.id = i.customer_id
            WHERE i.id = $1 AND i.tenant_id = $2 AND i.organization_id = $3
            FOR UPDATE OF i
            "#,
        )
        .bind(invoice_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Invoice not found".to_string()))
    }

    async fn fetch_invoice_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        invoice_id: Uuid,
    ) -> Result<InvoiceDetail, AppError> {
        let invoice = sqlx::query_as::<_, Invoice>(
            r#"
            SELECT i.id, i.tenant_id, i.organization_id, i.customer_id, c.name AS customer_name,
                   i.invoice_number, i.reference_number, i.issue_date, i.due_date,
                   i.currency_code, i.exchange_rate, i.subtotal, i.tax_total, i.total_amount,
                   i.amount_paid, i.functional_total, i.status, i.notes,
                   i.receivable_account_id, i.journal_entry_id, i.created_by, i.approved_by,
                   i.approved_at, i.sent_at, i.cancelled_at, i.created_at, i.updated_at
            FROM invoices i
            JOIN customers c ON c.id = i.customer_id
            WHERE i.id = $1 AND i.tenant_id = $2 AND i.organization_id = $3
            "#,
        )
        .bind(invoice_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Invoice not found".to_string()))?;

        let lines = Self::fetch_invoice_lines(pool, invoice_id).await?;
        let payments = sqlx::query_as::<_, PaymentRecord>(
            r#"
            SELECT id, tenant_id, organization_id, payment_number, payment_type, invoice_id, bill_id,
                   payment_date, currency_code, exchange_rate, amount, functional_amount,
                   payment_method, reference, notes, cash_account_id, journal_entry_id, created_by, created_at
            FROM payments
            WHERE invoice_id = $1
            ORDER BY payment_date ASC, created_at ASC
            "#,
        )
        .bind(invoice_id)
        .fetch_all(pool)
        .await?;

        Ok(InvoiceDetail {
            invoice,
            lines,
            payments,
        })
    }

    async fn fetch_invoice_lines(
        pool: &PgPool,
        invoice_id: Uuid,
    ) -> Result<Vec<InvoiceLine>, AppError> {
        let lines = sqlx::query_as::<_, InvoiceLine>(
            r#"
            SELECT il.id, il.tenant_id, il.organization_id, il.invoice_id, il.line_number,
                   il.description, il.quantity, il.unit_price, il.tax_rate, il.tax_amount,
                   il.line_subtotal, il.line_total, il.revenue_account_id, il.tax_code_id,
                   il.inventory_item_id,
                   coa.code AS revenue_account_code, coa.name AS revenue_account_name,
                   il.created_at
            FROM invoice_lines il
            JOIN chart_of_accounts coa ON coa.id = il.revenue_account_id
            WHERE il.invoice_id = $1
            ORDER BY il.line_number ASC
            "#,
        )
        .bind(invoice_id)
        .fetch_all(pool)
        .await?;
        Ok(lines)
    }

    async fn fetch_invoice_lines_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        invoice_id: Uuid,
    ) -> Result<Vec<InvoiceLine>, AppError> {
        let lines = sqlx::query_as::<_, InvoiceLine>(
            r#"
            SELECT il.id, il.tenant_id, il.organization_id, il.invoice_id, il.line_number,
                   il.description, il.quantity, il.unit_price, il.tax_rate, il.tax_amount,
                   il.line_subtotal, il.line_total, il.revenue_account_id, il.tax_code_id,
                   il.inventory_item_id,
                   coa.code AS revenue_account_code, coa.name AS revenue_account_name,
                   il.created_at
            FROM invoice_lines il
            JOIN chart_of_accounts coa ON coa.id = il.revenue_account_id
            WHERE il.invoice_id = $1
            ORDER BY il.line_number ASC
            "#,
        )
        .bind(invoice_id)
        .fetch_all(&mut **tx)
        .await?;
        Ok(lines)
    }

    async fn insert_lines_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        invoice_id: Uuid,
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
                INSERT INTO invoice_lines (
                    tenant_id, organization_id, invoice_id, line_number, description,
                    quantity, unit_price, tax_rate, tax_amount, line_subtotal, line_total,
                    revenue_account_id, tax_code_id, inventory_item_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
                "#,
            )
            .bind(tenant_id)
            .bind(org_id)
            .bind(invoice_id)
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

    /// Exports a branded tax invoice as an itemized PDF file.
    pub async fn export_invoice_pdf(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        invoice_id: Uuid,
    ) -> Result<(String, Vec<u8>), AppError> {
        let detail = Self::get_invoice(pool, ctx, org_id, invoice_id).await?;
        let inv = &detail.invoice;
        let org_info: (String, Option<String>) = sqlx::query_as(
            "SELECT legal_name, tax_id FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(pool)
        .await?;

        let cust = Self::fetch_customer(pool, ctx.tenant_id, org_id, inv.customer_id).await?;

        let mut rows = vec![
            vec![
                format!("BILL TO: {}", cust.name),
                cust.tax_id
                    .as_deref()
                    .map(|t| format!("Tax ID: {}", t))
                    .unwrap_or_default(),
                format!("Issued: {}", inv.issue_date),
                format!("Due: {}", inv.due_date),
                inv.status.to_uppercase(),
            ],
            vec![
                cust.email.unwrap_or_default(),
                cust.billing_address,
                inv.reference_number.clone().unwrap_or_default(),
                "".to_string(),
                "".to_string(),
            ],
        ];
        for l in &detail.lines {
            rows.push(vec![
                format!("{}. {}", l.line_number, l.description),
                l.quantity.round_dp(2).to_string(),
                l.unit_price.round_dp(2).to_string(),
                format!("{}%", l.tax_rate.round_dp(2)),
                l.line_total.round_dp(2).to_string(),
            ]);
        }
        let balance_due = (inv.total_amount - inv.amount_paid).max(Decimal::ZERO);
        rows.push(vec![
            "Subtotal".to_string(),
            "".to_string(),
            "".to_string(),
            "".to_string(),
            inv.subtotal.round_dp(2).to_string(),
        ]);
        rows.push(vec![
            "Tax / GST / VAT Total".to_string(),
            "".to_string(),
            "".to_string(),
            "".to_string(),
            inv.tax_total.round_dp(2).to_string(),
        ]);
        rows.push(vec![
            "INVOICE TOTAL".to_string(),
            "".to_string(),
            "".to_string(),
            inv.currency_code.clone(),
            inv.total_amount.round_dp(2).to_string(),
        ]);
        rows.push(vec![
            "Amount Paid".to_string(),
            "".to_string(),
            "".to_string(),
            "".to_string(),
            inv.amount_paid.round_dp(2).to_string(),
        ]);
        rows.push(vec![
            "BALANCE DUE".to_string(),
            "".to_string(),
            "".to_string(),
            inv.currency_code.clone(),
            balance_due.round_dp(2).to_string(),
        ]);
        if !inv.notes.is_empty() {
            rows.push(vec![
                format!("Notes: {}", inv.notes),
                "".to_string(),
                "".to_string(),
                "".to_string(),
                "".to_string(),
            ]);
        }

        let tax_label = org_info
            .1
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|t| format!("{} (Tax ID: {})", org_info.0, t))
            .unwrap_or(org_info.0);

        let pdf_bytes = render_pdf(&ExportTable {
            title: format!("TAX INVOICE — {}", inv.invoice_number),
            organization_label: tax_label,
            period_label: format!("Issue {} / Due {}", inv.issue_date, inv.due_date),
            currency_code: inv.currency_code.clone(),
            generated_at: Utc::now().format("%Y-%m-%d %H:%M UTC").to_string(),
            headers: vec![
                "Description / Item".to_string(),
                "Qty".to_string(),
                "Unit Price".to_string(),
                "Tax".to_string(),
                "Line Total".to_string(),
            ],
            rows,
        });

        Ok((format!("{}.pdf", inv.invoice_number), pdf_bytes))
    }

    pub async fn get_aging(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        as_of_date: Option<NaiveDate>,
    ) -> Result<AgingReport, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:read").await?;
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
            SELECT i.id AS document_id, i.invoice_number AS document_number,
                   i.customer_id AS party_id, c.code AS party_code, c.name AS party_name,
                   i.issue_date, i.due_date, i.currency_code, i.exchange_rate,
                   i.total_amount, i.amount_paid, i.status
            FROM invoices i
            JOIN customers c ON c.id = i.customer_id
            WHERE i.tenant_id = $1 AND i.organization_id = $2
              AND i.status IN ('approved', 'sent', 'partially_paid')
              AND i.issue_date <= $3
            ORDER BY i.due_date ASC, i.invoice_number ASC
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

    pub async fn get_customer_statement(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        customer_id: Uuid,
        start_date: Option<NaiveDate>,
        end_date: Option<NaiveDate>,
    ) -> Result<PartyStatement, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "customer:read").await?;
        let customer = Self::fetch_customer(pool, ctx.tenant_id, org_id, customer_id).await?;
        let org_ccy: String =
            sqlx::query_scalar("SELECT functional_currency FROM organizations WHERE id = $1")
                .bind(org_id)
                .fetch_one(pool)
                .await?;
        let ccy = customer.currency_code.clone().unwrap_or(org_ccy);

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
            SELECT issue_date AS entry_date, 'invoice' AS entry_type, invoice_number AS reference,
                   COALESCE(NULLIF(notes, ''), COALESCE(reference_number, 'Sales Invoice')) AS description,
                   currency_code, total_amount AS debit_amount, 0::NUMERIC(19, 4) AS credit_amount,
                   status
            FROM invoices
            WHERE tenant_id = $1 AND organization_id = $2 AND customer_id = $3
              AND status NOT IN ('draft', 'cancelled')
              AND ($4::date IS NULL OR issue_date >= $4)
              AND ($5::date IS NULL OR issue_date <= $5)
            UNION ALL
            SELECT p.payment_date AS entry_date, 'payment' AS entry_type, p.payment_number AS reference,
                   COALESCE(NULLIF(p.reference, ''), 'Payment for ' || i.invoice_number) AS description,
                   p.currency_code, 0::NUMERIC(19, 4) AS debit_amount, p.amount AS credit_amount,
                   'posted' AS status
            FROM payments p
            JOIN invoices i ON i.id = p.invoice_id
            WHERE p.tenant_id = $1 AND p.organization_id = $2 AND i.customer_id = $3
              AND ($4::date IS NULL OR p.payment_date >= $4)
              AND ($5::date IS NULL OR p.payment_date <= $5)
            ORDER BY entry_date ASC, entry_type ASC, reference ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(customer_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(pool)
        .await?;

        let mut running = Decimal::ZERO;
        let mut total_invoiced = Decimal::ZERO;
        let mut total_paid = Decimal::ZERO;
        let mut entries = Vec::with_capacity(rows.len());

        for r in rows {
            running += r.debit_amount - r.credit_amount;
            total_invoiced += r.debit_amount;
            total_paid += r.credit_amount;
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
            party_id: customer.id,
            party_code: customer.code,
            party_name: customer.name,
            currency_code: ccy,
            start_date,
            end_date,
            total_invoiced,
            total_paid,
            closing_balance: running,
            entries,
        })
    }
}
