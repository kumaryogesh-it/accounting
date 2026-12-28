use chrono::{Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{
    billing::{
        compute_billing_totals, resolve_org_account_codes_tx, resolve_org_fx, BillingLineInput,
    },
    context::AuthContext,
    error::AppError,
};
use crate::modules::{
    accounts_receivable::{
        model::{CreateInvoiceRequest, InvoiceDetail, InvoiceLineInput},
        service::AccountsReceivableService,
    },
    audit::{model::AuditEvent, service::AuditService},
    inventory::{model::RecordStockMovementRequest, service::InventoryService},
    journal_entries::{
        model::JournalLineInput,
        service::{JournalService, SystemJournalParams},
    },
    rbac::service::RbacService,
};

use super::model::{
    ApplyRetainerRequest, BillTimeEntriesRequest, CollectRetainerRequest,
    CreateDeliveryChallanRequest, CreateProjectRequest, CreateRetainerRequest,
    CreateSalesOrderRequest, DeliveryChallan, DeliveryChallanDetail, DeliveryChallanLine,
    LogTimeEntryRequest, Project, ProjectProfitabilitySummary, RetainerInvoice, SalesOrder,
    SalesOrderDetail, SalesOrderLine, TimeEntry,
};

pub struct ProjectsOrdersService;

impl ProjectsOrdersService {
    // =========================================================================
    // Projects & Time Tracking -> Invoice
    // =========================================================================

    pub async fn list_projects(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<Project>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "project:read").await?;
        let rows = sqlx::query_as::<_, Project>(
            r#"
            SELECT p.id, p.tenant_id, p.organization_id, p.code, p.name, p.customer_id,
                   c.name AS customer_name, p.billing_method, p.hourly_rate, p.budget_hours,
                   p.budget_amount, p.currency_code, p.tag_value_id, p.status,
                   p.created_at, p.updated_at
            FROM projects p
            JOIN customers c ON c.id = p.customer_id
            WHERE p.tenant_id = $1 AND p.organization_id = $2
            ORDER BY p.created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_project(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateProjectRequest,
    ) -> Result<Project, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "project:manage").await?;
        let customer =
            AccountsReceivableService::get_customer(pool, ctx, org_id, req.customer_id).await?;
        let method = req
            .billing_method
            .as_deref()
            .unwrap_or("hourly")
            .trim()
            .to_lowercase();
        if !matches!(method.as_str(), "hourly" | "fixed_fee" | "non_billable") {
            return Err(AppError::Validation(
                "billing_method must be 'hourly', 'fixed_fee', or 'non_billable'".into(),
            ));
        }

        let fn_ccy: String = sqlx::query_scalar(
            "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(pool)
        .await?;
        let ccy = req
            .currency_code
            .or(customer.currency_code)
            .unwrap_or(fn_ccy);

        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO projects (
                tenant_id, organization_id, code, name, customer_id, billing_method,
                hourly_rate, budget_hours, budget_amount, currency_code, tag_value_id, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.code.trim().to_uppercase())
        .bind(req.name.trim())
        .bind(req.customer_id)
        .bind(&method)
        .bind(req.hourly_rate.unwrap_or(Decimal::ZERO))
        .bind(req.budget_hours.unwrap_or(Decimal::ZERO))
        .bind(req.budget_amount.unwrap_or(Decimal::ZERO))
        .bind(ccy)
        .bind(req.tag_value_id)
        .bind(ctx.user_id)
        .fetch_one(pool)
        .await?;

        Self::fetch_project(pool, ctx.tenant_id, org_id, id).await
    }

    pub async fn list_time_entries(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        project_id: Uuid,
    ) -> Result<Vec<TimeEntry>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "project:read").await?;
        let rows = sqlx::query_as::<_, TimeEntry>(
            r#"
            SELECT id, project_id, task_name, staff_name, work_date, hours, hourly_rate,
                   billable, billing_status, billed_invoice_id, notes, created_at
            FROM time_entries
            WHERE project_id = $1 AND tenant_id = $2 AND organization_id = $3
            ORDER BY work_date DESC, created_at DESC
            "#,
        )
        .bind(project_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn log_time_entry(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        project_id: Uuid,
        req: LogTimeEntryRequest,
    ) -> Result<TimeEntry, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "project:manage").await?;
        let project = Self::fetch_project(pool, ctx.tenant_id, org_id, project_id).await?;
        if req.hours <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Logged hours must be greater than zero".into(),
            ));
        }
        let billable = req
            .billable
            .unwrap_or_else(|| project.billing_method != "non_billable");
        let rate = req.hourly_rate.unwrap_or(project.hourly_rate);
        let status = if billable { "unbilled" } else { "non_billable" };

        let row = sqlx::query_as::<_, TimeEntry>(
            r#"
            INSERT INTO time_entries (
                tenant_id, organization_id, project_id, task_name, staff_name, work_date,
                hours, hourly_rate, billable, billing_status, notes, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING id, project_id, task_name, staff_name, work_date, hours, hourly_rate,
                      billable, billing_status, billed_invoice_id, notes, created_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(project_id)
        .bind(req.task_name.trim())
        .bind(req.staff_name.trim())
        .bind(req.work_date)
        .bind(req.hours)
        .bind(rate)
        .bind(billable)
        .bind(status)
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(ctx.user_id)
        .fetch_one(pool)
        .await?;

        Ok(row)
    }

    pub async fn get_project_profitability(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        project_id: Uuid,
    ) -> Result<ProjectProfitabilitySummary, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "project:read").await?;
        let project = Self::fetch_project(pool, ctx.tenant_id, org_id, project_id).await?;
        let entries = Self::list_time_entries(pool, ctx, org_id, project_id).await?;

        let mut total_hours = Decimal::ZERO;
        let mut unbilled_hours = Decimal::ZERO;
        let mut billed_hours = Decimal::ZERO;
        let mut unbilled_amount = Decimal::ZERO;
        let mut billed_amount = Decimal::ZERO;

        for e in &entries {
            total_hours += e.hours;
            let amt = (e.hours * e.hourly_rate).round_dp(2);
            match e.billing_status.as_str() {
                "unbilled" => {
                    unbilled_hours += e.hours;
                    unbilled_amount += amt;
                }
                "billed" => {
                    billed_hours += e.hours;
                    billed_amount += amt;
                }
                _ => {}
            }
        }

        let budget_remaining = (project.budget_hours - total_hours).max(Decimal::ZERO);
        Ok(ProjectProfitabilitySummary {
            project,
            total_hours_logged: total_hours,
            unbilled_hours,
            billed_hours,
            unbilled_amount,
            billed_amount,
            budget_hours_remaining: budget_remaining,
        })
    }

    pub async fn bill_project_time_entries(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        project_id: Uuid,
        req: BillTimeEntriesRequest,
    ) -> Result<InvoiceDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "project:manage").await?;
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:create").await?;

        let project = Self::fetch_project(pool, ctx.tenant_id, org_id, project_id).await?;
        let unbilled = sqlx::query_as::<_, TimeEntry>(
            r#"
            SELECT id, project_id, task_name, staff_name, work_date, hours, hourly_rate,
                   billable, billing_status, billed_invoice_id, notes, created_at
            FROM time_entries
            WHERE project_id = $1 AND tenant_id = $2 AND organization_id = $3
              AND billable = TRUE AND billing_status = 'unbilled'
            ORDER BY work_date ASC
            "#,
        )
        .bind(project_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        if unbilled.is_empty() {
            return Err(AppError::Validation(
                "No unbilled time entries found for this project".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let rev_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.revenue_account_id,
            &["4010", "4000"],
            "Project Revenue Account",
        )
        .await?;
        tx.commit().await?;

        let lines: Vec<InvoiceLineInput> = unbilled
            .iter()
            .map(|e| InvoiceLineInput {
                description: format!("{} ({} - {})", e.task_name, e.staff_name, e.work_date),
                quantity: e.hours,
                unit_price: e.hourly_rate,
                tax_rate: Decimal::ZERO,
                tax_code_id: None,
                inventory_item_id: None,
                revenue_account_id: rev_acct,
            })
            .collect();

        let issue_date = req.issue_date.unwrap_or_else(|| Utc::now().date_naive());
        let inv = AccountsReceivableService::create_invoice(
            pool,
            ctx,
            org_id,
            CreateInvoiceRequest {
                customer_id: project.customer_id,
                issue_date,
                due_date: None,
                currency_code: Some(project.currency_code),
                exchange_rate: None,
                reference_number: Some(project.code.clone()),
                notes: Some(format!(
                    "Timesheet billing for project {} ({})",
                    project.name, project.code
                )),
                receivable_account_id: None,
                lines,
            },
        )
        .await?;

        let entry_ids: Vec<Uuid> = unbilled.iter().map(|e| e.id).collect();
        sqlx::query(
            "UPDATE time_entries SET billing_status = 'billed', billed_invoice_id = $2 WHERE id = ANY($1)",
        )
        .bind(&entry_ids)
        .bind(inv.invoice.id)
        .execute(pool)
        .await?;

        Ok(inv)
    }

    async fn fetch_project(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        project_id: Uuid,
    ) -> Result<Project, AppError> {
        sqlx::query_as::<_, Project>(
            r#"
            SELECT p.id, p.tenant_id, p.organization_id, p.code, p.name, p.customer_id,
                   c.name AS customer_name, p.billing_method, p.hourly_rate, p.budget_hours,
                   p.budget_amount, p.currency_code, p.tag_value_id, p.status,
                   p.created_at, p.updated_at
            FROM projects p
            JOIN customers c ON c.id = p.customer_id
            WHERE p.id = $1 AND p.tenant_id = $2 AND p.organization_id = $3
            "#,
        )
        .bind(project_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Project not found".into()))
    }

    // =========================================================================
    // Sales Orders -> Sales Invoice
    // =========================================================================

    pub async fn list_sales_orders(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<SalesOrder>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "sales_order:read").await?;
        let rows = sqlx::query_as::<_, SalesOrder>(
            r#"
            SELECT so.id, so.tenant_id, so.organization_id, so.so_number, so.customer_id,
                   c.name AS customer_name, so.quote_id, so.reference_number, so.order_date,
                   so.expected_shipment_date, so.currency_code, so.exchange_rate, so.subtotal,
                   so.tax_total, so.total_amount, so.status, so.converted_invoice_id, so.notes,
                   so.created_at, so.updated_at
            FROM sales_orders so
            JOIN customers c ON c.id = so.customer_id
            WHERE so.tenant_id = $1 AND so.organization_id = $2
            ORDER BY so.order_date DESC, so.created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_sales_order(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateSalesOrderRequest,
    ) -> Result<SalesOrderDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "sales_order:manage").await?;
        let customer =
            AccountsReceivableService::get_customer(pool, ctx, org_id, req.customer_id).await?;
        let req_ccy = req.currency_code.or(customer.currency_code);
        let (_fn_ccy, doc_ccy, fx_rate, tx_dp, fn_dp) = resolve_org_fx(
            pool,
            ctx.tenant_id,
            org_id,
            req_ccy.as_deref(),
            req.order_date,
            req.exchange_rate,
        )
        .await?;

        let inputs: Vec<BillingLineInput> = req
            .lines
            .iter()
            .map(|l| BillingLineInput {
                description: l.description.clone(),
                quantity: l.quantity,
                unit_price: l.unit_price,
                tax_rate: l.tax_rate,
                account_id: l.revenue_account_id,
            })
            .collect();
        let totals = compute_billing_totals(&inputs, fx_rate, tx_dp, fn_dp)?;

        let mut tx = pool.begin().await?;
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM sales_orders WHERE organization_id = $1")
                .bind(org_id)
                .fetch_one(&mut *tx)
                .await?;
        let so_number = format!("SO-{}-{:05}", req.order_date.year(), count + 1);

        let so_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO sales_orders (
                tenant_id, organization_id, so_number, customer_id, quote_id, reference_number,
                order_date, expected_shipment_date, currency_code, exchange_rate,
                subtotal, tax_total, total_amount, notes, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&so_number)
        .bind(customer.id)
        .bind(req.quote_id)
        .bind(req.reference_number.as_deref().map(str::trim))
        .bind(req.order_date)
        .bind(req.expected_shipment_date)
        .bind(&doc_ccy)
        .bind(fx_rate)
        .bind(totals.subtotal)
        .bind(totals.tax_total)
        .bind(totals.total_amount)
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        for (line, orig) in totals.lines.iter().zip(req.lines.iter()) {
            sqlx::query(
                r#"
                INSERT INTO sales_order_lines (
                    tenant_id, organization_id, sales_order_id, line_number, description,
                    quantity, unit_price, tax_rate, line_subtotal, tax_amount, line_total,
                    revenue_account_id, inventory_item_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(so_id)
            .bind(line.line_number)
            .bind(&line.description)
            .bind(line.quantity)
            .bind(line.unit_price)
            .bind(line.tax_rate)
            .bind(line.line_subtotal)
            .bind(line.tax_amount)
            .bind(line.line_total)
            .bind(line.account_id)
            .bind(orig.inventory_item_id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Self::fetch_sales_order_detail(pool, ctx.tenant_id, org_id, so_id).await
    }

    pub async fn confirm_sales_order(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        so_id: Uuid,
    ) -> Result<SalesOrderDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "sales_order:manage").await?;
        let res = sqlx::query(
            "UPDATE sales_orders SET status = 'confirmed' WHERE id = $1 AND tenant_id = $2 AND organization_id = $3 AND status = 'draft'",
        )
        .bind(so_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .execute(pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(AppError::Conflict(
                "Only draft sales orders can be confirmed".into(),
            ));
        }
        Self::fetch_sales_order_detail(pool, ctx.tenant_id, org_id, so_id).await
    }

    pub async fn convert_sales_order_to_invoice(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        so_id: Uuid,
        issue_date: Option<NaiveDate>,
    ) -> Result<InvoiceDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "sales_order:manage").await?;
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:create").await?;
        let detail = Self::fetch_sales_order_detail(pool, ctx.tenant_id, org_id, so_id).await?;
        if matches!(detail.sales_order.status.as_str(), "invoiced" | "cancelled") {
            return Err(AppError::Conflict("Sales order cannot be converted".into()));
        }

        let lines: Vec<InvoiceLineInput> = detail
            .lines
            .iter()
            .map(|l| InvoiceLineInput {
                description: l.description.clone(),
                quantity: l.quantity,
                unit_price: l.unit_price,
                tax_rate: l.tax_rate,
                tax_code_id: None,
                inventory_item_id: l.inventory_item_id,
                revenue_account_id: l.revenue_account_id,
            })
            .collect();

        let inv = AccountsReceivableService::create_invoice(
            pool,
            ctx,
            org_id,
            CreateInvoiceRequest {
                customer_id: detail.sales_order.customer_id,
                issue_date: issue_date.unwrap_or(detail.sales_order.order_date),
                due_date: None,
                currency_code: Some(detail.sales_order.currency_code),
                exchange_rate: Some(detail.sales_order.exchange_rate),
                reference_number: Some(detail.sales_order.so_number),
                notes: Some(detail.sales_order.notes),
                receivable_account_id: None,
                lines,
            },
        )
        .await?;

        sqlx::query(
            "UPDATE sales_orders SET status = 'invoiced', converted_invoice_id = $2 WHERE id = $1",
        )
        .bind(so_id)
        .bind(inv.invoice.id)
        .execute(pool)
        .await?;

        Ok(inv)
    }

    async fn fetch_sales_order_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        so_id: Uuid,
    ) -> Result<SalesOrderDetail, AppError> {
        let sales_order = sqlx::query_as::<_, SalesOrder>(
            r#"
            SELECT so.id, so.tenant_id, so.organization_id, so.so_number, so.customer_id,
                   c.name AS customer_name, so.quote_id, so.reference_number, so.order_date,
                   so.expected_shipment_date, so.currency_code, so.exchange_rate, so.subtotal,
                   so.tax_total, so.total_amount, so.status, so.converted_invoice_id, so.notes,
                   so.created_at, so.updated_at
            FROM sales_orders so
            JOIN customers c ON c.id = so.customer_id
            WHERE so.id = $1 AND so.tenant_id = $2 AND so.organization_id = $3
            "#,
        )
        .bind(so_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Sales order not found".into()))?;

        let lines = sqlx::query_as::<_, SalesOrderLine>(
            r#"
            SELECT id, sales_order_id, line_number, description, quantity, unit_price, tax_rate,
                   line_subtotal, tax_amount, line_total, revenue_account_id, inventory_item_id
            FROM sales_order_lines
            WHERE sales_order_id = $1
            ORDER BY line_number ASC
            "#,
        )
        .bind(so_id)
        .fetch_all(pool)
        .await?;

        Ok(SalesOrderDetail { sales_order, lines })
    }

    // =========================================================================
    // Delivery Challans -> Dispatch & Convert to Invoice
    // =========================================================================

    pub async fn list_challans(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<DeliveryChallan>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "sales_order:read").await?;
        let rows = sqlx::query_as::<_, DeliveryChallan>(
            r#"
            SELECT dc.id, dc.tenant_id, dc.organization_id, dc.challan_number, dc.challan_type,
                   dc.customer_id, c.name AS customer_name, dc.sales_order_id, dc.challan_date,
                   dc.transporter_name, dc.vehicle_number, dc.eway_bill_number, dc.status,
                   dc.converted_invoice_id, dc.notes, dc.created_at, dc.updated_at
            FROM delivery_challans dc
            LEFT JOIN customers c ON c.id = dc.customer_id
            WHERE dc.tenant_id = $1 AND dc.organization_id = $2
            ORDER BY dc.challan_date DESC, dc.created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_challan(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateDeliveryChallanRequest,
    ) -> Result<DeliveryChallanDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "sales_order:manage").await?;
        if let Some(cid) = req.customer_id {
            AccountsReceivableService::get_customer(pool, ctx, org_id, cid).await?;
        }
        if req.lines.is_empty() {
            return Err(AppError::Validation(
                "Delivery challan requires at least 1 line".into(),
            ));
        }
        let ctype = req
            .challan_type
            .as_deref()
            .unwrap_or("supply_on_approval")
            .trim()
            .to_lowercase();

        let mut tx = pool.begin().await?;
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM delivery_challans WHERE organization_id = $1")
                .bind(org_id)
                .fetch_one(&mut *tx)
                .await?;
        let challan_number = format!("DC-{}-{:05}", req.challan_date.year(), count + 1);

        let dc_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO delivery_challans (
                tenant_id, organization_id, challan_number, challan_type, customer_id,
                sales_order_id, challan_date, transporter_name, vehicle_number, eway_bill_number,
                notes, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&challan_number)
        .bind(&ctype)
        .bind(req.customer_id)
        .bind(req.sales_order_id)
        .bind(req.challan_date)
        .bind(req.transporter_name.as_deref().unwrap_or("").trim())
        .bind(req.vehicle_number.as_deref().unwrap_or("").trim())
        .bind(req.eway_bill_number.as_deref().map(str::trim))
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        for (i, l) in req.lines.iter().enumerate() {
            sqlx::query(
                r#"
                INSERT INTO delivery_challan_lines (
                    tenant_id, organization_id, challan_id, line_number, description,
                    quantity, unit_rate, inventory_item_id, revenue_account_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(dc_id)
            .bind((i + 1) as i32)
            .bind(l.description.trim())
            .bind(l.quantity)
            .bind(l.unit_rate)
            .bind(l.inventory_item_id)
            .bind(l.revenue_account_id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Self::fetch_challan_detail(pool, ctx.tenant_id, org_id, dc_id).await
    }

    pub async fn dispatch_challan(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        challan_id: Uuid,
    ) -> Result<DeliveryChallanDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "sales_order:manage").await?;
        let mut tx = pool.begin().await?;
        let detail = Self::fetch_challan_detail(pool, ctx.tenant_id, org_id, challan_id).await?;
        if detail.challan.status != "draft" {
            return Err(AppError::Conflict(
                "Only draft challans can be dispatched".into(),
            ));
        }
        for l in &detail.lines {
            if let Some(item_id) = l.inventory_item_id {
                InventoryService::record_movement_internal_tx(
                    &mut tx,
                    ctx,
                    org_id,
                    item_id,
                    RecordStockMovementRequest {
                        movement_type: "sale_issue".into(),
                        movement_date: detail.challan.challan_date,
                        quantity: l.quantity,
                        unit_cost: None,
                        reference: Some(detail.challan.challan_number.clone()),
                        notes: Some("Stock dispatched via Delivery Challan".into()),
                        offset_account_id: None,
                    },
                    false,
                    None,
                )
                .await?;
            }
        }
        sqlx::query("UPDATE delivery_challans SET status = 'dispatched' WHERE id = $1")
            .bind(challan_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Self::fetch_challan_detail(pool, ctx.tenant_id, org_id, challan_id).await
    }

    pub async fn convert_challan_to_invoice(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        challan_id: Uuid,
        issue_date: Option<NaiveDate>,
    ) -> Result<InvoiceDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "sales_order:manage").await?;
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:create").await?;
        let detail = Self::fetch_challan_detail(pool, ctx.tenant_id, org_id, challan_id).await?;
        let cid = detail.challan.customer_id.ok_or_else(|| {
            AppError::Validation(
                "Delivery challan requires a customer_id to convert to invoice".into(),
            )
        })?;
        if detail.challan.status == "invoiced" {
            return Err(AppError::Conflict(
                "Delivery challan already invoiced".into(),
            ));
        }

        let lines: Vec<InvoiceLineInput> = detail
            .lines
            .iter()
            .map(|l| InvoiceLineInput {
                description: l.description.clone(),
                quantity: l.quantity,
                unit_price: l.unit_rate,
                tax_rate: Decimal::ZERO,
                tax_code_id: None,
                inventory_item_id: l.inventory_item_id,
                revenue_account_id: l.revenue_account_id,
            })
            .collect();

        let inv = AccountsReceivableService::create_invoice(
            pool,
            ctx,
            org_id,
            CreateInvoiceRequest {
                customer_id: cid,
                issue_date: issue_date.unwrap_or(detail.challan.challan_date),
                due_date: None,
                currency_code: None,
                exchange_rate: None,
                reference_number: Some(detail.challan.challan_number),
                notes: Some(detail.challan.notes),
                receivable_account_id: None,
                lines,
            },
        )
        .await?;

        sqlx::query(
            "UPDATE delivery_challans SET status = 'invoiced', converted_invoice_id = $2 WHERE id = $1",
        )
        .bind(challan_id)
        .bind(inv.invoice.id)
        .execute(pool)
        .await?;
        Ok(inv)
    }

    pub async fn fetch_challan_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        challan_id: Uuid,
    ) -> Result<DeliveryChallanDetail, AppError> {
        let challan = sqlx::query_as::<_, DeliveryChallan>(
            r#"
            SELECT dc.id, dc.tenant_id, dc.organization_id, dc.challan_number, dc.challan_type,
                   dc.customer_id, c.name AS customer_name, dc.sales_order_id, dc.challan_date,
                   dc.transporter_name, dc.vehicle_number, dc.eway_bill_number, dc.status,
                   dc.converted_invoice_id, dc.notes, dc.created_at, dc.updated_at
            FROM delivery_challans dc
            LEFT JOIN customers c ON c.id = dc.customer_id
            WHERE dc.id = $1 AND dc.tenant_id = $2 AND dc.organization_id = $3
            "#,
        )
        .bind(challan_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Delivery challan not found".into()))?;

        let lines = sqlx::query_as::<_, DeliveryChallanLine>(
            r#"
            SELECT id, challan_id, line_number, description, quantity, unit_rate,
                   inventory_item_id, revenue_account_id
            FROM delivery_challan_lines
            WHERE challan_id = $1
            ORDER BY line_number ASC
            "#,
        )
        .bind(challan_id)
        .fetch_all(pool)
        .await?;

        Ok(DeliveryChallanDetail { challan, lines })
    }

    // =========================================================================
    // Retainer Invoices (Advance Deposits -> Apply to Final Invoice)
    // =========================================================================

    pub async fn list_retainers(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<RetainerInvoice>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "sales_order:read").await?;
        let rows = sqlx::query_as::<_, RetainerInvoice>(
            r#"
            SELECT r.id, r.tenant_id, r.organization_id, r.retainer_number, r.customer_id,
                   c.name AS customer_name, r.project_id, r.issue_date, r.currency_code,
                   r.exchange_rate, r.amount, r.amount_collected, r.amount_applied, r.status,
                   r.deposit_account_id, r.collection_journal_id, r.notes, r.created_at, r.updated_at
            FROM retainer_invoices r
            JOIN customers c ON c.id = r.customer_id
            WHERE r.tenant_id = $1 AND r.organization_id = $2
            ORDER BY r.issue_date DESC, r.created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_retainer(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateRetainerRequest,
    ) -> Result<RetainerInvoice, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "sales_order:manage").await?;
        if req.amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Retainer amount must be positive".into(),
            ));
        }
        let customer =
            AccountsReceivableService::get_customer(pool, ctx, org_id, req.customer_id).await?;
        let req_ccy = req.currency_code.or(customer.currency_code);
        let (_fn_ccy, doc_ccy, fx_rate, tx_dp, _fn_dp) = resolve_org_fx(
            pool,
            ctx.tenant_id,
            org_id,
            req_ccy.as_deref(),
            req.issue_date,
            req.exchange_rate,
        )
        .await?;

        let mut tx = pool.begin().await?;
        let dep_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.deposit_account_id,
            &["2300", "2200", "2010"],
            "Customer Retainer Deposits",
        )
        .await?;
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM retainer_invoices WHERE organization_id = $1")
                .bind(org_id)
                .fetch_one(&mut *tx)
                .await?;
        let ret_number = format!("RET-{}-{:05}", req.issue_date.year(), count + 1);

        let row = sqlx::query_as::<_, RetainerInvoice>(
            r#"
            INSERT INTO retainer_invoices (
                tenant_id, organization_id, retainer_number, customer_id, project_id,
                issue_date, currency_code, exchange_rate, amount, deposit_account_id, notes, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING id, tenant_id, organization_id, retainer_number, customer_id,
                      '' AS customer_name, project_id, issue_date, currency_code, exchange_rate,
                      amount, amount_collected, amount_applied, status, deposit_account_id,
                      collection_journal_id, notes, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&ret_number)
        .bind(customer.id)
        .bind(req.project_id)
        .bind(req.issue_date)
        .bind(&doc_ccy)
        .bind(fx_rate)
        .bind(req.amount.round_dp(tx_dp))
        .bind(Some(dep_acct))
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        Self::fetch_retainer(pool, ctx.tenant_id, org_id, row.id).await
    }

    pub async fn collect_retainer(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        retainer_id: Uuid,
        req: CollectRetainerRequest,
    ) -> Result<RetainerInvoice, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "sales_order:manage").await?;
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:pay").await?;
        if req.amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Collected amount must be positive".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let ret = Self::fetch_retainer(pool, ctx.tenant_id, org_id, retainer_id).await?;
        if ret.amount_collected + req.amount > ret.amount {
            return Err(AppError::Validation(
                "Collection exceeds retainer invoice total".into(),
            ));
        }

        let cash_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.cash_account_id,
            &["1010", "1020"],
            "Cash / Bank",
        )
        .await?;
        let dep_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            ret.deposit_account_id,
            &["2300", "2200", "2010"],
            "Customer Retainer Deposits",
        )
        .await?;

        let je_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: req.payment_date,
                posting_date: req.payment_date,
                currency_code: ret.currency_code.clone(),
                exchange_rate: ret.exchange_rate,
                exchange_rate_date: Some(req.payment_date),
                exchange_rate_source: "retainer_collection".into(),
                reference_number: Some(ret.retainer_number.clone()),
                description: format!(
                    "Retainer deposit {} ({})",
                    ret.retainer_number, ret.customer_name
                ),
                source_type: "retainer_invoice".into(),
                source_id: ret.id,
                lines: vec![
                    JournalLineInput {
                        account_id: cash_acct,
                        description: Some(format!("Retainer received {}", ret.retainer_number)),
                        debit_amount: req.amount,
                        credit_amount: Decimal::ZERO,
                    },
                    JournalLineInput {
                        account_id: dep_acct,
                        description: Some(format!("Unearned deposit {}", ret.retainer_number)),
                        debit_amount: Decimal::ZERO,
                        credit_amount: req.amount,
                    },
                ],
            },
        )
        .await?;

        let new_collected = ret.amount_collected + req.amount;
        sqlx::query(
            "UPDATE retainer_invoices SET amount_collected = $2, status = 'collected', collection_journal_id = COALESCE(collection_journal_id, $3) WHERE id = $1",
        )
        .bind(ret.id)
        .bind(new_collected)
        .bind(je_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Self::fetch_retainer(pool, ctx.tenant_id, org_id, ret.id).await
    }

    pub async fn apply_retainer_to_invoice(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        retainer_id: Uuid,
        req: ApplyRetainerRequest,
    ) -> Result<RetainerInvoice, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "sales_order:manage").await?;
        if req.amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Applied amount must be positive".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let ret = Self::fetch_retainer(pool, ctx.tenant_id, org_id, retainer_id).await?;
        let available = ret.amount_collected - ret.amount_applied;
        if req.amount > available {
            return Err(AppError::Validation(format!(
                "Requested amount ({}) exceeds unapplied retainer deposit ({})",
                req.amount, available
            )));
        }

        let inv_row: Option<(Uuid, String, String, Decimal, Decimal, Option<Uuid>)> = sqlx::query_as(
            r#"
            SELECT customer_id, currency_code, status, total_amount, amount_paid, receivable_account_id
            FROM invoices
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(req.invoice_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?;
        let (cust_id, inv_ccy, inv_status, inv_total, inv_paid, inv_ar) =
            inv_row.ok_or_else(|| AppError::NotFound("Target invoice not found".into()))?;
        if cust_id != ret.customer_id {
            return Err(AppError::Validation(
                "Invoice belongs to a different customer".into(),
            ));
        }
        if inv_ccy != ret.currency_code {
            return Err(AppError::Validation(
                "Currency mismatch between retainer and invoice".into(),
            ));
        }
        if !matches!(inv_status.as_str(), "approved" | "sent" | "partially_paid") {
            return Err(AppError::Conflict(
                "Invoice must be approved to apply retainer".into(),
            ));
        }
        if req.amount > inv_total - inv_paid {
            return Err(AppError::Validation(
                "Applied amount exceeds open invoice balance".into(),
            ));
        }

        let applied_date = req.applied_date.unwrap_or(ret.issue_date);
        let dep_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            ret.deposit_account_id,
            &["2300", "2200", "2010"],
            "Customer Retainer Deposits",
        )
        .await?;
        let ar_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            inv_ar,
            &["1100"],
            "Accounts Receivable",
        )
        .await?;

        let je_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: applied_date,
                posting_date: applied_date,
                currency_code: ret.currency_code.clone(),
                exchange_rate: ret.exchange_rate,
                exchange_rate_date: Some(applied_date),
                exchange_rate_source: "retainer_application".into(),
                reference_number: Some(ret.retainer_number.clone()),
                description: format!("Apply retainer {} to invoice", ret.retainer_number),
                source_type: "retainer_application".into(),
                source_id: ret.id,
                lines: vec![
                    JournalLineInput {
                        account_id: dep_acct,
                        description: Some(format!("Recognize retainer {}", ret.retainer_number)),
                        debit_amount: req.amount,
                        credit_amount: Decimal::ZERO,
                    },
                    JournalLineInput {
                        account_id: ar_acct,
                        description: Some(format!("Offset AR via {}", ret.retainer_number)),
                        debit_amount: Decimal::ZERO,
                        credit_amount: req.amount,
                    },
                ],
            },
        )
        .await?;

        sqlx::query(
            "INSERT INTO retainer_applications (tenant_id, organization_id, retainer_id, invoice_id, applied_amount, applied_date, journal_entry_id, applied_by) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(ret.id)
        .bind(req.invoice_id)
        .bind(req.amount)
        .bind(applied_date)
        .bind(je_id)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        let new_inv_paid = inv_paid + req.amount;
        let new_inv_status = if new_inv_paid >= inv_total {
            "paid"
        } else {
            "partially_paid"
        };
        sqlx::query("UPDATE invoices SET amount_paid = $2, status = $3 WHERE id = $1")
            .bind(req.invoice_id)
            .bind(new_inv_paid)
            .bind(new_inv_status)
            .execute(&mut *tx)
            .await?;

        let new_ret_applied = ret.amount_applied + req.amount;
        let new_ret_status = if new_ret_applied >= ret.amount_collected {
            "applied"
        } else {
            "partially_applied"
        };
        sqlx::query("UPDATE retainer_invoices SET amount_applied = $2, status = $3 WHERE id = $1")
            .bind(ret.id)
            .bind(new_ret_applied)
            .bind(new_ret_status)
            .execute(&mut *tx)
            .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "retainer.applied_to_invoice",
                resource_type: "retainer_invoice",
                resource_id: Some(ret.id),
                previous_values: None,
                new_values: Some(json!({ "invoice_id": req.invoice_id, "amount": req.amount.to_string(), "journal_entry_id": je_id })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_retainer(pool, ctx.tenant_id, org_id, ret.id).await
    }

    async fn fetch_retainer(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        retainer_id: Uuid,
    ) -> Result<RetainerInvoice, AppError> {
        sqlx::query_as::<_, RetainerInvoice>(
            r#"
            SELECT r.id, r.tenant_id, r.organization_id, r.retainer_number, r.customer_id,
                   c.name AS customer_name, r.project_id, r.issue_date, r.currency_code,
                   r.exchange_rate, r.amount, r.amount_collected, r.amount_applied, r.status,
                   r.deposit_account_id, r.collection_journal_id, r.notes, r.created_at, r.updated_at
            FROM retainer_invoices r
            JOIN customers c ON c.id = r.customer_id
            WHERE r.id = $1 AND r.tenant_id = $2 AND r.organization_id = $3
            "#,
        )
        .bind(retainer_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Retainer invoice not found".into()))
    }
}
