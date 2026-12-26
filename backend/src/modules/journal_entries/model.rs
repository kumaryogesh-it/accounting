use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct JournalEntry {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub journal_number: String,
    pub transaction_date: NaiveDate,
    pub posting_date: NaiveDate,
    pub period_id: Uuid,
    pub currency_code: String,
    #[schema(value_type = String)]
    pub exchange_rate: Decimal,
    pub exchange_rate_date: Option<NaiveDate>,
    pub exchange_rate_source: String,
    pub reference_number: Option<String>,
    pub description: String,
    pub source_type: String,
    pub source_id: Option<Uuid>,
    pub reversed_journal_id: Option<Uuid>,
    pub reversed_by_journal_id: Option<Uuid>,
    pub status: String,
    #[schema(value_type = String)]
    pub total_debit: Decimal,
    #[schema(value_type = String)]
    pub total_credit: Decimal,
    pub created_by: Option<Uuid>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub posted_by: Option<Uuid>,
    pub posted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct JournalLine {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub journal_entry_id: Uuid,
    pub line_number: i32,
    pub account_id: Uuid,
    pub account_code: String,
    pub account_name: String,
    pub description: String,
    pub currency_code: String,
    #[schema(value_type = String)]
    pub debit_amount: Decimal,
    #[schema(value_type = String)]
    pub credit_amount: Decimal,
    #[schema(value_type = String)]
    pub functional_debit: Decimal,
    #[schema(value_type = String)]
    pub functional_credit: Decimal,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct JournalEntryDetail {
    #[serde(flatten)]
    pub entry: JournalEntry,
    pub lines: Vec<JournalLine>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct JournalFilter {
    pub status: Option<String>,
    pub period_id: Option<Uuid>,
    pub search: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct JournalLineInput {
    pub account_id: Uuid,
    pub description: Option<String>,
    #[schema(value_type = String)]
    pub debit_amount: Decimal,
    #[schema(value_type = String)]
    pub credit_amount: Decimal,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct CreateJournalRequest {
    pub transaction_date: NaiveDate,
    pub posting_date: Option<NaiveDate>,
    pub period_id: Option<Uuid>,
    #[validate(length(equal = 3))]
    pub currency_code: Option<String>,
    #[schema(value_type = Option<String>)]
    pub exchange_rate: Option<Decimal>,
    pub reference_number: Option<String>,
    #[validate(length(min = 2, max = 1000))]
    pub description: String,
    pub lines: Vec<JournalLineInput>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct UpdateJournalRequest {
    pub transaction_date: Option<NaiveDate>,
    pub posting_date: Option<NaiveDate>,
    pub period_id: Option<Uuid>,
    pub reference_number: Option<String>,
    #[validate(length(min = 2, max = 1000))]
    pub description: Option<String>,
    pub lines: Option<Vec<JournalLineInput>>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ReverseJournalRequest {
    pub reversal_date: Option<NaiveDate>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct JournalValidationResult {
    pub is_valid: bool,
    #[schema(value_type = String)]
    pub total_debit: Decimal,
    #[schema(value_type = String)]
    pub total_credit: Decimal,
    pub line_count: usize,
    pub errors: Vec<String>,
}
