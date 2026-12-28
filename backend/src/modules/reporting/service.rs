use std::collections::{HashMap, HashSet};

use chrono::{Datelike, Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::common::{
    context::AuthContext,
    error::AppError,
    export::{render_csv, render_pdf, render_xlsx, ExportTable},
};
use crate::modules::{
    accounts_payable::service::AccountsPayableService,
    accounts_receivable::service::AccountsReceivableService,
    currencies::service::CurrencyService,
    general_ledger::service::GeneralLedgerService,
    rbac::service::RbacService,
    recurring::service::advance_schedule_date,
    reporting::model::{
        BalanceSheetQuery, BalanceSheetReport, CashFlowForecastHorizon, CashFlowForecastQuery,
        CashFlowForecastReport, CashFlowLine, CashFlowQuery, CashFlowReport, ExportReportQuery,
        ExportedFile, LedgerActivityAccountRow, LedgerActivityQuery, LedgerActivityReport,
        ProfitAndLossQuery, ProfitAndLossReport, StatementAccountLine, TagPnlSummaryQuery,
        TagPnlSummaryRow,
    },
};

#[derive(FromRow)]
struct ForecastDocRow {
    due_date: NaiveDate,
    open_functional: Decimal,
}

#[derive(FromRow)]
struct ForecastRecurringRow {
    template_type: String,
    frequency: String,
    next_run_date: NaiveDate,
    end_date: Option<NaiveDate>,
    lines_json: serde_json::Value,
}

pub struct ReportingService;

#[derive(sqlx::FromRow)]
struct AccountPeriodAgg {
    account_id: Uuid,
    code: String,
    name: String,
    account_type: String,
    normal_balance: String,
    reporting_classification: Option<String>,
    opening_balance: Decimal,
    debit_total: Decimal,
    credit_total: Decimal,
}

async fn org_info_and_rate(
    pool: &PgPool,
    tenant_id: Uuid,
    org_id: Uuid,
    requested_currency: Option<&str>,
    rate_date: NaiveDate,
) -> Result<(String, String, Decimal, u32), AppError> {
    let (org_name, org_code, fn_ccy, fn_dp): (String, String, String, i16) = sqlx::query_as(
        r#"
        SELECT o.name, o.code, o.functional_currency, c.decimal_places
        FROM organizations o
        JOIN currencies c ON c.code = o.functional_currency
        WHERE o.id = $1 AND o.tenant_id = $2
        "#,
    )
    .bind(org_id)
    .bind(tenant_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Organization not found".to_string()))?;

    let target_ccy = requested_currency
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fn_ccy.clone());

    let (rate, dp) = if target_ccy == fn_ccy {
        (Decimal::ONE, fn_dp as u32)
    } else {
        let target_dp: i16 = sqlx::query_scalar(
            "SELECT decimal_places FROM currencies WHERE code = $1 AND is_active = TRUE",
        )
        .bind(&target_ccy)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::Validation(format!("Unsupported currency '{}'", target_ccy)))?;
        let r = CurrencyService::resolve_rate_internal(
            pool,
            tenant_id,
            org_id,
            &fn_ccy,
            &target_ccy,
            rate_date,
        )
        .await?
        .rate;
        (r, target_dp as u32)
    };

    Ok((format!("{} ({})", org_name, org_code), target_ccy, rate, dp))
}

async fn fetch_account_activity(
    pool: &PgPool,
    tenant_id: Uuid,
    org_id: Uuid,
    from_date: Option<NaiveDate>,
    to_date: NaiveDate,
) -> Result<Vec<AccountPeriodAgg>, AppError> {
    fetch_account_activity_for_tag(pool, tenant_id, org_id, from_date, to_date, None).await
}

async fn fetch_account_activity_for_tag(
    pool: &PgPool,
    tenant_id: Uuid,
    org_id: Uuid,
    from_date: Option<NaiveDate>,
    to_date: NaiveDate,
    tag_value_id: Option<Uuid>,
) -> Result<Vec<AccountPeriodAgg>, AppError> {
    let rows = sqlx::query_as::<_, AccountPeriodAgg>(
        r#"
        SELECT coa.id AS account_id,
               coa.code,
               coa.name,
               coa.account_type,
               coa.normal_balance,
               coa.reporting_classification,
               coa.opening_balance,
               COALESCE(SUM(CASE WHEN je.id IS NOT NULL THEN jl.functional_debit ELSE 0 END), 0) AS debit_total,
               COALESCE(SUM(CASE WHEN je.id IS NOT NULL THEN jl.functional_credit ELSE 0 END), 0) AS credit_total
        FROM chart_of_accounts coa
        LEFT JOIN journal_lines jl ON jl.account_id = coa.id
          AND ($5::uuid IS NULL OR EXISTS (
              SELECT 1 FROM journal_line_tags jlt
              WHERE jlt.journal_line_id = jl.id AND jlt.tag_value_id = $5
          ))
        LEFT JOIN journal_entries je
               ON je.id = jl.journal_entry_id
              AND je.status IN ('posted', 'reversed')
              AND ($3::date IS NULL OR je.posting_date >= $3)
              AND je.posting_date <= $4
        WHERE coa.tenant_id = $1 AND coa.organization_id = $2 AND coa.is_active = TRUE
        GROUP BY coa.id, coa.code, coa.name, coa.account_type, coa.normal_balance,
                 coa.reporting_classification, coa.opening_balance
        ORDER BY coa.code ASC
        "#,
    )
    .bind(tenant_id)
    .bind(org_id)
    .bind(from_date)
    .bind(to_date)
    .bind(tag_value_id)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

fn net_movement(row: &AccountPeriodAgg, include_opening: bool) -> Decimal {
    let open = if include_opening {
        row.opening_balance
    } else {
        Decimal::ZERO
    };
    if row.normal_balance == "debit" {
        open + row.debit_total - row.credit_total
    } else {
        open + row.credit_total - row.debit_total
    }
}

fn is_cash_account(code: &str, id: Uuid, linked_bank_gl_ids: &HashSet<Uuid>) -> bool {
    linked_bank_gl_ids.contains(&id) || code == "1010" || code.starts_with("10")
}

fn is_non_current_asset(code: &str, cls: Option<&str>) -> bool {
    matches!(cls, Some("non_current_assets")) || code >= "1500"
}

fn is_non_current_liability(code: &str, cls: Option<&str>) -> bool {
    matches!(cls, Some("non_current_liabilities")) || code >= "2500"
}

impl ReportingService {
    /// Generates a Profit & Loss statement computed strictly from posted General Ledger entries.
    pub async fn profit_and_loss(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        query: ProfitAndLossQuery,
    ) -> Result<ProfitAndLossReport, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "report:read").await?;

        let today = Utc::now().date_naive();
        let from_date = query
            .from_date
            .unwrap_or_else(|| NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap());
        let to_date = query.to_date.unwrap_or(today);
        if to_date < from_date {
            return Err(AppError::Validation(
                "to_date cannot be before from_date".to_string(),
            ));
        }

        let (org_label, target_ccy, fx_rate, dp) = org_info_and_rate(
            pool,
            ctx.tenant_id,
            org_id,
            query.reporting_currency.as_deref(),
            to_date,
        )
        .await?;

        let primary_rows = fetch_account_activity_for_tag(
            pool,
            ctx.tenant_id,
            org_id,
            Some(from_date),
            to_date,
            query.tag_value_id,
        )
        .await?;

        let comp_map: Option<HashMap<Uuid, Decimal>> =
            match (query.compare_from_date, query.compare_to_date) {
                (Some(cf), Some(ct)) => {
                    let crows = fetch_account_activity_for_tag(
                        pool,
                        ctx.tenant_id,
                        org_id,
                        Some(cf),
                        ct,
                        query.tag_value_id,
                    )
                    .await?;
                    let mut m = HashMap::new();
                    for r in crows {
                        let amt = (net_movement(&r, false) * fx_rate).round_dp(dp);
                        m.insert(r.account_id, amt);
                    }
                    Some(m)
                }
                _ => None,
            };

        let mut revenue_lines = Vec::new();
        let mut cogs_lines = Vec::new();
        let mut operating_expense_lines = Vec::new();
        let mut other_income_lines = Vec::new();
        let mut other_expense_lines = Vec::new();

        let mut total_revenue = Decimal::ZERO;
        let mut total_cogs = Decimal::ZERO;
        let mut total_operating_expenses = Decimal::ZERO;
        let mut total_other_income = Decimal::ZERO;
        let mut total_other_expenses = Decimal::ZERO;

        let mut comp_rev = Decimal::ZERO;
        let mut comp_cogs = Decimal::ZERO;
        let mut comp_opex = Decimal::ZERO;
        let mut comp_other_inc = Decimal::ZERO;
        let mut comp_other_exp = Decimal::ZERO;

        for r in primary_rows {
            if !matches!(
                r.account_type.as_str(),
                "revenue" | "cost_of_goods_sold" | "expenses" | "other_income" | "other_expenses"
            ) {
                continue;
            }
            let amount = (net_movement(&r, false) * fx_rate).round_dp(dp);
            let comp_amt = comp_map
                .as_ref()
                .map(|m| m.get(&r.account_id).copied().unwrap_or(Decimal::ZERO));

            if amount == Decimal::ZERO && comp_amt.unwrap_or(Decimal::ZERO) == Decimal::ZERO {
                continue;
            }

            let line = StatementAccountLine {
                account_id: Some(r.account_id),
                code: r.code,
                name: r.name,
                account_type: r.account_type.clone(),
                reporting_classification: r.reporting_classification,
                amount,
                comparative_amount: comp_amt,
                variance: comp_amt.map(|c| amount - c),
                percentage_of_revenue: None,
            };

            match r.account_type.as_str() {
                "revenue" => {
                    total_revenue += amount;
                    comp_rev += comp_amt.unwrap_or(Decimal::ZERO);
                    revenue_lines.push(line);
                }
                "cost_of_goods_sold" => {
                    total_cogs += amount;
                    comp_cogs += comp_amt.unwrap_or(Decimal::ZERO);
                    cogs_lines.push(line);
                }
                "expenses" => {
                    total_operating_expenses += amount;
                    comp_opex += comp_amt.unwrap_or(Decimal::ZERO);
                    operating_expense_lines.push(line);
                }
                "other_income" => {
                    total_other_income += amount;
                    comp_other_inc += comp_amt.unwrap_or(Decimal::ZERO);
                    other_income_lines.push(line);
                }
                "other_expenses" => {
                    total_other_expenses += amount;
                    comp_other_exp += comp_amt.unwrap_or(Decimal::ZERO);
                    other_expense_lines.push(line);
                }
                _ => {}
            }
        }

        let hundred = Decimal::from(100);
        if total_revenue > Decimal::ZERO {
            for grp in [
                &mut revenue_lines,
                &mut cogs_lines,
                &mut operating_expense_lines,
                &mut other_income_lines,
                &mut other_expense_lines,
            ] {
                for l in grp.iter_mut() {
                    l.percentage_of_revenue =
                        Some((l.amount * hundred / total_revenue).round_dp(2));
                }
            }
        }

        let gross_profit = total_revenue - total_cogs;
        let operating_income = gross_profit - total_operating_expenses;
        let net_profit = operating_income + total_other_income - total_other_expenses;
        let gross_margin_percent = if total_revenue > Decimal::ZERO {
            Some((gross_profit * hundred / total_revenue).round_dp(2))
        } else {
            None
        };
        let net_margin_percent = if total_revenue > Decimal::ZERO {
            Some((net_profit * hundred / total_revenue).round_dp(2))
        } else {
            None
        };
        let comparative_net_profit = comp_map
            .as_ref()
            .map(|_| (comp_rev - comp_cogs) - comp_opex + comp_other_inc - comp_other_exp);

        Ok(ProfitAndLossReport {
            organization_id: org_id,
            organization_name: org_label,
            currency_code: target_ccy,
            from_date,
            to_date,
            compare_from_date: query.compare_from_date,
            compare_to_date: query.compare_to_date,
            revenue_lines,
            cogs_lines,
            operating_expense_lines,
            other_income_lines,
            other_expense_lines,
            total_revenue,
            total_cogs,
            gross_profit,
            gross_margin_percent,
            total_operating_expenses,
            operating_income,
            total_other_income,
            total_other_expenses,
            net_profit,
            comparative_net_profit,
            net_margin_percent,
        })
    }

    /// Generates a cumulative Balance Sheet as of a date and verifies `Assets = Liabilities + Equity`.
    pub async fn balance_sheet(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        query: BalanceSheetQuery,
    ) -> Result<BalanceSheetReport, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "report:read").await?;

        let as_of_date = query.as_of_date.unwrap_or_else(|| Utc::now().date_naive());
        let (org_label, target_ccy, fx_rate, dp) = org_info_and_rate(
            pool,
            ctx.tenant_id,
            org_id,
            query.reporting_currency.as_deref(),
            as_of_date,
        )
        .await?;

        let rows = fetch_account_activity(pool, ctx.tenant_id, org_id, None, as_of_date).await?;

        let comp_map: Option<HashMap<Uuid, Decimal>> = match query.comparative_as_of_date {
            Some(comp_date) => {
                let crows =
                    fetch_account_activity(pool, ctx.tenant_id, org_id, None, comp_date).await?;
                let mut m = HashMap::new();
                for r in crows {
                    m.insert(
                        r.account_id,
                        (net_movement(&r, true) * fx_rate).round_dp(dp),
                    );
                }
                Some(m)
            }
            None => None,
        };

        let mut current_assets = Vec::new();
        let mut non_current_assets = Vec::new();
        let mut current_liabilities = Vec::new();
        let mut non_current_liabilities = Vec::new();
        let mut equity_lines = Vec::new();

        let mut total_current_assets = Decimal::ZERO;
        let mut total_non_current_assets = Decimal::ZERO;
        let mut total_current_liabilities = Decimal::ZERO;
        let mut total_non_current_liabilities = Decimal::ZERO;
        let mut equity_accounts_total = Decimal::ZERO;
        let mut current_period_earnings = Decimal::ZERO;
        let mut comp_total_assets = Decimal::ZERO;

        for r in rows {
            let amount = (net_movement(&r, true) * fx_rate).round_dp(dp);
            let comp_amt = comp_map
                .as_ref()
                .map(|m| m.get(&r.account_id).copied().unwrap_or(Decimal::ZERO));

            match r.account_type.as_str() {
                "revenue" | "other_income" => {
                    current_period_earnings += amount;
                    continue;
                }
                "cost_of_goods_sold" | "expenses" | "other_expenses" => {
                    current_period_earnings -= amount;
                    continue;
                }
                _ => {}
            }

            if amount == Decimal::ZERO && comp_amt.unwrap_or(Decimal::ZERO) == Decimal::ZERO {
                continue;
            }

            let line = StatementAccountLine {
                account_id: Some(r.account_id),
                code: r.code.clone(),
                name: r.name,
                account_type: r.account_type.clone(),
                reporting_classification: r.reporting_classification.clone(),
                amount,
                comparative_amount: comp_amt,
                variance: comp_amt.map(|c| amount - c),
                percentage_of_revenue: None,
            };

            match r.account_type.as_str() {
                "assets" => {
                    comp_total_assets += comp_amt.unwrap_or(Decimal::ZERO);
                    if is_non_current_asset(&r.code, r.reporting_classification.as_deref()) {
                        total_non_current_assets += amount;
                        non_current_assets.push(line);
                    } else {
                        total_current_assets += amount;
                        current_assets.push(line);
                    }
                }
                "liabilities" => {
                    if is_non_current_liability(&r.code, r.reporting_classification.as_deref()) {
                        total_non_current_liabilities += amount;
                        non_current_liabilities.push(line);
                    } else {
                        total_current_liabilities += amount;
                        current_liabilities.push(line);
                    }
                }
                "equity" => {
                    equity_accounts_total += amount;
                    equity_lines.push(line);
                }
                _ => {}
            }
        }

        if current_period_earnings != Decimal::ZERO {
            equity_lines.push(StatementAccountLine {
                account_id: None,
                code: "EARN".to_string(),
                name: "Current Period Net Profit / (Loss)".to_string(),
                account_type: "equity".to_string(),
                reporting_classification: Some("retained_earnings".to_string()),
                amount: current_period_earnings,
                comparative_amount: None,
                variance: None,
                percentage_of_revenue: None,
            });
        }

        let total_assets = total_current_assets + total_non_current_assets;
        let total_liabilities = total_current_liabilities + total_non_current_liabilities;
        let total_equity = equity_accounts_total + current_period_earnings;
        let total_liabilities_and_equity = total_liabilities + total_equity;
        let is_balanced = total_assets == total_liabilities_and_equity;

        Ok(BalanceSheetReport {
            organization_id: org_id,
            organization_name: org_label,
            currency_code: target_ccy,
            as_of_date,
            comparative_as_of_date: query.comparative_as_of_date,
            current_assets,
            non_current_assets,
            current_liabilities,
            non_current_liabilities,
            equity_lines,
            total_current_assets,
            total_non_current_assets,
            total_assets,
            total_current_liabilities,
            total_non_current_liabilities,
            total_liabilities,
            current_period_earnings,
            total_equity,
            total_liabilities_and_equity,
            comparative_total_assets: comp_map.map(|_| comp_total_assets),
            is_balanced,
        })
    }

    /// Generates a Cash Flow Statement using either `indirect` or `direct` method.
    pub async fn cash_flow(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        query: CashFlowQuery,
    ) -> Result<CashFlowReport, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "report:read").await?;

        let today = Utc::now().date_naive();
        let from_date = query
            .from_date
            .unwrap_or_else(|| NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap());
        let to_date = query.to_date.unwrap_or(today);
        if to_date < from_date {
            return Err(AppError::Validation(
                "to_date cannot be before from_date".to_string(),
            ));
        }

        let method = query
            .method
            .as_deref()
            .unwrap_or("indirect")
            .trim()
            .to_lowercase();
        if !matches!(method.as_str(), "indirect" | "direct") {
            return Err(AppError::Validation(
                "method must be 'indirect' or 'direct'".to_string(),
            ));
        }

        let (org_label, target_ccy, fx_rate, dp) = org_info_and_rate(
            pool,
            ctx.tenant_id,
            org_id,
            query.reporting_currency.as_deref(),
            to_date,
        )
        .await?;

        let linked_bank_ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT DISTINCT gl_account_id FROM bank_accounts WHERE tenant_id = $1 AND organization_id = $2",
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        let bank_set: HashSet<Uuid> = linked_bank_ids.into_iter().collect();

        let pre_date = from_date
            .pred_opt()
            .ok_or_else(|| AppError::Internal("Date underflow".to_string()))?;
        let pre_rows = fetch_account_activity(pool, ctx.tenant_id, org_id, None, pre_date).await?;
        let post_rows = fetch_account_activity(pool, ctx.tenant_id, org_id, None, to_date).await?;

        let mut opening_cash_balance = Decimal::ZERO;
        for r in &pre_rows {
            if r.account_type == "assets" && is_cash_account(&r.code, r.account_id, &bank_set) {
                opening_cash_balance += (net_movement(r, true) * fx_rate).round_dp(dp);
            }
        }
        let mut closing_cash_balance = Decimal::ZERO;
        for r in &post_rows {
            if r.account_type == "assets" && is_cash_account(&r.code, r.account_id, &bank_set) {
                closing_cash_balance += (net_movement(r, true) * fx_rate).round_dp(dp);
            }
        }
        let net_change_in_cash = closing_cash_balance - opening_cash_balance;

        let mut operating_activities = Vec::new();
        let mut investing_activities = Vec::new();
        let mut financing_activities = Vec::new();

        if method == "indirect" {
            let pnl = Self::profit_and_loss(
                pool,
                ctx,
                org_id,
                ProfitAndLossQuery {
                    from_date: Some(from_date),
                    to_date: Some(to_date),
                    compare_from_date: None,
                    compare_to_date: None,
                    reporting_currency: query.reporting_currency.clone(),
                    tag_value_id: None,
                },
            )
            .await?;
            operating_activities.push(CashFlowLine {
                label: "Net Profit / (Loss)".to_string(),
                account_code: None,
                amount: pnl.net_profit,
            });

            let period_rows =
                fetch_account_activity(pool, ctx.tenant_id, org_id, Some(from_date), to_date)
                    .await?;
            for r in period_rows {
                match r.account_type.as_str() {
                    "assets" => {
                        if is_cash_account(&r.code, r.account_id, &bank_set) {
                            continue;
                        }
                        let delta = (net_movement(&r, false) * fx_rate).round_dp(dp);
                        if delta == Decimal::ZERO {
                            continue;
                        }
                        // Asset increase consumes cash (-delta); asset decrease generates cash
                        let cash_impact = -delta;
                        if is_non_current_asset(&r.code, r.reporting_classification.as_deref()) {
                            if r.code == "1590" {
                                operating_activities.push(CashFlowLine {
                                    label: format!("Depreciation & Amortization ({})", r.name),
                                    account_code: Some(r.code),
                                    amount: cash_impact,
                                });
                            } else {
                                investing_activities.push(CashFlowLine {
                                    label: format!("Fixed / Non-Current Assets ({})", r.name),
                                    account_code: Some(r.code),
                                    amount: cash_impact,
                                });
                            }
                        } else {
                            operating_activities.push(CashFlowLine {
                                label: format!("Change in {}", r.name),
                                account_code: Some(r.code),
                                amount: cash_impact,
                            });
                        }
                    }
                    "liabilities" => {
                        let delta = (net_movement(&r, false) * fx_rate).round_dp(dp);
                        if delta == Decimal::ZERO {
                            continue;
                        }
                        if is_non_current_liability(&r.code, r.reporting_classification.as_deref())
                        {
                            financing_activities.push(CashFlowLine {
                                label: format!("Proceeds / Repayment ({})", r.name),
                                account_code: Some(r.code),
                                amount: delta,
                            });
                        } else {
                            operating_activities.push(CashFlowLine {
                                label: format!("Change in {}", r.name),
                                account_code: Some(r.code),
                                amount: delta,
                            });
                        }
                    }
                    "equity" => {
                        let delta = (net_movement(&r, false) * fx_rate).round_dp(dp);
                        if delta != Decimal::ZERO {
                            financing_activities.push(CashFlowLine {
                                label: format!("Equity / Capital ({})", r.name),
                                account_code: Some(r.code),
                                amount: delta,
                            });
                        }
                    }
                    _ => {}
                }
            }
        } else {
            // Direct Method: aggregate counterparty offset accounts of posted cash-affecting journals
            #[derive(sqlx::FromRow)]
            struct DirectRow {
                offset_code: String,
                offset_name: String,
                offset_type: String,
                reporting_classification: Option<String>,
                net_cash_effect: Decimal,
            }

            let cash_acc_ids: Vec<Uuid> = post_rows
                .iter()
                .filter(|r| {
                    r.account_type == "assets" && is_cash_account(&r.code, r.account_id, &bank_set)
                })
                .map(|r| r.account_id)
                .collect();

            if !cash_acc_ids.is_empty() {
                let drows = sqlx::query_as::<_, DirectRow>(
                    r#"
                    SELECT coa.code AS offset_code,
                           coa.name AS offset_name,
                           coa.account_type AS offset_type,
                           coa.reporting_classification,
                           COALESCE(SUM(jl.functional_credit - jl.functional_debit), 0) AS net_cash_effect
                    FROM journal_lines jl
                    JOIN journal_entries je ON je.id = jl.journal_entry_id
                    JOIN chart_of_accounts coa ON coa.id = jl.account_id
                    WHERE je.tenant_id = $1 AND je.organization_id = $2
                      AND je.status IN ('posted', 'reversed')
                      AND je.posting_date BETWEEN $3 AND $4
                      AND EXISTS (
                          SELECT 1 FROM journal_lines cjl
                          WHERE cjl.journal_entry_id = je.id
                            AND cjl.account_id = ANY($5)
                      )
                      AND NOT (jl.account_id = ANY($5))
                    GROUP BY coa.code, coa.name, coa.account_type, coa.reporting_classification
                    HAVING COALESCE(SUM(jl.functional_credit - jl.functional_debit), 0) <> 0
                    ORDER BY coa.code ASC
                    "#,
                )
                .bind(ctx.tenant_id)
                .bind(org_id)
                .bind(from_date)
                .bind(to_date)
                .bind(&cash_acc_ids)
                .fetch_all(pool)
                .await?;

                for d in drows {
                    let amt = (d.net_cash_effect * fx_rate).round_dp(dp);
                    if amt == Decimal::ZERO {
                        continue;
                    }
                    let item = CashFlowLine {
                        label: format!("Cash Flow: {}", d.offset_name),
                        account_code: Some(d.offset_code.clone()),
                        amount: amt,
                    };
                    if d.offset_type == "assets"
                        && is_non_current_asset(
                            &d.offset_code,
                            d.reporting_classification.as_deref(),
                        )
                    {
                        investing_activities.push(item);
                    } else if d.offset_type == "equity"
                        || (d.offset_type == "liabilities"
                            && is_non_current_liability(
                                &d.offset_code,
                                d.reporting_classification.as_deref(),
                            ))
                    {
                        financing_activities.push(item);
                    } else {
                        operating_activities.push(item);
                    }
                }
            }
        }

        let net_cash_from_operating: Decimal = operating_activities.iter().map(|l| l.amount).sum();
        let net_cash_from_investing: Decimal = investing_activities.iter().map(|l| l.amount).sum();
        let net_cash_from_financing: Decimal = financing_activities.iter().map(|l| l.amount).sum();

        let sum_activities =
            net_cash_from_operating + net_cash_from_investing + net_cash_from_financing;
        let reconciles_to_cash = sum_activities == net_change_in_cash
            && (opening_cash_balance + net_change_in_cash) == closing_cash_balance;

        Ok(CashFlowReport {
            organization_id: org_id,
            organization_name: org_label,
            currency_code: target_ccy,
            method,
            from_date,
            to_date,
            operating_activities,
            investing_activities,
            financing_activities,
            net_cash_from_operating,
            net_cash_from_investing,
            net_cash_from_financing,
            net_change_in_cash,
            opening_cash_balance,
            closing_cash_balance,
            reconciles_to_cash,
        })
    }

    /// Generates a Per-Ledger (General Ledger Activity) report showing transaction counts, debits, credits,
    /// opening/closing balances, and last transaction date for every ledger account in the period.
    pub async fn ledger_activity(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        query: LedgerActivityQuery,
    ) -> Result<LedgerActivityReport, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "report:read").await?;

        let today = Utc::now().date_naive();
        let from_date = query
            .from_date
            .unwrap_or_else(|| NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap());
        let to_date = query.to_date.unwrap_or(today);
        if to_date < from_date {
            return Err(AppError::Validation(
                "to_date must be on or after from_date".to_string(),
            ));
        }

        let (org_label, target_ccy, fx_rate, dp) = org_info_and_rate(
            pool,
            ctx.tenant_id,
            org_id,
            query.reporting_currency.as_deref(),
            to_date,
        )
        .await?;

        #[derive(sqlx::FromRow)]
        struct LedgerAggRow {
            account_id: Uuid,
            code: String,
            name: String,
            account_type: String,
            normal_balance: String,
            base_opening: Decimal,
            prior_debit: Decimal,
            prior_credit: Decimal,
            period_debit: Decimal,
            period_credit: Decimal,
            transaction_count: i64,
            journal_line_count: i64,
            last_transaction_date: Option<NaiveDate>,
        }

        let account_type_filter = query
            .account_type
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        let search_filter = query
            .search
            .as_deref()
            .map(|s| format!("%{}%", s.trim()))
            .filter(|s| s != "%%");

        let rows = sqlx::query_as::<_, LedgerAggRow>(
            r#"
            SELECT coa.id AS account_id,
                   coa.code,
                   coa.name,
                   coa.account_type,
                   coa.normal_balance,
                   coa.opening_balance AS base_opening,
                   COALESCE(SUM(CASE WHEN je.id IS NOT NULL AND je.posting_date < $3 THEN jl.functional_debit ELSE 0 END), 0) AS prior_debit,
                   COALESCE(SUM(CASE WHEN je.id IS NOT NULL AND je.posting_date < $3 THEN jl.functional_credit ELSE 0 END), 0) AS prior_credit,
                   COALESCE(SUM(CASE WHEN je.id IS NOT NULL AND je.posting_date >= $3 AND je.posting_date <= $4 THEN jl.functional_debit ELSE 0 END), 0) AS period_debit,
                   COALESCE(SUM(CASE WHEN je.id IS NOT NULL AND je.posting_date >= $3 AND je.posting_date <= $4 THEN jl.functional_credit ELSE 0 END), 0) AS period_credit,
                   COUNT(DISTINCT CASE WHEN je.id IS NOT NULL AND je.posting_date >= $3 AND je.posting_date <= $4 THEN je.id END) AS transaction_count,
                   COUNT(CASE WHEN je.id IS NOT NULL AND je.posting_date >= $3 AND je.posting_date <= $4 THEN jl.id END) AS journal_line_count,
                   MAX(CASE WHEN je.id IS NOT NULL AND je.posting_date >= $3 AND je.posting_date <= $4 THEN je.posting_date END) AS last_transaction_date
            FROM chart_of_accounts coa
            LEFT JOIN journal_lines jl ON jl.account_id = coa.id
            LEFT JOIN journal_entries je
                   ON je.id = jl.journal_entry_id
                  AND je.status IN ('posted', 'reversed')
            WHERE coa.tenant_id = $1 AND coa.organization_id = $2 AND coa.is_active = TRUE
              AND ($5::text IS NULL OR coa.account_type = $5)
              AND ($6::text IS NULL OR coa.code ILIKE $6 OR coa.name ILIKE $6)
            GROUP BY coa.id, coa.code, coa.name, coa.account_type, coa.normal_balance, coa.opening_balance
            ORDER BY coa.code ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(from_date)
        .bind(to_date)
        .bind(account_type_filter.as_deref())
        .bind(search_filter.as_deref())
        .fetch_all(pool)
        .await?;

        let include_zero = query.include_zero_activity.unwrap_or(false);
        let mut accounts = Vec::new();
        let mut total_debits = Decimal::ZERO;
        let mut total_credits = Decimal::ZERO;
        let mut active_ledger_count = 0usize;

        for r in rows {
            let (open_bal, period_dr, period_cr, net_chg, close_bal) = compute_ledger_balances(
                &r.normal_balance,
                r.base_opening,
                r.prior_debit,
                r.prior_credit,
                r.period_debit,
                r.period_credit,
                fx_rate,
                dp,
            );

            let has_activity =
                r.transaction_count > 0 || open_bal != Decimal::ZERO || close_bal != Decimal::ZERO;
            if r.transaction_count > 0 {
                active_ledger_count += 1;
            }
            if !include_zero && !has_activity {
                continue;
            }

            total_debits += period_dr;
            total_credits += period_cr;

            accounts.push(LedgerActivityAccountRow {
                account_id: r.account_id,
                code: r.code,
                name: r.name,
                account_type: r.account_type,
                normal_balance: r.normal_balance,
                opening_balance: open_bal,
                transaction_count: r.transaction_count,
                journal_line_count: r.journal_line_count,
                debit_total: period_dr,
                credit_total: period_cr,
                net_change: net_chg,
                closing_balance: close_bal,
                last_transaction_date: r.last_transaction_date,
            });
        }

        let distinct_period_tx: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM journal_entries je
            WHERE je.tenant_id = $1 AND je.organization_id = $2
              AND je.status IN ('posted', 'reversed')
              AND je.posting_date >= $3 AND je.posting_date <= $4
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(from_date)
        .bind(to_date)
        .fetch_one(pool)
        .await?;

        Ok(LedgerActivityReport {
            organization_id: org_id,
            organization_name: org_label,
            currency_code: target_ccy,
            from_date,
            to_date,
            active_ledger_count,
            total_transaction_count: distinct_period_tx,
            total_debits,
            total_credits,
            accounts,
        })
    }

    /// Exports any core financial statement in CSV, XLSX, PDF, or JSON with full report metadata.
    pub async fn export_report(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        query: ExportReportQuery,
    ) -> Result<ExportedFile, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "report:export").await?;

        let report_key = query.report.trim().to_lowercase();
        let fmt = query.format.trim().to_lowercase();
        if !matches!(fmt.as_str(), "csv" | "xlsx" | "pdf" | "json") {
            return Err(AppError::Validation(
                "format must be 'csv', 'xlsx', 'pdf', or 'json'".to_string(),
            ));
        }

        let generated_at = Utc::now().to_rfc3339();
        let (table, json_bytes): (ExportTable, Vec<u8>) = match report_key.as_str() {
            "profit_and_loss" => {
                let rpt = Self::profit_and_loss(
                    pool,
                    ctx,
                    org_id,
                    ProfitAndLossQuery {
                        from_date: query.from_date,
                        to_date: query.to_date,
                        compare_from_date: None,
                        compare_to_date: None,
                        reporting_currency: query.reporting_currency.clone(),
                        tag_value_id: None,
                    },
                )
                .await?;
                let mut rows = Vec::new();
                for l in &rpt.revenue_lines {
                    rows.push(vec![
                        format!("{} {}", l.code, l.name),
                        "Revenue".to_string(),
                        l.amount.to_string(),
                    ]);
                }
                rows.push(vec![
                    "Total Revenue".to_string(),
                    "".to_string(),
                    rpt.total_revenue.to_string(),
                ]);
                for l in &rpt.cogs_lines {
                    rows.push(vec![
                        format!("{} {}", l.code, l.name),
                        "COGS".to_string(),
                        l.amount.to_string(),
                    ]);
                }
                rows.push(vec![
                    "Gross Profit".to_string(),
                    "".to_string(),
                    rpt.gross_profit.to_string(),
                ]);
                for l in &rpt.operating_expense_lines {
                    rows.push(vec![
                        format!("{} {}", l.code, l.name),
                        "Operating Expense".to_string(),
                        l.amount.to_string(),
                    ]);
                }
                for l in &rpt.other_income_lines {
                    rows.push(vec![
                        format!("{} {}", l.code, l.name),
                        "Other Income".to_string(),
                        l.amount.to_string(),
                    ]);
                }
                for l in &rpt.other_expense_lines {
                    rows.push(vec![
                        format!("{} {}", l.code, l.name),
                        "Other Expense".to_string(),
                        l.amount.to_string(),
                    ]);
                }
                rows.push(vec![
                    "Net Profit / (Loss)".to_string(),
                    "".to_string(),
                    rpt.net_profit.to_string(),
                ]);
                let table = ExportTable {
                    title: "Profit and Loss Statement".to_string(),
                    organization_label: rpt.organization_name.clone(),
                    period_label: format!("{} to {}", rpt.from_date, rpt.to_date),
                    currency_code: rpt.currency_code.clone(),
                    generated_at: generated_at.clone(),
                    headers: vec![
                        "Account / Section".to_string(),
                        "Category".to_string(),
                        format!("Amount ({})", rpt.currency_code),
                    ],
                    rows,
                };
                (table, serde_json::to_vec_pretty(&rpt).unwrap_or_default())
            }
            "balance_sheet" => {
                let rpt = Self::balance_sheet(
                    pool,
                    ctx,
                    org_id,
                    BalanceSheetQuery {
                        as_of_date: query.as_of_date,
                        comparative_as_of_date: None,
                        reporting_currency: query.reporting_currency.clone(),
                    },
                )
                .await?;
                let mut rows = Vec::new();
                for l in rpt.current_assets.iter().chain(rpt.non_current_assets.iter()) {
                    rows.push(vec![
                        format!("{} {}", l.code, l.name),
                        "Assets".to_string(),
                        l.amount.to_string(),
                    ]);
                }
                rows.push(vec![
                    "Total Assets".to_string(),
                    "".to_string(),
                    rpt.total_assets.to_string(),
                ]);
                for l in rpt
                    .current_liabilities
                    .iter()
                    .chain(rpt.non_current_liabilities.iter())
                {
                    rows.push(vec![
                        format!("{} {}", l.code, l.name),
                        "Liabilities".to_string(),
                        l.amount.to_string(),
                    ]);
                }
                rows.push(vec![
                    "Total Liabilities".to_string(),
                    "".to_string(),
                    rpt.total_liabilities.to_string(),
                ]);
                for l in &rpt.equity_lines {
                    rows.push(vec![
                        format!("{} {}", l.code, l.name),
                        "Equity".to_string(),
                        l.amount.to_string(),
                    ]);
                }
                rows.push(vec![
                    "Total Liabilities & Equity".to_string(),
                    "".to_string(),
                    rpt.total_liabilities_and_equity.to_string(),
                ]);
                let table = ExportTable {
                    title: "Balance Sheet".to_string(),
                    organization_label: rpt.organization_name.clone(),
                    period_label: format!("As of {}", rpt.as_of_date),
                    currency_code: rpt.currency_code.clone(),
                    generated_at: generated_at.clone(),
                    headers: vec![
                        "Account".to_string(),
                        "Section".to_string(),
                        format!("Balance ({})", rpt.currency_code),
                    ],
                    rows,
                };
                (table, serde_json::to_vec_pretty(&rpt).unwrap_or_default())
            }
            "cash_flow" => {
                let rpt = Self::cash_flow(
                    pool,
                    ctx,
                    org_id,
                    CashFlowQuery {
                        from_date: query.from_date,
                        to_date: query.to_date,
                        method: query.method.clone(),
                        reporting_currency: query.reporting_currency.clone(),
                    },
                )
                .await?;
                let mut rows = Vec::new();
                for l in &rpt.operating_activities {
                    rows.push(vec![
                        l.label.clone(),
                        "Operating".to_string(),
                        l.amount.to_string(),
                    ]);
                }
                for l in &rpt.investing_activities {
                    rows.push(vec![
                        l.label.clone(),
                        "Investing".to_string(),
                        l.amount.to_string(),
                    ]);
                }
                for l in &rpt.financing_activities {
                    rows.push(vec![
                        l.label.clone(),
                        "Financing".to_string(),
                        l.amount.to_string(),
                    ]);
                }
                rows.push(vec![
                    "Opening Cash Balance".to_string(),
                    "Summary".to_string(),
                    rpt.opening_cash_balance.to_string(),
                ]);
                rows.push(vec![
                    "Net Change in Cash".to_string(),
                    "Summary".to_string(),
                    rpt.net_change_in_cash.to_string(),
                ]);
                rows.push(vec![
                    "Closing Cash Balance".to_string(),
                    "Summary".to_string(),
                    rpt.closing_cash_balance.to_string(),
                ]);
                let table = ExportTable {
                    title: format!("Cash Flow Statement ({})", rpt.method),
                    organization_label: rpt.organization_name.clone(),
                    period_label: format!("{} to {}", rpt.from_date, rpt.to_date),
                    currency_code: rpt.currency_code.clone(),
                    generated_at: generated_at.clone(),
                    headers: vec![
                        "Line Item".to_string(),
                        "Activity".to_string(),
                        format!("Cash Flow ({})", rpt.currency_code),
                    ],
                    rows,
                };
                (table, serde_json::to_vec_pretty(&rpt).unwrap_or_default())
            }
            "trial_balance" => {
                let tb =
                    GeneralLedgerService::trial_balance(pool, ctx, org_id, query.as_of_date)
                        .await?;
                let (org_label, ccy, _, _) =
                    org_info_and_rate(pool, ctx.tenant_id, org_id, None, Utc::now().date_naive())
                        .await?;
                let mut rows: Vec<Vec<String>> = tb
                    .lines
                    .iter()
                    .map(|l| {
                        vec![
                            format!("{} {}", l.code, l.name),
                            l.debit_total.to_string(),
                            l.credit_total.to_string(),
                            l.ending_debit.to_string(),
                            l.ending_credit.to_string(),
                        ]
                    })
                    .collect();
                rows.push(vec![
                    "Totals".to_string(),
                    tb.total_debits.to_string(),
                    tb.total_credits.to_string(),
                    tb.total_ending_debits.to_string(),
                    tb.total_ending_credits.to_string(),
                ]);
                let table = ExportTable {
                    title: "Trial Balance".to_string(),
                    organization_label: org_label,
                    period_label: tb
                        .as_of_date
                        .map(|d| format!("As of {}", d))
                        .unwrap_or_else(|| "All Posted Entries".to_string()),
                    currency_code: ccy,
                    generated_at: generated_at.clone(),
                    headers: vec![
                        "Account".to_string(),
                        "Period Debit".to_string(),
                        "Period Credit".to_string(),
                        "Ending Debit".to_string(),
                        "Ending Credit".to_string(),
                    ],
                    rows,
                };
                (table, serde_json::to_vec_pretty(&tb).unwrap_or_default())
            }
            "ar_aging" | "ap_aging" => {
                let rpt = if report_key == "ar_aging" {
                    AccountsReceivableService::get_aging(pool, ctx, org_id, query.as_of_date)
                        .await?
                } else {
                    AccountsPayableService::get_aging(pool, ctx, org_id, query.as_of_date).await?
                };
                let (org_label, _, _, _) =
                    org_info_and_rate(pool, ctx.tenant_id, org_id, None, rpt.as_of_date).await?;
                let mut rows: Vec<Vec<String>> = rpt
                    .parties
                    .iter()
                    .map(|p| {
                        vec![
                            format!("{} {}", p.party_code, p.party_name),
                            p.buckets.current.to_string(),
                            p.buckets.days_1_30.to_string(),
                            p.buckets.days_31_60.to_string(),
                            p.buckets.days_61_90.to_string(),
                            p.buckets.days_90_plus.to_string(),
                            p.buckets.total.to_string(),
                        ]
                    })
                    .collect();
                rows.push(vec![
                    "Total".to_string(),
                    rpt.summary.current.to_string(),
                    rpt.summary.days_1_30.to_string(),
                    rpt.summary.days_31_60.to_string(),
                    rpt.summary.days_61_90.to_string(),
                    rpt.summary.days_90_plus.to_string(),
                    rpt.summary.total.to_string(),
                ]);
                let table = ExportTable {
                    title: if report_key == "ar_aging" {
                        "Accounts Receivable Aging".to_string()
                    } else {
                        "Accounts Payable Aging".to_string()
                    },
                    organization_label: org_label,
                    period_label: format!("As of {}", rpt.as_of_date),
                    currency_code: rpt.functional_currency.clone(),
                    generated_at: generated_at.clone(),
                    headers: vec![
                        "Party".to_string(),
                        "Current".to_string(),
                        "1-30 Days".to_string(),
                        "31-60 Days".to_string(),
                        "61-90 Days".to_string(),
                        "90+ Days".to_string(),
                        "Total".to_string(),
                    ],
                    rows,
                };
                (table, serde_json::to_vec_pretty(&rpt).unwrap_or_default())
            }
            "ledger_summary" => {
                let rpt = Self::ledger_activity(
                    pool,
                    ctx,
                    org_id,
                    LedgerActivityQuery {
                        from_date: query.from_date,
                        to_date: query.to_date,
                        account_type: None,
                        search: None,
                        include_zero_activity: Some(false),
                        reporting_currency: query.reporting_currency,
                    },
                )
                .await?;
                let mut rows: Vec<Vec<String>> = rpt
                    .accounts
                    .iter()
                    .map(|a| {
                        vec![
                            format!("{} {}", a.code, a.name),
                            a.account_type.clone(),
                            a.transaction_count.to_string(),
                            a.opening_balance.to_string(),
                            a.debit_total.to_string(),
                            a.credit_total.to_string(),
                            a.net_change.to_string(),
                            a.closing_balance.to_string(),
                        ]
                    })
                    .collect();
                rows.push(vec![
                    "Total Posted Period Activity".to_string(),
                    "".to_string(),
                    rpt.total_transaction_count.to_string(),
                    "".to_string(),
                    rpt.total_debits.to_string(),
                    rpt.total_credits.to_string(),
                    "".to_string(),
                    "".to_string(),
                ]);
                let table = ExportTable {
                    title: "Per-Ledger Transaction Summary".to_string(),
                    organization_label: rpt.organization_name.clone(),
                    period_label: format!("{} to {}", rpt.from_date, rpt.to_date),
                    currency_code: rpt.currency_code.clone(),
                    generated_at: generated_at.clone(),
                    headers: vec![
                        "Ledger Account".to_string(),
                        "Type".to_string(),
                        "Transactions".to_string(),
                        "Opening".to_string(),
                        "Debits".to_string(),
                        "Credits".to_string(),
                        "Net Change".to_string(),
                        "Closing".to_string(),
                    ],
                    rows,
                };
                (table, serde_json::to_vec_pretty(&rpt).unwrap_or_default())
            }
            _ => {
                return Err(AppError::Validation(
                    "Unsupported report type. Choose profit_and_loss, balance_sheet, cash_flow, trial_balance, ledger_summary, ar_aging, or ap_aging"
                        .to_string(),
                ))
            }
        };

        let (ext, content_type, bytes) = match fmt.as_str() {
            "csv" => ("csv", "text/csv; charset=utf-8", render_csv(&table)),
            "xlsx" => (
                "xlsx",
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                render_xlsx(&table),
            ),
            "pdf" => ("pdf", "application/pdf", render_pdf(&table)),
            "json" => ("json", "application/json", json_bytes),
            _ => unreachable!(),
        };

        Ok(ExportedFile {
            filename: format!("{}.{}", report_key, ext),
            content_type,
            bytes,
        })
    }

    /// Generates a 30 / 90 / 180-Day Cash Flow Runway Forecast combining current liquid cash
    /// with open AR due dates, open AP due dates, and scheduled active recurring templates.
    pub async fn cash_flow_forecast(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        query: CashFlowForecastQuery,
    ) -> Result<CashFlowForecastReport, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "report:read").await?;
        let as_of = query.as_of_date.unwrap_or_else(|| Utc::now().date_naive());
        let (org_name, fn_ccy, _rate, dp) =
            org_info_and_rate(pool, ctx.tenant_id, org_id, None, as_of).await?;

        let current_cash: Decimal = sqlx::query_scalar(
            r#"
            SELECT COALESCE(SUM(
                coa.opening_balance + COALESCE(gl.dr, 0) - COALESCE(gl.cr, 0)
            ), 0)
            FROM chart_of_accounts coa
            LEFT JOIN (
                SELECT jl.account_id, SUM(jl.functional_debit) AS dr, SUM(jl.functional_credit) AS cr
                FROM journal_lines jl
                JOIN journal_entries je ON je.id = jl.journal_entry_id
                WHERE je.tenant_id = $1 AND je.organization_id = $2
                  AND je.status = 'posted' AND je.posting_date <= $3
                GROUP BY jl.account_id
            ) gl ON gl.account_id = coa.id
            WHERE coa.tenant_id = $1 AND coa.organization_id = $2
              AND coa.is_active = TRUE AND coa.account_type = 'assets'
              AND (coa.code LIKE '10%' OR LOWER(coa.name) LIKE '%cash%' OR LOWER(coa.name) LIKE '%bank%')
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(as_of)
        .fetch_one(pool)
        .await?;

        let open_ar: Vec<ForecastDocRow> = sqlx::query_as(
            r#"
            SELECT due_date, ((total_amount - amount_paid) * exchange_rate) AS open_functional
            FROM invoices
            WHERE tenant_id = $1 AND organization_id = $2
              AND status IN ('approved', 'sent', 'partially_paid')
              AND total_amount > amount_paid
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        let open_ap: Vec<ForecastDocRow> = sqlx::query_as(
            r#"
            SELECT due_date, ((total_amount - amount_paid) * exchange_rate) AS open_functional
            FROM bills
            WHERE tenant_id = $1 AND organization_id = $2
              AND status IN ('approved', 'partially_paid')
              AND total_amount > amount_paid
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        let recurring: Vec<ForecastRecurringRow> = sqlx::query_as(
            r#"
            SELECT template_type, frequency, next_run_date, end_date, lines_json
            FROM recurring_templates
            WHERE tenant_id = $1 AND organization_id = $2 AND is_active = TRUE
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        let max_horizon = as_of + Duration::days(180);
        let mut rec_inflows: Vec<(NaiveDate, Decimal)> = Vec::new();
        let mut rec_outflows: Vec<(NaiveDate, Decimal)> = Vec::new();

        for r in &recurring {
            let lines: Vec<crate::modules::recurring::model::RecurringTemplateLine> =
                serde_json::from_value(r.lines_json.clone()).unwrap_or_default();
            let tpl_total: Decimal = lines
                .iter()
                .map(|l| {
                    let sub = l.quantity * l.unit_price;
                    sub + (sub * l.tax_rate / Decimal::from(100))
                })
                .sum();
            if tpl_total <= Decimal::ZERO {
                continue;
            }
            let mut cursor = r.next_run_date;
            let mut safety = 0;
            while cursor <= max_horizon && safety < 40 {
                safety += 1;
                if r.end_date.map(|ed| cursor > ed).unwrap_or(false) {
                    break;
                }
                if cursor >= as_of {
                    if r.template_type == "invoice" {
                        rec_inflows.push((cursor, tpl_total));
                    } else {
                        rec_outflows.push((cursor, tpl_total));
                    }
                }
                let Ok(next_d) = advance_schedule_date(cursor, &r.frequency) else {
                    break;
                };
                if next_d <= cursor {
                    break;
                }
                cursor = next_d;
            }
        }

        let current_rounded = current_cash.round_dp(dp);
        let horizons = [30i64, 90, 180]
            .into_iter()
            .map(|days| {
                let end_d = as_of + Duration::days(days);
                let ar_sum: Decimal = open_ar
                    .iter()
                    .filter(|d| d.due_date <= end_d)
                    .map(|d| d.open_functional)
                    .sum();
                let ap_sum: Decimal = open_ap
                    .iter()
                    .filter(|d| d.due_date <= end_d)
                    .map(|d| d.open_functional)
                    .sum();
                let rec_in: Decimal = rec_inflows
                    .iter()
                    .filter(|(d, _)| *d <= end_d)
                    .map(|(_, a)| *a)
                    .sum();
                let rec_out: Decimal = rec_outflows
                    .iter()
                    .filter(|(d, _)| *d <= end_d)
                    .map(|(_, a)| *a)
                    .sum();

                let total_in = (ar_sum + rec_in).round_dp(dp);
                let total_out = (ap_sum + rec_out).round_dp(dp);
                let net = total_in - total_out;
                CashFlowForecastHorizon {
                    horizon_days: days,
                    label: format!("Next {} Days", days),
                    end_date: end_d,
                    expected_ar_inflows: ar_sum.round_dp(dp),
                    expected_recurring_inflows: rec_in.round_dp(dp),
                    expected_ap_outflows: ap_sum.round_dp(dp),
                    expected_recurring_outflows: rec_out.round_dp(dp),
                    total_inflows: total_in,
                    total_outflows: total_out,
                    net_cash_flow: net,
                    projected_ending_cash: current_rounded + net,
                }
            })
            .collect();

        Ok(CashFlowForecastReport {
            organization_id: org_id,
            organization_name: org_name,
            currency_code: fn_ccy,
            as_of_date: as_of,
            current_cash_balance: current_rounded,
            horizons,
        })
    }

    /// Dimensional P&L summary grouped by Reporting Tag / Cost Center value.
    pub async fn tag_pnl_summary(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        query: TagPnlSummaryQuery,
    ) -> Result<Vec<TagPnlSummaryRow>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "report:read").await?;
        let today = Utc::now().date_naive();
        let from_date = query
            .from_date
            .unwrap_or_else(|| NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap());
        let to_date = query.to_date.unwrap_or(today);

        let rows = sqlx::query_as::<_, TagPnlSummaryRow>(
            r#"
            SELECT rt.id AS tag_id,
                   rt.name AS tag_name,
                   rtv.id AS tag_value_id,
                   rtv.code,
                   rtv.label,
                   COALESCE(SUM(CASE
                       WHEN coa.account_type IN ('revenue', 'other_income') AND je.id IS NOT NULL
                       THEN (jl.functional_credit - jl.functional_debit)
                       ELSE 0 END), 0) AS revenue,
                   COALESCE(SUM(CASE
                       WHEN coa.account_type IN ('cost_of_goods_sold', 'expenses', 'other_expenses') AND je.id IS NOT NULL
                       THEN (jl.functional_debit - jl.functional_credit)
                       ELSE 0 END), 0) AS expenses,
                   COALESCE(SUM(CASE
                       WHEN coa.account_type IN ('revenue', 'other_income') AND je.id IS NOT NULL
                       THEN (jl.functional_credit - jl.functional_debit)
                       WHEN coa.account_type IN ('cost_of_goods_sold', 'expenses', 'other_expenses') AND je.id IS NOT NULL
                       THEN -(jl.functional_debit - jl.functional_credit)
                       ELSE 0 END), 0) AS net_profit
            FROM reporting_tag_values rtv
            JOIN reporting_tags rt ON rt.id = rtv.tag_id
            LEFT JOIN journal_line_tags jlt ON jlt.tag_value_id = rtv.id
            LEFT JOIN journal_lines jl ON jl.id = jlt.journal_line_id
            LEFT JOIN chart_of_accounts coa ON coa.id = jl.account_id
            LEFT JOIN journal_entries je ON je.id = jl.journal_entry_id
                 AND je.status IN ('posted', 'reversed')
                 AND je.posting_date >= $3 AND je.posting_date <= $4
            WHERE rt.tenant_id = $1 AND rt.organization_id = $2
              AND rtv.is_active = TRUE
              AND ($5::uuid IS NULL OR rt.id = $5)
            GROUP BY rt.id, rt.name, rtv.id, rtv.code, rtv.label
            ORDER BY rt.name ASC, rtv.code ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(from_date)
        .bind(to_date)
        .bind(query.tag_id)
        .fetch_all(pool)
        .await?;

        Ok(rows)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn compute_ledger_balances(
    normal_balance: &str,
    base_opening: Decimal,
    prior_debit: Decimal,
    prior_credit: Decimal,
    period_debit: Decimal,
    period_credit: Decimal,
    fx_rate: Decimal,
    dp: u32,
) -> (Decimal, Decimal, Decimal, Decimal, Decimal) {
    let raw_prior_net = if normal_balance == "debit" {
        base_opening + prior_debit - prior_credit
    } else {
        base_opening + prior_credit - prior_debit
    };
    let raw_period_net = if normal_balance == "debit" {
        period_debit - period_credit
    } else {
        period_credit - period_debit
    };
    let open = (raw_prior_net * fx_rate).round_dp(dp);
    let dr = (period_debit * fx_rate).round_dp(dp);
    let cr = (period_credit * fx_rate).round_dp(dp);
    let net_chg = (raw_period_net * fx_rate).round_dp(dp);
    let close = open + net_chg;
    (open, dr, cr, net_chg, close)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_per_ledger_opening_movement_and_closing_balances() {
        // Debit-normal asset account: base_opening=100, prior_dr=500, prior_cr=200 => opening=400
        // period_dr=1200, period_cr=300 => net_change=900, closing=1300
        let (open, dr, cr, chg, close) = compute_ledger_balances(
            "debit",
            Decimal::new(100, 0),
            Decimal::new(500, 0),
            Decimal::new(200, 0),
            Decimal::new(1200, 0),
            Decimal::new(300, 0),
            Decimal::ONE,
            2,
        );
        assert_eq!(open, Decimal::new(40000, 2));
        assert_eq!(dr, Decimal::new(120000, 2));
        assert_eq!(cr, Decimal::new(30000, 2));
        assert_eq!(chg, Decimal::new(90000, 2));
        assert_eq!(close, Decimal::new(130000, 2));
    }
}
