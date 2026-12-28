use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

// =============================================================================
// Reporting Tags / Cost Centers
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ReportingTag {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub description: String,
    pub is_mandatory: bool,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ReportingTagValue {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub tag_id: Uuid,
    pub code: String,
    pub label: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ReportingTagWithValues {
    pub tag: ReportingTag,
    pub values: Vec<ReportingTagValue>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateReportingTagRequest {
    pub name: String,
    pub description: Option<String>,
    pub is_mandatory: Option<bool>,
    #[serde(default)]
    pub initial_values: Vec<CreateTagValueInput>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateTagValueInput {
    pub code: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JournalLineTagAssignment {
    pub journal_line_id: Uuid,
    pub tag_value_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct AssignJournalTagsRequest {
    pub assignments: Vec<JournalLineTagAssignment>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct JournalLineTagView {
    pub journal_line_id: Uuid,
    pub tag_value_id: Uuid,
    pub tag_name: String,
    pub code: String,
    pub label: String,
}

// =============================================================================
// Module Transaction Locks
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ModuleLock {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub module_name: String,
    pub lock_before_date: NaiveDate,
    pub reason: String,
    pub is_locked: bool,
    pub locked_by: Option<Uuid>,
    pub locked_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct SetModuleLockRequest {
    pub module_name: String,
    pub lock_before_date: NaiveDate,
    pub is_locked: bool,
    pub reason: Option<String>,
}

// =============================================================================
// Bulk Account Reclassification
// =============================================================================

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct BulkRecategorizeRequest {
    pub from_account_id: Uuid,
    pub to_account_id: Uuid,
    pub posting_date: NaiveDate,
    pub amount: Decimal,
    pub description: Option<String>,
    pub reference_number: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BulkRecategorizeResult {
    pub journal_entry_id: Uuid,
    pub journal_number: String,
    pub amount: Decimal,
    pub from_account_id: Uuid,
    pub to_account_id: Uuid,
}

// =============================================================================
// CSV Bulk Onboarding Importer
// =============================================================================

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CsvImportRequest {
    pub entity_type: String,
    pub csv_content: String,
    pub posting_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ImportPreviewRow {
    pub row_number: usize,
    pub key: String,
    pub label: String,
    pub status: String, // ready | duplicate | invalid
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ImportPreviewResult {
    pub entity_type: String,
    pub total_rows: usize,
    pub ready_count: usize,
    pub duplicate_count: usize,
    pub invalid_count: usize,
    pub rows: Vec<ImportPreviewRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ImportJobResult {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub entity_type: String,
    pub total_rows: i32,
    pub imported_rows: i32,
    pub skipped_rows: i32,
    pub status: String,
    pub errors_json: serde_json::Value,
    pub created_at: DateTime<Utc>,
}
