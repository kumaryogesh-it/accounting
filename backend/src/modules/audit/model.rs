use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct AuditLog {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<Uuid>,
    pub previous_values: Option<Value>,
    pub new_values: Option<Value>,
    pub source_interface: String,
    pub mcp_client_name: Option<String>,
    pub mcp_token_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub request_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct AuditLogFilter {
    pub organization_id: Option<Uuid>,
    pub resource_type: Option<String>,
    pub action: Option<String>,
    pub source_interface: Option<String>,
    pub search: Option<String>,
}

pub struct AuditEvent<'a> {
    pub organization_id: Option<Uuid>,
    pub action: &'a str,
    pub resource_type: &'a str,
    pub resource_id: Option<Uuid>,
    pub previous_values: Option<Value>,
    pub new_values: Option<Value>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AuditControlCheck {
    pub check_code: String,
    pub title: String,
    pub category: String,
    pub status: String, // passed | warning | failed
    pub summary: String,
    pub issue_count: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AuditFinding {
    pub finding_key: String,
    pub category: String,
    pub severity: String, // critical | high | medium | low | info
    pub title: String,
    pub description: String,
    pub recommendation: String,
    pub resource_type: Option<String>,
    pub resource_id: Option<Uuid>,
    pub reference: Option<String>,
    #[schema(value_type = Option<String>)]
    pub amount: Option<Decimal>,
    pub currency_code: Option<String>,
    pub event_date: Option<NaiveDate>,
    pub workpaper_status: String,
    pub auditor_notes: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct AuditWorkpaper {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub finding_key: String,
    pub category: String,
    pub severity: String,
    pub status: String,
    pub title: String,
    pub resource_type: Option<String>,
    pub resource_id: Option<Uuid>,
    pub auditor_notes: String,
    pub reviewed_by: Option<Uuid>,
    pub reviewed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct UpsertWorkpaperRequest {
    pub finding_key: String,
    pub category: String,
    pub severity: String,
    pub status: String, // open | in_review | cleared | flagged | resolved
    pub title: String,
    pub resource_type: Option<String>,
    pub resource_id: Option<Uuid>,
    pub auditor_notes: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AuditWorkbenchReport {
    pub organization_id: Uuid,
    pub organization_name: String,
    pub currency_code: String,
    pub health_score: i32,
    pub controls_passed: usize,
    pub total_controls: usize,
    pub open_findings_count: usize,
    pub cleared_findings_count: usize,
    pub mcp_assisted_events_count: i64,
    pub generated_at: DateTime<Utc>,
    pub control_checks: Vec<AuditControlCheck>,
    pub findings: Vec<AuditFinding>,
    pub workpapers: Vec<AuditWorkpaper>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct TraceProvenanceQuery {
    pub resource_type: String,
    pub resource_id: Uuid,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ProvenanceJournalSummary {
    pub journal_id: Uuid,
    pub journal_number: String,
    pub posting_date: NaiveDate,
    pub status: String,
    pub description: String,
    #[schema(value_type = String)]
    pub total_debit: Decimal,
    #[schema(value_type = String)]
    pub total_credit: Decimal,
    pub is_balanced: bool,
    pub line_count: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AuditProvenanceChain {
    pub organization_id: Uuid,
    pub resource_type: String,
    pub resource_id: Uuid,
    pub document_number: Option<String>,
    pub document_status: Option<String>,
    #[schema(value_type = Option<String>)]
    pub document_amount: Option<Decimal>,
    pub journal: Option<ProvenanceJournalSummary>,
    pub audit_events: Vec<AuditLog>,
    pub workpapers: Vec<AuditWorkpaper>,
}
