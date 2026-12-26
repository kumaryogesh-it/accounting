use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct BankAccount {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub account_name: String,
    pub account_code: String,
    pub bank_name: String,
    pub account_number_last4: String,
    pub currency_code: String,
    pub gl_account_id: Uuid,
    pub gl_account_code: String,
    pub gl_account_name: String,
    pub opening_balance: Decimal,
    pub is_active: bool,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct CreateBankAccountRequest {
    #[validate(length(min = 2, max = 255))]
    pub account_name: String,
    #[validate(length(min = 2, max = 64))]
    pub account_code: String,
    #[validate(length(min = 2, max = 255))]
    pub bank_name: String,
    pub account_number_last4: Option<String>,
    pub currency_code: Option<String>,
    pub gl_account_id: Option<Uuid>,
    pub opening_balance: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct BankTransaction {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub bank_account_id: Uuid,
    pub transaction_date: NaiveDate,
    pub description: String,
    pub reference: Option<String>,
    pub amount: Decimal,
    pub currency_code: String,
    pub external_id: Option<String>,
    pub status: String,
    pub matched_amount: Decimal,
    pub reconciliation_id: Option<Uuid>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct BankTransactionFilter {
    pub status: Option<String>,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct BankTransactionInput {
    pub transaction_date: NaiveDate,
    pub description: String,
    pub amount: Decimal,
    pub reference: Option<String>,
    pub external_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ImportBankTransactionsRequest {
    pub transactions: Option<Vec<BankTransactionInput>>,
    pub csv_content: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BankTransactionImportResult {
    pub imported_count: usize,
    pub duplicate_skipped_count: usize,
    pub transactions: Vec<BankTransaction>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct BankReconciliation {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub bank_account_id: Uuid,
    pub statement_start_date: NaiveDate,
    pub statement_end_date: NaiveDate,
    pub opening_balance: Decimal,
    pub statement_ending_balance: Decimal,
    pub cleared_balance: Decimal,
    pub difference: Decimal,
    pub status: String,
    pub notes: String,
    pub started_by: Option<Uuid>,
    pub completed_by: Option<Uuid>,
    pub completed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct BankReconciliationMatchView {
    pub id: Uuid,
    pub reconciliation_id: Uuid,
    pub bank_transaction_id: Uuid,
    pub bank_transaction_date: NaiveDate,
    pub bank_description: String,
    pub bank_amount: Decimal,
    pub journal_line_id: Uuid,
    pub journal_entry_id: Uuid,
    pub journal_number: String,
    pub posting_date: NaiveDate,
    pub journal_description: String,
    pub matched_amount: Decimal,
    pub match_type: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct UnreconciledGlLine {
    pub journal_line_id: Uuid,
    pub journal_entry_id: Uuid,
    pub journal_number: String,
    pub posting_date: NaiveDate,
    pub description: String,
    pub reference_number: Option<String>,
    pub signed_amount: Decimal,
    pub already_matched_amount: Decimal,
    pub remaining_amount: Decimal,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ReconciliationDetail {
    #[serde(flatten)]
    pub reconciliation: BankReconciliation,
    pub bank_account: BankAccount,
    pub matches: Vec<BankReconciliationMatchView>,
    pub unmatched_bank_transactions: Vec<BankTransaction>,
    pub unreconciled_gl_lines: Vec<UnreconciledGlLine>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct StartReconciliationRequest {
    pub bank_account_id: Uuid,
    pub statement_start_date: NaiveDate,
    pub statement_end_date: NaiveDate,
    pub statement_ending_balance: Decimal,
    pub opening_balance: Option<Decimal>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct MatchReconciliationRequest {
    pub bank_transaction_id: Uuid,
    pub journal_line_id: Uuid,
    pub amount: Option<Decimal>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct RecordBankAdjustmentRequest {
    pub bank_transaction_id: Option<Uuid>,
    pub adjustment_date: NaiveDate,
    /// Negative for bank fee/withdrawal, positive for interest/deposit.
    pub amount: Decimal,
    pub offset_account_id: Uuid,
    pub description: String,
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct ReconciliationFilter {
    pub bank_account_id: Option<Uuid>,
}
