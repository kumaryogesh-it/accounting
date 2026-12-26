use std::collections::BTreeMap;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::common::{billing::resolve_org_account_tx, context::AuthContext, error::AppError};
use crate::modules::{
    audit::{model::AuditEvent, service::AuditService},
    rbac::service::RbacService,
};

use super::model::{
    Budget, BudgetDetail, BudgetLine, BudgetVarianceRow, BudgetVsActualReport, CreateBudgetRequest,
};

pub struct BudgetsService;

#[derive(FromRow)]
struct AccountActualAgg {
    account_id: Uuid,
    code: String,
    name: String,
    account_type: String,
    debit_total: Decimal,
    credit_total: Decimal,
}

/// Evaluates variance and favorability between budgeted vs actual amounts for Revenue vs Expense accounts.
pub fn compute_budget_variance(
    account_type: &str,
    budget_amt: Decimal,
    actual_amt: Decimal,
) -> (Decimal, Option<Decimal>, bool) {
    let is_revenue = matches!(account_type, "revenue" | "other_income");
    let variance = if is_revenue {
        actual_amt - budget_amt
    } else {
        budget_amt - actual_amt
    };
    let favorable = variance >= Decimal::ZERO;
    let pct = if budget_amt != Decimal::ZERO {
        Some(((variance / budget_amt.abs()) * Decimal::from(100)).round_dp(2))
    } else {
        None
    };
    (variance, pct, favorable)
}

impl BudgetsService {
    pub async fn list_budgets(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<Budget>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "budget:read").await?;
        let rows = sqlx::query_as::<_, Budget>(
            r#"
            SELECT id, tenant_id, organization_id, name, fiscal_year, currency_code,
                   status, notes, created_at, updated_at
            FROM budgets
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY fiscal_year DESC, created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_budget(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        budget_id: Uuid,
    ) -> Result<BudgetDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "budget:read").await?;
        Self::fetch_budget_detail(pool, ctx.tenant_id, org_id, budget_id).await
    }

    pub async fn create_budget(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateBudgetRequest,
    ) -> Result<BudgetDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "budget:manage").await?;
        let name = req.name.trim();
        if name.len() < 2 {
            return Err(AppError::Validation(
                "Budget name must be at least 2 characters".into(),
            ));
        }
        if req.lines.is_empty() {
            return Err(AppError::Validation(
                "At least one budget line is required".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let ccy: String = sqlx::query_scalar(
            "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;

        for l in &req.lines {
            if !(1..=12).contains(&l.month_index) {
                return Err(AppError::Validation(
                    "month_index must be between 1 and 12".into(),
                ));
            }
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(l.account_id),
                "4010",
                "Budget Account",
            )
            .await?;
        }

        let budget_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO budgets (
                tenant_id, organization_id, name, fiscal_year, currency_code, notes, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(name)
        .bind(req.fiscal_year)
        .bind(&ccy)
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        for l in &req.lines {
            sqlx::query(
                r#"
                INSERT INTO budget_lines (
                    tenant_id, organization_id, budget_id, account_id, month_index, budget_amount
                )
                VALUES ($1, $2, $3, $4, $5, $6)
                ON CONFLICT (budget_id, account_id, month_index)
                DO UPDATE SET budget_amount = EXCLUDED.budget_amount
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(budget_id)
            .bind(l.account_id)
            .bind(l.month_index)
            .bind(l.budget_amount)
            .execute(&mut *tx)
            .await?;
        }

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "budget.created",
                resource_type: "budget",
                resource_id: Some(budget_id),
                previous_values: None,
                new_values: Some(json!({ "name": name, "fiscal_year": req.fiscal_year })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_budget_detail(pool, ctx.tenant_id, org_id, budget_id).await
    }

    pub async fn budget_vs_actual(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        budget_id: Uuid,
        through_month: Option<i32>,
    ) -> Result<BudgetVsActualReport, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "budget:read").await?;
        let detail = Self::fetch_budget_detail(pool, ctx.tenant_id, org_id, budget_id).await?;
        let month_end = through_month.unwrap_or(12).clamp(1, 12);

        let from_date = NaiveDate::from_ymd_opt(detail.budget.fiscal_year, 1, 1)
            .ok_or_else(|| AppError::Validation("Invalid fiscal_year on budget".into()))?;
        let to_date = if month_end == 12 {
            NaiveDate::from_ymd_opt(detail.budget.fiscal_year, 12, 31).unwrap()
        } else {
            NaiveDate::from_ymd_opt(detail.budget.fiscal_year, (month_end + 1) as u32, 1)
                .unwrap()
                .pred_opt()
                .unwrap()
        };

        let mut budgeted_by_acct: BTreeMap<Uuid, (String, String, String, Decimal)> =
            BTreeMap::new();
        for l in &detail.lines {
            if l.month_index <= month_end {
                let entry = budgeted_by_acct.entry(l.account_id).or_insert_with(|| {
                    (
                        l.account_code.clone(),
                        l.account_name.clone(),
                        l.account_type.clone(),
                        Decimal::ZERO,
                    )
                });
                entry.3 += l.budget_amount;
            }
        }

        let actual_rows: Vec<AccountActualAgg> = sqlx::query_as(
            r#"
            SELECT coa.id AS account_id, coa.code, coa.name, coa.account_type,
                   COALESCE(SUM(jl.functional_debit), 0) AS debit_total,
                   COALESCE(SUM(jl.functional_credit), 0) AS credit_total
            FROM chart_of_accounts coa
            JOIN journal_lines jl ON jl.account_id = coa.id
            JOIN journal_entries je ON je.id = jl.journal_entry_id
            WHERE coa.tenant_id = $1 AND coa.organization_id = $2
              AND je.status = 'posted'
              AND je.posting_date BETWEEN $3 AND $4
              AND coa.account_type IN ('revenue', 'other_income', 'cost_of_goods_sold', 'expenses', 'other_expenses')
            GROUP BY coa.id, coa.code, coa.name, coa.account_type
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(from_date)
        .bind(to_date)
        .fetch_all(pool)
        .await?;

        let mut actual_map: BTreeMap<Uuid, AccountActualAgg> = BTreeMap::new();
        for r in actual_rows {
            actual_map.insert(r.account_id, r);
        }

        let mut merged_ids: Vec<Uuid> = budgeted_by_acct.keys().copied().collect();
        for k in actual_map.keys() {
            if !budgeted_by_acct.contains_key(k) {
                merged_ids.push(*k);
            }
        }

        let mut rows = Vec::new();
        let mut total_budget_rev = Decimal::ZERO;
        let mut total_actual_rev = Decimal::ZERO;
        let mut total_budget_exp = Decimal::ZERO;
        let mut total_actual_exp = Decimal::ZERO;

        for acct_id in merged_ids {
            let (code, name, atype, budget_amt) = if let Some(b) = budgeted_by_acct.get(&acct_id) {
                b.clone()
            } else if let Some(a) = actual_map.get(&acct_id) {
                (
                    a.code.clone(),
                    a.name.clone(),
                    a.account_type.clone(),
                    Decimal::ZERO,
                )
            } else {
                continue;
            };

            let actual_amt = if let Some(a) = actual_map.get(&acct_id) {
                if matches!(atype.as_str(), "revenue" | "other_income") {
                    a.credit_total - a.debit_total
                } else {
                    a.debit_total - a.credit_total
                }
            } else {
                Decimal::ZERO
            };

            if matches!(atype.as_str(), "revenue" | "other_income") {
                total_budget_rev += budget_amt;
                total_actual_rev += actual_amt;
            } else {
                total_budget_exp += budget_amt;
                total_actual_exp += actual_amt;
            }

            let (variance_amount, variance_percent, favorable) =
                compute_budget_variance(&atype, budget_amt, actual_amt);
            rows.push(BudgetVarianceRow {
                account_id: acct_id,
                account_code: code,
                account_name: name,
                account_type: atype,
                budget_amount: budget_amt,
                actual_amount: actual_amt,
                variance_amount,
                variance_percent,
                favorable,
            });
        }
        rows.sort_by(|a, b| a.account_code.cmp(&b.account_code));

        Ok(BudgetVsActualReport {
            budget_id: detail.budget.id,
            budget_name: detail.budget.name,
            fiscal_year: detail.budget.fiscal_year,
            through_month: month_end,
            currency_code: detail.budget.currency_code,
            total_budget_revenue: total_budget_rev,
            total_actual_revenue: total_actual_rev,
            total_budget_expense: total_budget_exp,
            total_actual_expense: total_actual_exp,
            rows,
        })
    }

    async fn fetch_budget_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        budget_id: Uuid,
    ) -> Result<BudgetDetail, AppError> {
        let budget: Budget = sqlx::query_as(
            r#"
            SELECT id, tenant_id, organization_id, name, fiscal_year, currency_code,
                   status, notes, created_at, updated_at
            FROM budgets
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(budget_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Budget not found".into()))?;

        let lines: Vec<BudgetLine> = sqlx::query_as(
            r#"
            SELECT bl.id, bl.budget_id, bl.account_id, coa.code AS account_code,
                   coa.name AS account_name, coa.account_type, bl.month_index, bl.budget_amount
            FROM budget_lines bl
            JOIN chart_of_accounts coa ON coa.id = bl.account_id
            WHERE bl.budget_id = $1
            ORDER BY coa.code ASC, bl.month_index ASC
            "#,
        )
        .bind(budget_id)
        .fetch_all(pool)
        .await?;

        Ok(BudgetDetail { budget, lines })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_budget_variance_favorable_for_revenue_and_expense() {
        // Revenue actual $12,000 vs budget $10,000 -> +$2,000 favorable (+20%)
        let (v, pct, fav) = compute_budget_variance(
            "revenue",
            Decimal::new(1000000, 2),
            Decimal::new(1200000, 2),
        );
        assert_eq!(v, Decimal::new(200000, 2));
        assert_eq!(pct, Some(Decimal::new(2000, 2)));
        assert!(fav);

        // Expense actual $4,500 vs budget $4,000 -> -$500 unfavorable
        let (v2, _pct2, fav2) =
            compute_budget_variance("expenses", Decimal::new(400000, 2), Decimal::new(450000, 2));
        assert_eq!(v2, Decimal::new(-50000, 2));
        assert!(!fav2);
    }
}
