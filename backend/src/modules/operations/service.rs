use chrono::{Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{
    billing::{resolve_org_account_codes_tx, resolve_org_fx},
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
    CreateExpenseClaimRequest, CreateInventoryAdjustmentRequest, CreatePriceListRequest,
    ExpenseClaim, ExpenseClaimDetail, ExpenseClaimLine, InventoryAdjustment,
    InventoryAdjustmentDetail, InventoryAdjustmentLine, PriceList, PriceListDetail, PriceListItem,
    PriceListItemInput, ReimburseExpenseRequest, ResolvedItemPrice,
};

pub struct OperationsService;

impl OperationsService {
    // =========================================================================
    // Price Lists
    // =========================================================================

    pub async fn list_price_lists(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<PriceListDetail>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "price_list:read").await?;
        let lists = sqlx::query_as::<_, PriceList>(
            r#"
            SELECT id, tenant_id, organization_id, name, currency_code, pricing_mode,
                   markup_percent, is_active, created_at, updated_at
            FROM price_lists
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY name ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        let mut out = Vec::with_capacity(lists.len());
        for pl in lists {
            let items = sqlx::query_as::<_, PriceListItem>(
                r#"
                SELECT pli.id, pli.price_list_id, pli.inventory_item_id, ii.sku, ii.name AS item_name, pli.custom_rate
                FROM price_list_items pli
                JOIN inventory_items ii ON ii.id = pli.inventory_item_id
                WHERE pli.price_list_id = $1
                ORDER BY ii.sku ASC
                "#,
            )
            .bind(pl.id)
            .fetch_all(pool)
            .await?;
            out.push(PriceListDetail {
                price_list: pl,
                items,
            });
        }
        Ok(out)
    }

    pub async fn create_price_list(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreatePriceListRequest,
    ) -> Result<PriceListDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "price_list:manage").await?;
        let name = req.name.trim();
        if name.is_empty() {
            return Err(AppError::Validation("Price list name is required".into()));
        }
        let mode = req
            .pricing_mode
            .as_deref()
            .unwrap_or("percentage")
            .trim()
            .to_lowercase();
        if !matches!(mode.as_str(), "percentage" | "fixed") {
            return Err(AppError::Validation(
                "pricing_mode must be 'percentage' or 'fixed'".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let pl = sqlx::query_as::<_, PriceList>(
            r#"
            INSERT INTO price_lists (
                tenant_id, organization_id, name, currency_code, pricing_mode, markup_percent, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id, tenant_id, organization_id, name, currency_code, pricing_mode,
                      markup_percent, is_active, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(name)
        .bind(req.currency_code.as_deref().map(|s| s.trim().to_uppercase()))
        .bind(&mode)
        .bind(req.markup_percent.unwrap_or(Decimal::ZERO))
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        for item in &req.items {
            Self::upsert_price_list_item_tx(&mut tx, ctx.tenant_id, org_id, pl.id, item).await?;
        }

        tx.commit().await?;
        let items = sqlx::query_as::<_, PriceListItem>(
            r#"
            SELECT pli.id, pli.price_list_id, pli.inventory_item_id, ii.sku, ii.name AS item_name, pli.custom_rate
            FROM price_list_items pli
            JOIN inventory_items ii ON ii.id = pli.inventory_item_id
            WHERE pli.price_list_id = $1
            ORDER BY ii.sku ASC
            "#,
        )
        .bind(pl.id)
        .fetch_all(pool)
        .await?;
        Ok(PriceListDetail {
            price_list: pl,
            items,
        })
    }

    pub async fn resolve_item_price(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        price_list_id: Uuid,
        inventory_item_id: Uuid,
    ) -> Result<ResolvedItemPrice, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "price_list:read").await?;
        let pl: PriceList = sqlx::query_as(
            "SELECT id, tenant_id, organization_id, name, currency_code, pricing_mode, markup_percent, is_active, created_at, updated_at FROM price_lists WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(price_list_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Price list not found".into()))?;

        let base_price: Decimal = sqlx::query_scalar(
            "SELECT sale_price FROM inventory_items WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(inventory_item_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Inventory item not found".into()))?;

        let custom: Option<Decimal> = sqlx::query_scalar(
            "SELECT custom_rate FROM price_list_items WHERE price_list_id = $1 AND inventory_item_id = $2",
        )
        .bind(price_list_id)
        .bind(inventory_item_id)
        .fetch_optional(pool)
        .await?;

        let effective_rate = if let Some(rate) = custom {
            rate
        } else {
            let factor = Decimal::ONE + (pl.markup_percent / Decimal::from(100));
            (base_price * factor).round_dp(4)
        };

        Ok(ResolvedItemPrice {
            price_list_id,
            inventory_item_id,
            base_sale_price: base_price,
            effective_rate,
        })
    }

    async fn upsert_price_list_item_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        price_list_id: Uuid,
        item: &PriceListItemInput,
    ) -> Result<(), AppError> {
        let ok: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM inventory_items WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(item.inventory_item_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?;
        if ok.is_none() {
            return Err(AppError::Validation("Inventory item not found".into()));
        }
        sqlx::query(
            r#"
            INSERT INTO price_list_items (tenant_id, organization_id, price_list_id, inventory_item_id, custom_rate)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (price_list_id, inventory_item_id)
            DO UPDATE SET custom_rate = EXCLUDED.custom_rate
            "#,
        )
        .bind(tenant_id)
        .bind(org_id)
        .bind(price_list_id)
        .bind(item.inventory_item_id)
        .bind(item.custom_rate)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    // =========================================================================
    // Inventory Adjustments (Stock Count / Shrinkage / Gain with GL posting)
    // =========================================================================

    pub async fn list_adjustments(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<InventoryAdjustment>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "inventory:read").await?;
        let rows = sqlx::query_as::<_, InventoryAdjustment>(
            r#"
            SELECT id, tenant_id, organization_id, adjustment_number, adjustment_date,
                   reason, notes, adjustment_account_id, total_value_impact, status,
                   journal_entry_id, created_at
            FROM inventory_adjustments
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY adjustment_date DESC, created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_adjustment(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateInventoryAdjustmentRequest,
    ) -> Result<InventoryAdjustmentDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "inventory:adjust").await?;
        if req.reason.trim().is_empty() || req.lines.is_empty() {
            return Err(AppError::Validation(
                "Reason and at least one adjustment line are required".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let adj_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.adjustment_account_id,
            &["5010", "6030", "6010"],
            "Inventory Adjustment Expense/Offset",
        )
        .await?;

        let fn_ccy: String = sqlx::query_scalar(
            "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;

        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM inventory_adjustments WHERE organization_id = $1",
        )
        .bind(org_id)
        .fetch_one(&mut *tx)
        .await?;
        let adj_number = format!("ADJ-{}-{:05}", req.adjustment_date.year(), count + 1);

        let adj_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO inventory_adjustments (
                tenant_id, organization_id, adjustment_number, adjustment_date,
                reason, notes, adjustment_account_id, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&adj_number)
        .bind(req.adjustment_date)
        .bind(req.reason.trim())
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(adj_acct)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        let mut total_impact = Decimal::ZERO;
        let mut je_lines: Vec<JournalLineInput> = Vec::new();
        for l in &req.lines {
            if l.quantity_delta == Decimal::ZERO {
                return Err(AppError::Validation("quantity_delta cannot be zero".into()));
            }
            let is_in = l.quantity_delta > Decimal::ZERO;
            let abs_qty = l.quantity_delta.abs();
            let mv = InventoryService::record_movement_internal_tx(
                &mut tx,
                ctx,
                org_id,
                l.inventory_item_id,
                RecordStockMovementRequest {
                    movement_type: if is_in {
                        "adjustment_in".into()
                    } else {
                        "adjustment_out".into()
                    },
                    movement_date: req.adjustment_date,
                    quantity: abs_qty,
                    unit_cost: l.unit_cost,
                    reference: Some(adj_number.clone()),
                    notes: Some(req.reason.trim().to_string()),
                    offset_account_id: Some(adj_acct),
                },
                false,
                None,
            )
            .await?;

            let inv_acct = resolve_org_account_codes_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                None,
                &["1200", "1210"],
                "Inventory Asset",
            )
            .await?;
            let line_val = mv.total_cost;
            if is_in {
                total_impact += line_val;
                je_lines.push(JournalLineInput {
                    account_id: inv_acct,
                    description: Some(format!(
                        "Stock gain {} ({})",
                        adj_number, mv.movement_number
                    )),
                    debit_amount: line_val,
                    credit_amount: Decimal::ZERO,
                });
                je_lines.push(JournalLineInput {
                    account_id: adj_acct,
                    description: Some(format!("Stock adjustment gain {}", adj_number)),
                    debit_amount: Decimal::ZERO,
                    credit_amount: line_val,
                });
            } else {
                total_impact -= line_val;
                je_lines.push(JournalLineInput {
                    account_id: adj_acct,
                    description: Some(format!(
                        "Stock write-off {} ({})",
                        adj_number, mv.movement_number
                    )),
                    debit_amount: line_val,
                    credit_amount: Decimal::ZERO,
                });
                je_lines.push(JournalLineInput {
                    account_id: inv_acct,
                    description: Some(format!("Inventory reduction {}", adj_number)),
                    debit_amount: Decimal::ZERO,
                    credit_amount: line_val,
                });
            }

            sqlx::query(
                r#"
                INSERT INTO inventory_adjustment_lines (
                    tenant_id, organization_id, adjustment_id, inventory_item_id,
                    quantity_delta, unit_cost, value_impact, movement_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(adj_id)
            .bind(l.inventory_item_id)
            .bind(l.quantity_delta)
            .bind(mv.unit_cost)
            .bind(if is_in { line_val } else { -line_val })
            .bind(mv.id)
            .execute(&mut *tx)
            .await?;
        }

        let je_id = if !je_lines.is_empty() && total_impact != Decimal::ZERO
            || je_lines.iter().any(|l| l.debit_amount > Decimal::ZERO)
        {
            Some(
                JournalService::post_system_journal_tx(
                    &mut tx,
                    ctx,
                    org_id,
                    SystemJournalParams {
                        transaction_date: req.adjustment_date,
                        posting_date: req.adjustment_date,
                        currency_code: fn_ccy,
                        exchange_rate: Decimal::ONE,
                        exchange_rate_date: Some(req.adjustment_date),
                        exchange_rate_source: "inventory_adjustment".into(),
                        reference_number: Some(adj_number.clone()),
                        description: format!(
                            "Inventory Adjustment {} — {}",
                            adj_number,
                            req.reason.trim()
                        ),
                        source_type: "inventory_adjustment".into(),
                        source_id: adj_id,
                        lines: je_lines,
                    },
                )
                .await?,
            )
        } else {
            None
        };

        sqlx::query(
            "UPDATE inventory_adjustments SET total_value_impact = $2, journal_entry_id = $3 WHERE id = $1",
        )
        .bind(adj_id)
        .bind(total_impact)
        .bind(je_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        let adjustment = sqlx::query_as::<_, InventoryAdjustment>(
            "SELECT id, tenant_id, organization_id, adjustment_number, adjustment_date, reason, notes, adjustment_account_id, total_value_impact, status, journal_entry_id, created_at FROM inventory_adjustments WHERE id = $1",
        )
        .bind(adj_id)
        .fetch_one(pool)
        .await?;
        let lines = sqlx::query_as::<_, InventoryAdjustmentLine>(
            r#"
            SELECT al.id, al.adjustment_id, al.inventory_item_id, ii.sku, ii.name AS item_name,
                   al.quantity_delta, al.unit_cost, al.value_impact, al.movement_id
            FROM inventory_adjustment_lines al
            JOIN inventory_items ii ON ii.id = al.inventory_item_id
            WHERE al.adjustment_id = $1
            "#,
        )
        .bind(adj_id)
        .fetch_all(pool)
        .await?;
        Ok(InventoryAdjustmentDetail { adjustment, lines })
    }

    // =========================================================================
    // Expense Claims & Billable Expenses
    // =========================================================================

    pub async fn list_expense_claims(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<ExpenseClaim>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "expense:read").await?;
        let rows = sqlx::query_as::<_, ExpenseClaim>(
            r#"
            SELECT ec.id, ec.tenant_id, ec.organization_id, ec.claim_number, ec.employee_name,
                   ec.expense_date, ec.currency_code, ec.exchange_rate, ec.subtotal, ec.tax_total,
                   ec.total_amount, ec.functional_total, ec.is_billable, ec.customer_id,
                   c.name AS customer_name, ec.markup_percent, ec.billed_invoice_id,
                   ec.paid_through_account_id, ec.status, ec.notes, ec.journal_entry_id,
                   ec.reimbursement_journal_id, ec.created_at, ec.updated_at
            FROM expense_claims ec
            LEFT JOIN customers c ON c.id = ec.customer_id
            WHERE ec.tenant_id = $1 AND ec.organization_id = $2
            ORDER BY ec.expense_date DESC, ec.created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_expense_claim(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateExpenseClaimRequest,
    ) -> Result<ExpenseClaimDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "expense:manage").await?;
        if req.employee_name.trim().is_empty() || req.lines.is_empty() {
            return Err(AppError::Validation(
                "employee_name and at least one expense line are required".into(),
            ));
        }
        if req.is_billable && req.customer_id.is_none() {
            return Err(AppError::Validation(
                "customer_id is required when marking expense claim as billable".into(),
            ));
        }
        if let Some(cid) = req.customer_id {
            AccountsReceivableService::get_customer(pool, ctx, org_id, cid).await?;
        }

        let (_fn_ccy, doc_ccy, fx_rate, tx_dp, fn_dp) = resolve_org_fx(
            pool,
            ctx.tenant_id,
            org_id,
            req.currency_code.as_deref(),
            req.expense_date,
            req.exchange_rate,
        )
        .await?;

        let mut subtotal = Decimal::ZERO;
        let mut tax_total = Decimal::ZERO;
        for l in &req.lines {
            if l.amount <= Decimal::ZERO || l.tax_amount < Decimal::ZERO {
                return Err(AppError::Validation(
                    "Expense line amount must be positive and tax non-negative".into(),
                ));
            }
            subtotal += l.amount.round_dp(tx_dp);
            tax_total += l.tax_amount.round_dp(tx_dp);
        }
        let total = subtotal + tax_total;
        let functional_total = (total * fx_rate).round_dp(fn_dp);

        let mut tx = pool.begin().await?;
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM expense_claims WHERE organization_id = $1")
                .bind(org_id)
                .fetch_one(&mut *tx)
                .await?;
        let claim_number = format!("EXP-{}-{:05}", req.expense_date.year(), count + 1);

        let claim_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO expense_claims (
                tenant_id, organization_id, claim_number, employee_name, expense_date,
                currency_code, exchange_rate, subtotal, tax_total, total_amount,
                functional_total, is_billable, customer_id, markup_percent,
                paid_through_account_id, notes, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&claim_number)
        .bind(req.employee_name.trim())
        .bind(req.expense_date)
        .bind(&doc_ccy)
        .bind(fx_rate)
        .bind(subtotal)
        .bind(tax_total)
        .bind(total)
        .bind(functional_total)
        .bind(req.is_billable)
        .bind(req.customer_id)
        .bind(req.markup_percent.unwrap_or(Decimal::ZERO))
        .bind(req.paid_through_account_id)
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        for (i, l) in req.lines.iter().enumerate() {
            resolve_org_account_codes_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(l.expense_account_id),
                &[],
                "Expense Account",
            )
            .await?;
            sqlx::query(
                r#"
                INSERT INTO expense_claim_lines (
                    tenant_id, organization_id, claim_id, line_number, description,
                    category, amount, tax_amount, expense_account_id, tag_value_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(claim_id)
            .bind((i + 1) as i32)
            .bind(l.description.trim())
            .bind(l.category.as_deref().unwrap_or("general").trim())
            .bind(l.amount.round_dp(tx_dp))
            .bind(l.tax_amount.round_dp(tx_dp))
            .bind(l.expense_account_id)
            .bind(l.tag_value_id)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Self::fetch_expense_claim_detail(pool, ctx.tenant_id, org_id, claim_id).await
    }

    pub async fn approve_expense_claim(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        claim_id: Uuid,
    ) -> Result<ExpenseClaimDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "expense:approve").await?;
        let mut tx = pool.begin().await?;
        let detail =
            Self::fetch_expense_claim_detail_tx(&mut tx, ctx.tenant_id, org_id, claim_id).await?;
        if detail.claim.status != "draft" {
            return Err(AppError::Conflict(
                "Only draft expense claims can be approved".into(),
            ));
        }

        let liability_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            detail.claim.paid_through_account_id,
            &["2010", "2100", "2050"],
            "Expense Payable / Credit Card",
        )
        .await?;

        let mut jlines = Vec::new();
        for l in &detail.lines {
            jlines.push(JournalLineInput {
                account_id: l.expense_account_id,
                description: Some(format!("{} — {}", detail.claim.claim_number, l.description)),
                debit_amount: l.amount,
                credit_amount: Decimal::ZERO,
            });
        }
        if detail.claim.tax_total > Decimal::ZERO {
            let tax_acct = resolve_org_account_codes_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                None,
                &["2200", "1300"],
                "Input Tax Account",
            )
            .await?;
            jlines.push(JournalLineInput {
                account_id: tax_acct,
                description: Some(format!("Input Tax on {}", detail.claim.claim_number)),
                debit_amount: detail.claim.tax_total,
                credit_amount: Decimal::ZERO,
            });
        }
        jlines.push(JournalLineInput {
            account_id: liability_acct,
            description: Some(format!(
                "Payable to {} ({})",
                detail.claim.employee_name, detail.claim.claim_number
            )),
            debit_amount: Decimal::ZERO,
            credit_amount: detail.claim.total_amount,
        });

        let je_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: detail.claim.expense_date,
                posting_date: detail.claim.expense_date,
                currency_code: detail.claim.currency_code.clone(),
                exchange_rate: detail.claim.exchange_rate,
                exchange_rate_date: Some(detail.claim.expense_date),
                exchange_rate_source: "expense_claim".into(),
                reference_number: Some(detail.claim.claim_number.clone()),
                description: format!(
                    "Expense Claim {} ({})",
                    detail.claim.claim_number, detail.claim.employee_name
                ),
                source_type: "expense_claim".into(),
                source_id: detail.claim.id,
                lines: jlines,
            },
        )
        .await?;

        // Propagate any reporting tag_value_id onto the posted expense journal lines
        let posted_lines: Vec<(Uuid, i32)> = sqlx::query_as(
            "SELECT id, line_number FROM journal_lines WHERE journal_entry_id = $1 ORDER BY line_number ASC",
        )
        .bind(je_id)
        .fetch_all(&mut *tx)
        .await?;

        for (idx, exp_line) in detail.lines.iter().enumerate() {
            if let (Some(tv_id), Some((jl_id, _))) = (exp_line.tag_value_id, posted_lines.get(idx))
            {
                sqlx::query(
                    "INSERT INTO journal_line_tags (tenant_id, organization_id, journal_line_id, tag_value_id) VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
                )
                .bind(ctx.tenant_id)
                .bind(org_id)
                .bind(*jl_id)
                .bind(tv_id)
                .execute(&mut *tx)
                .await?;
            }
        }

        sqlx::query(
            "UPDATE expense_claims SET status = 'approved', journal_entry_id = $2, approved_by = $3, approved_at = NOW() WHERE id = $1",
        )
        .bind(claim_id)
        .bind(je_id)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Self::fetch_expense_claim_detail(pool, ctx.tenant_id, org_id, claim_id).await
    }

    pub async fn reimburse_expense_claim(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        claim_id: Uuid,
        req: ReimburseExpenseRequest,
    ) -> Result<ExpenseClaimDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "expense:approve").await?;
        let mut tx = pool.begin().await?;
        let detail =
            Self::fetch_expense_claim_detail_tx(&mut tx, ctx.tenant_id, org_id, claim_id).await?;
        if detail.claim.status != "approved" {
            return Err(AppError::Conflict(
                "Expense claim must be approved before reimbursement".into(),
            ));
        }

        let cash_id = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.cash_account_id,
            &["1010", "1020"],
            "Cash / Bank",
        )
        .await?;
        let liab_id = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            detail.claim.paid_through_account_id,
            &["2010", "2100", "2050"],
            "Expense Payable",
        )
        .await?;

        let je_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: req.payment_date,
                posting_date: req.payment_date,
                currency_code: detail.claim.currency_code.clone(),
                exchange_rate: detail.claim.exchange_rate,
                exchange_rate_date: Some(req.payment_date),
                exchange_rate_source: "expense_reimbursement".into(),
                reference_number: Some(detail.claim.claim_number.clone()),
                description: format!(
                    "Reimburse {} ({})",
                    detail.claim.claim_number, detail.claim.employee_name
                ),
                source_type: "expense_claim".into(),
                source_id: detail.claim.id,
                lines: vec![
                    JournalLineInput {
                        account_id: liab_id,
                        description: Some(format!(
                            "Clear reimbursement payable {}",
                            detail.claim.claim_number
                        )),
                        debit_amount: detail.claim.total_amount,
                        credit_amount: Decimal::ZERO,
                    },
                    JournalLineInput {
                        account_id: cash_id,
                        description: Some(format!("Pay employee {}", detail.claim.employee_name)),
                        debit_amount: Decimal::ZERO,
                        credit_amount: detail.claim.total_amount,
                    },
                ],
            },
        )
        .await?;

        sqlx::query(
            "UPDATE expense_claims SET status = 'reimbursed', reimbursement_journal_id = $2 WHERE id = $1",
        )
        .bind(claim_id)
        .bind(je_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Self::fetch_expense_claim_detail(pool, ctx.tenant_id, org_id, claim_id).await
    }

    pub async fn convert_billable_expense_to_invoice(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        claim_id: Uuid,
        issue_date: Option<NaiveDate>,
    ) -> Result<InvoiceDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "expense:manage").await?;
        RbacService::require_permission(pool, ctx, Some(org_id), "invoice:create").await?;

        let detail =
            Self::fetch_expense_claim_detail(pool, ctx.tenant_id, org_id, claim_id).await?;
        if !detail.claim.is_billable {
            return Err(AppError::Validation(
                "Expense claim is not marked billable".into(),
            ));
        }
        if detail.claim.billed_invoice_id.is_some() {
            return Err(AppError::Conflict(
                "Expense claim has already been billed to an invoice".into(),
            ));
        }
        let cid = detail
            .claim
            .customer_id
            .ok_or_else(|| AppError::Validation("Billable expense requires customer_id".into()))?;

        let mut tx = pool.begin().await?;
        let rev_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            None,
            &["4010", "4000", "4100"],
            "Reimbursed Expense Revenue",
        )
        .await?;
        tx.commit().await?;

        let factor = Decimal::ONE + (detail.claim.markup_percent / Decimal::from(100));
        let inv_lines: Vec<InvoiceLineInput> = detail
            .lines
            .iter()
            .map(|l| InvoiceLineInput {
                description: format!(
                    "Billable Expense ({}): {}",
                    detail.claim.claim_number, l.description
                ),
                quantity: Decimal::ONE,
                unit_price: (l.amount * factor).round_dp(2),
                tax_rate: Decimal::ZERO,
                tax_code_id: None,
                inventory_item_id: None,
                revenue_account_id: rev_acct,
            })
            .collect();

        let inv_date = issue_date.unwrap_or(Utc::now().date_naive());
        let inv = AccountsReceivableService::create_invoice(
            pool,
            ctx,
            org_id,
            CreateInvoiceRequest {
                customer_id: cid,
                issue_date: inv_date,
                due_date: None,
                currency_code: Some(detail.claim.currency_code),
                exchange_rate: Some(detail.claim.exchange_rate),
                reference_number: Some(detail.claim.claim_number.clone()),
                notes: Some(format!(
                    "Rebillable expense claim {}",
                    detail.claim.claim_number
                )),
                receivable_account_id: None,
                lines: inv_lines,
            },
        )
        .await?;

        sqlx::query(
            "UPDATE expense_claims SET billed_invoice_id = $2, status = CASE WHEN status IN ('approved','reimbursed') THEN 'billed' ELSE status END WHERE id = $1",
        )
        .bind(claim_id)
        .bind(inv.invoice.id)
        .execute(pool)
        .await?;

        AuditService::record(
            pool,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "expense_claim.billed_to_invoice",
                resource_type: "expense_claim",
                resource_id: Some(claim_id),
                previous_values: None,
                new_values: Some(json!({ "invoice_id": inv.invoice.id, "invoice_number": inv.invoice.invoice_number })),
            },
        )
        .await?;

        Ok(inv)
    }

    async fn fetch_expense_claim_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        claim_id: Uuid,
    ) -> Result<ExpenseClaimDetail, AppError> {
        let mut tx = pool.begin().await?;
        let res = Self::fetch_expense_claim_detail_tx(&mut tx, tenant_id, org_id, claim_id).await?;
        tx.commit().await?;
        Ok(res)
    }

    async fn fetch_expense_claim_detail_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        claim_id: Uuid,
    ) -> Result<ExpenseClaimDetail, AppError> {
        let claim = sqlx::query_as::<_, ExpenseClaim>(
            r#"
            SELECT ec.id, ec.tenant_id, ec.organization_id, ec.claim_number, ec.employee_name,
                   ec.expense_date, ec.currency_code, ec.exchange_rate, ec.subtotal, ec.tax_total,
                   ec.total_amount, ec.functional_total, ec.is_billable, ec.customer_id,
                   c.name AS customer_name, ec.markup_percent, ec.billed_invoice_id,
                   ec.paid_through_account_id, ec.status, ec.notes, ec.journal_entry_id,
                   ec.reimbursement_journal_id, ec.created_at, ec.updated_at
            FROM expense_claims ec
            LEFT JOIN customers c ON c.id = ec.customer_id
            WHERE ec.id = $1 AND ec.tenant_id = $2 AND ec.organization_id = $3
            "#,
        )
        .bind(claim_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Expense claim not found".into()))?;

        let lines = sqlx::query_as::<_, ExpenseClaimLine>(
            r#"
            SELECT id, claim_id, line_number, description, category, amount, tax_amount,
                   expense_account_id, tag_value_id
            FROM expense_claim_lines
            WHERE claim_id = $1
            ORDER BY line_number ASC
            "#,
        )
        .bind(claim_id)
        .fetch_all(&mut **tx)
        .await?;

        Ok(ExpenseClaimDetail { claim, lines })
    }
}
