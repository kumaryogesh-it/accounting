use chrono::NaiveDate;
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{
    context::AuthContext,
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::modules::{
    chart_of_accounts::service::compute_net_balance,
    general_ledger::model::{
        AccountingSummary, GeneralLedgerEntry, LedgerFilter, TrialBalanceLine, TrialBalanceReport,
    },
    rbac::service::RbacService,
};

pub struct GeneralLedgerService;

#[derive(sqlx::FromRow)]
struct TrialBalanceAggRow {
    account_id: Uuid,
    code: String,
    name: String,
    account_type: String,
    normal_balance: String,
    opening_balance: Decimal,
    debit_total: Decimal,
    credit_total: Decimal,
}

impl GeneralLedgerService {
    pub async fn list_entries(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: LedgerFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<GeneralLedgerEntry>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "ledger:read").await?;
        let (page, per_page, offset) = pagination.normalized();
        let search_pattern = filter.search.as_ref().map(|s| format!("%{}%", s.trim()));

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM journal_lines jl
            JOIN journal_entries je ON je.id = jl.journal_entry_id
            JOIN chart_of_accounts coa ON coa.id = jl.account_id
            WHERE jl.tenant_id = $1 AND jl.organization_id = $2
              AND je.status IN ('posted', 'reversed')
              AND ($3::uuid IS NULL OR jl.account_id = $3)
              AND ($4::date IS NULL OR je.posting_date >= $4)
              AND ($5::date IS NULL OR je.posting_date <= $5)
              AND ($6::text IS NULL OR je.journal_number ILIKE $6 OR je.description ILIKE $6 OR jl.description ILIKE $6 OR coa.code ILIKE $6 OR coa.name ILIKE $6)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(filter.account_id)
        .bind(filter.from_date)
        .bind(filter.to_date)
        .bind(&search_pattern)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, GeneralLedgerEntry>(
            r#"
            SELECT jl.id AS line_id,
                   je.id AS journal_entry_id,
                   je.journal_number,
                   je.posting_date,
                   je.transaction_date,
                   jl.account_id,
                   coa.code AS account_code,
                   coa.name AS account_name,
                   coa.account_type,
                   je.description AS journal_description,
                   jl.description AS line_description,
                   jl.currency_code,
                   jl.functional_debit,
                   jl.functional_credit,
                   je.status AS journal_status,
                   je.posted_at
            FROM journal_lines jl
            JOIN journal_entries je ON je.id = jl.journal_entry_id
            JOIN chart_of_accounts coa ON coa.id = jl.account_id
            WHERE jl.tenant_id = $1 AND jl.organization_id = $2
              AND je.status IN ('posted', 'reversed')
              AND ($3::uuid IS NULL OR jl.account_id = $3)
              AND ($4::date IS NULL OR je.posting_date >= $4)
              AND ($5::date IS NULL OR je.posting_date <= $5)
              AND ($6::text IS NULL OR je.journal_number ILIKE $6 OR je.description ILIKE $6 OR jl.description ILIKE $6 OR coa.code ILIKE $6 OR coa.name ILIKE $6)
            ORDER BY je.posting_date DESC, je.created_at DESC, jl.line_number ASC
            LIMIT $7 OFFSET $8
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(filter.account_id)
        .bind(filter.from_date)
        .bind(filter.to_date)
        .bind(&search_pattern)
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

    pub async fn trial_balance(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        as_of_date: Option<NaiveDate>,
    ) -> Result<TrialBalanceReport, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "ledger:read").await?;

        let rows = sqlx::query_as::<_, TrialBalanceAggRow>(
            r#"
            SELECT coa.id AS account_id,
                   coa.code,
                   coa.name,
                   coa.account_type,
                   coa.normal_balance,
                   coa.opening_balance,
                   COALESCE(SUM(CASE WHEN je.id IS NOT NULL THEN jl.functional_debit ELSE 0 END), 0) AS debit_total,
                   COALESCE(SUM(CASE WHEN je.id IS NOT NULL THEN jl.functional_credit ELSE 0 END), 0) AS credit_total
            FROM chart_of_accounts coa
            LEFT JOIN journal_lines jl ON jl.account_id = coa.id
            LEFT JOIN journal_entries je
                   ON je.id = jl.journal_entry_id
                  AND je.status IN ('posted', 'reversed')
                  AND ($3::date IS NULL OR je.posting_date <= $3)
            WHERE coa.tenant_id = $1 AND coa.organization_id = $2 AND coa.is_active = TRUE
            GROUP BY coa.id, coa.code, coa.name, coa.account_type, coa.normal_balance, coa.opening_balance
            HAVING coa.opening_balance <> 0
                OR COALESCE(SUM(CASE WHEN je.id IS NOT NULL THEN jl.functional_debit ELSE 0 END), 0) <> 0
                OR COALESCE(SUM(CASE WHEN je.id IS NOT NULL THEN jl.functional_credit ELSE 0 END), 0) <> 0
            ORDER BY coa.code ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(as_of_date)
        .fetch_all(pool)
        .await?;

        let mut total_debits = Decimal::ZERO;
        let mut total_credits = Decimal::ZERO;
        let mut total_ending_debits = Decimal::ZERO;
        let mut total_ending_credits = Decimal::ZERO;
        let mut lines = Vec::with_capacity(rows.len());

        for r in rows {
            let signed_debit = if r.normal_balance == "debit" {
                r.opening_balance + r.debit_total - r.credit_total
            } else {
                r.debit_total - r.credit_total - r.opening_balance
            };
            let (ending_debit, ending_credit) = if signed_debit >= Decimal::ZERO {
                (signed_debit, Decimal::ZERO)
            } else {
                (Decimal::ZERO, -signed_debit)
            };

            total_debits += r.debit_total;
            total_credits += r.credit_total;
            total_ending_debits += ending_debit;
            total_ending_credits += ending_credit;

            lines.push(TrialBalanceLine {
                account_id: r.account_id,
                code: r.code,
                name: r.name,
                account_type: r.account_type,
                normal_balance: r.normal_balance,
                debit_total: r.debit_total,
                credit_total: r.credit_total,
                ending_debit,
                ending_credit,
            });
        }

        let is_balanced =
            total_debits == total_credits && total_ending_debits == total_ending_credits;

        Ok(TrialBalanceReport {
            organization_id: org_id,
            as_of_date,
            lines,
            total_debits,
            total_credits,
            total_ending_debits,
            total_ending_credits,
            is_balanced,
        })
    }

    pub async fn summary(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<AccountingSummary, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "ledger:read").await?;

        let currency_code: String = sqlx::query_scalar(
            "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".to_string()))?;

        let tb = Self::trial_balance(pool, ctx, org_id, None).await?;

        let mut total_assets = Decimal::ZERO;
        let mut total_liabilities = Decimal::ZERO;
        let mut total_equity = Decimal::ZERO;
        let mut total_revenue = Decimal::ZERO;
        let mut total_expenses = Decimal::ZERO;

        for line in &tb.lines {
            let net = compute_net_balance(
                &line.normal_balance,
                Decimal::ZERO,
                line.ending_debit,
                line.ending_credit,
            );
            match line.account_type.as_str() {
                "assets" => total_assets += net,
                "liabilities" => total_liabilities += net,
                "equity" => total_equity += net,
                "revenue" | "other_income" => total_revenue += net,
                "expenses" | "cost_of_goods_sold" | "other_expenses" => total_expenses += net,
                _ => {}
            }
        }

        let posted_journal_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM journal_entries WHERE tenant_id = $1 AND organization_id = $2 AND status IN ('posted', 'reversed')",
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(pool)
        .await?;

        let draft_journal_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM journal_entries WHERE tenant_id = $1 AND organization_id = $2 AND status IN ('draft', 'pending_approval', 'approved')",
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(pool)
        .await?;

        Ok(AccountingSummary {
            organization_id: org_id,
            currency_code,
            total_assets,
            total_liabilities,
            total_equity,
            total_revenue,
            total_expenses,
            net_profit: total_revenue - total_expenses,
            posted_journal_count,
            draft_journal_count,
            trial_balance_balanced: tb.is_balanced,
        })
    }
}
