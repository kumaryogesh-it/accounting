use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct GeneralLedgerEntry {
    pub line_id: Uuid,
    pub journal_entry_id: Uuid,
    pub journal_number: String,
    pub posting_date: NaiveDate,
    pub transaction_date: NaiveDate,
    pub account_id: Uuid,
    pub account_code: String,
    pub account_name: String,
    pub account_type: String,
    pub journal_description: String,
    pub line_description: String,
    pub currency_code: String,
    #[schema(value_type = String)]
    pub functional_debit: Decimal,
    #[schema(value_type = String)]
    pub functional_credit: Decimal,
    pub journal_status: String,
    pub posted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct LedgerFilter {
    pub account_id: Option<Uuid>,
    pub from_date: Option<NaiveDate>,
    pub to_date: Option<NaiveDate>,
    pub search: Option<String>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct TrialBalanceQuery {
    pub as_of_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TrialBalanceLine {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub normal_balance: String,
    #[schema(value_type = String)]
    pub debit_total: Decimal,
    #[schema(value_type = String)]
    pub credit_total: Decimal,
    #[schema(value_type = String)]
    pub ending_debit: Decimal,
    #[schema(value_type = String)]
    pub ending_credit: Decimal,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TrialBalanceReport {
    pub organization_id: Uuid,
    pub as_of_date: Option<NaiveDate>,
    pub lines: Vec<TrialBalanceLine>,
    #[schema(value_type = String)]
    pub total_debits: Decimal,
    #[schema(value_type = String)]
    pub total_credits: Decimal,
    #[schema(value_type = String)]
    pub total_ending_debits: Decimal,
    #[schema(value_type = String)]
    pub total_ending_credits: Decimal,
    pub is_balanced: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AccountingSummary {
    pub organization_id: Uuid,
    pub currency_code: String,
    #[schema(value_type = String)]
    pub total_assets: Decimal,
    #[schema(value_type = String)]
    pub total_liabilities: Decimal,
    #[schema(value_type = String)]
    pub total_equity: Decimal,
    #[schema(value_type = String)]
    pub total_revenue: Decimal,
    #[schema(value_type = String)]
    pub total_expenses: Decimal,
    #[schema(value_type = String)]
    pub net_profit: Decimal,
    pub posted_journal_count: i64,
    pub draft_journal_count: i64,
    pub trial_balance_balanced: bool,
}
