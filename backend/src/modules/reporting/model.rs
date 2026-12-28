use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct ProfitAndLossQuery {
    pub from_date: Option<NaiveDate>,
    pub to_date: Option<NaiveDate>,
    pub compare_from_date: Option<NaiveDate>,
    pub compare_to_date: Option<NaiveDate>,
    pub reporting_currency: Option<String>,
    pub tag_value_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct BalanceSheetQuery {
    pub as_of_date: Option<NaiveDate>,
    pub comparative_as_of_date: Option<NaiveDate>,
    pub reporting_currency: Option<String>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct CashFlowQuery {
    pub from_date: Option<NaiveDate>,
    pub to_date: Option<NaiveDate>,
    pub method: Option<String>,
    pub reporting_currency: Option<String>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct LedgerActivityQuery {
    pub from_date: Option<NaiveDate>,
    pub to_date: Option<NaiveDate>,
    pub account_type: Option<String>,
    pub search: Option<String>,
    pub include_zero_activity: Option<bool>,
    pub reporting_currency: Option<String>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct ExportReportQuery {
    pub report: String,
    pub format: String,
    pub from_date: Option<NaiveDate>,
    pub to_date: Option<NaiveDate>,
    pub as_of_date: Option<NaiveDate>,
    pub method: Option<String>,
    pub reporting_currency: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StatementAccountLine {
    pub account_id: Option<Uuid>,
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub reporting_classification: Option<String>,
    pub amount: Decimal,
    pub comparative_amount: Option<Decimal>,
    pub variance: Option<Decimal>,
    pub percentage_of_revenue: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ProfitAndLossReport {
    pub organization_id: Uuid,
    pub organization_name: String,
    pub currency_code: String,
    pub from_date: NaiveDate,
    pub to_date: NaiveDate,
    pub compare_from_date: Option<NaiveDate>,
    pub compare_to_date: Option<NaiveDate>,
    pub revenue_lines: Vec<StatementAccountLine>,
    pub cogs_lines: Vec<StatementAccountLine>,
    pub operating_expense_lines: Vec<StatementAccountLine>,
    pub other_income_lines: Vec<StatementAccountLine>,
    pub other_expense_lines: Vec<StatementAccountLine>,
    pub total_revenue: Decimal,
    pub total_cogs: Decimal,
    pub gross_profit: Decimal,
    pub gross_margin_percent: Option<Decimal>,
    pub total_operating_expenses: Decimal,
    pub operating_income: Decimal,
    pub total_other_income: Decimal,
    pub total_other_expenses: Decimal,
    pub net_profit: Decimal,
    pub comparative_net_profit: Option<Decimal>,
    pub net_margin_percent: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BalanceSheetReport {
    pub organization_id: Uuid,
    pub organization_name: String,
    pub currency_code: String,
    pub as_of_date: NaiveDate,
    pub comparative_as_of_date: Option<NaiveDate>,
    pub current_assets: Vec<StatementAccountLine>,
    pub non_current_assets: Vec<StatementAccountLine>,
    pub current_liabilities: Vec<StatementAccountLine>,
    pub non_current_liabilities: Vec<StatementAccountLine>,
    pub equity_lines: Vec<StatementAccountLine>,
    pub total_current_assets: Decimal,
    pub total_non_current_assets: Decimal,
    pub total_assets: Decimal,
    pub total_current_liabilities: Decimal,
    pub total_non_current_liabilities: Decimal,
    pub total_liabilities: Decimal,
    pub current_period_earnings: Decimal,
    pub total_equity: Decimal,
    pub total_liabilities_and_equity: Decimal,
    pub comparative_total_assets: Option<Decimal>,
    pub is_balanced: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CashFlowLine {
    pub label: String,
    pub account_code: Option<String>,
    pub amount: Decimal,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CashFlowReport {
    pub organization_id: Uuid,
    pub organization_name: String,
    pub currency_code: String,
    pub method: String,
    pub from_date: NaiveDate,
    pub to_date: NaiveDate,
    pub operating_activities: Vec<CashFlowLine>,
    pub investing_activities: Vec<CashFlowLine>,
    pub financing_activities: Vec<CashFlowLine>,
    pub net_cash_from_operating: Decimal,
    pub net_cash_from_investing: Decimal,
    pub net_cash_from_financing: Decimal,
    pub net_change_in_cash: Decimal,
    pub opening_cash_balance: Decimal,
    pub closing_cash_balance: Decimal,
    pub reconciles_to_cash: bool,
}

pub struct ExportedFile {
    pub filename: String,
    pub content_type: &'static str,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct LedgerActivityAccountRow {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub normal_balance: String,
    pub opening_balance: Decimal,
    pub transaction_count: i64,
    pub journal_line_count: i64,
    pub debit_total: Decimal,
    pub credit_total: Decimal,
    pub net_change: Decimal,
    pub closing_balance: Decimal,
    pub last_transaction_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct LedgerActivityReport {
    pub organization_id: Uuid,
    pub organization_name: String,
    pub currency_code: String,
    pub from_date: NaiveDate,
    pub to_date: NaiveDate,
    pub active_ledger_count: usize,
    pub total_transaction_count: i64,
    pub total_debits: Decimal,
    pub total_credits: Decimal,
    pub accounts: Vec<LedgerActivityAccountRow>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct CashFlowForecastQuery {
    pub as_of_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CashFlowForecastHorizon {
    pub horizon_days: i64,
    pub label: String,
    pub end_date: NaiveDate,
    pub expected_ar_inflows: Decimal,
    pub expected_recurring_inflows: Decimal,
    pub expected_ap_outflows: Decimal,
    pub expected_recurring_outflows: Decimal,
    pub total_inflows: Decimal,
    pub total_outflows: Decimal,
    pub net_cash_flow: Decimal,
    pub projected_ending_cash: Decimal,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CashFlowForecastReport {
    pub organization_id: Uuid,
    pub organization_name: String,
    pub currency_code: String,
    pub as_of_date: NaiveDate,
    pub current_cash_balance: Decimal,
    pub horizons: Vec<CashFlowForecastHorizon>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct TagPnlSummaryQuery {
    pub from_date: Option<NaiveDate>,
    pub to_date: Option<NaiveDate>,
    pub tag_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct TagPnlSummaryRow {
    pub tag_id: Uuid,
    pub tag_name: String,
    pub tag_value_id: Uuid,
    pub code: String,
    pub label: String,
    pub revenue: Decimal,
    pub expenses: Decimal,
    pub net_profit: Decimal,
}
