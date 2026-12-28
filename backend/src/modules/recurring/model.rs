use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RecurringTemplateLine {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    #[serde(default)]
    pub tax_rate: Decimal,
    pub tax_code_id: Option<Uuid>,
    pub account_id: Uuid,
    pub inventory_item_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct RecurringTemplate {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub template_type: String,
    pub customer_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
    pub party_name: String,
    pub frequency: String,
    pub start_date: NaiveDate,
    pub next_run_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub auto_approve: bool,
    pub currency_code: Option<String>,
    pub notes: String,
    pub lines_json: serde_json::Value,
    pub is_active: bool,
    pub runs_count: i32,
    pub last_run_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateRecurringTemplateRequest {
    pub name: String,
    pub template_type: String,
    pub customer_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
    pub frequency: String,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub auto_approve: Option<bool>,
    pub currency_code: Option<String>,
    pub notes: Option<String>,
    pub lines: Vec<RecurringTemplateLine>,
}

#[derive(Debug, Clone, Deserialize, Default, ToSchema)]
pub struct RunDueTemplatesRequest {
    pub as_of_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RecurringGeneratedDoc {
    pub template_id: Uuid,
    pub template_name: String,
    pub document_type: String,
    pub document_id: Uuid,
    pub document_number: String,
    pub status: String,
    pub total_amount: Decimal,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RunDueTemplatesResult {
    pub as_of_date: NaiveDate,
    pub generated_count: usize,
    pub generated: Vec<RecurringGeneratedDoc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RecurringJournalLineInput {
    pub account_id: Uuid,
    pub description: Option<String>,
    #[serde(default)]
    pub debit_amount: Decimal,
    #[serde(default)]
    pub credit_amount: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct RecurringJournal {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub frequency: String,
    pub start_date: NaiveDate,
    pub next_run_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub auto_post: bool,
    pub currency_code: Option<String>,
    pub reference_prefix: String,
    pub description: String,
    pub lines_json: serde_json::Value,
    pub is_active: bool,
    pub runs_count: i32,
    pub last_run_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateRecurringJournalRequest {
    pub name: String,
    pub frequency: String,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub auto_post: Option<bool>,
    pub currency_code: Option<String>,
    pub reference_prefix: Option<String>,
    pub description: String,
    pub lines: Vec<RecurringJournalLineInput>,
}
