use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

// =============================================================================
// Workflow Automation & Scheduled Reports
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct WorkflowRule {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub trigger_event: String,
    pub threshold_amount: Option<Decimal>,
    pub overdue_days: Option<i32>,
    pub action_type: String,
    pub webhook_url: Option<String>,
    pub is_active: bool,
    pub execution_count: i32,
    pub last_executed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct WorkflowExecution {
    pub id: Uuid,
    pub rule_id: Uuid,
    pub status: String,
    pub matched_count: i32,
    pub summary: String,
    pub details_json: serde_json::Value,
    pub executed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateWorkflowRuleRequest {
    pub name: String,
    pub trigger_event: String,
    pub threshold_amount: Option<Decimal>,
    pub overdue_days: Option<i32>,
    pub action_type: String,
    pub webhook_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ScheduledReport {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub report_type: String,
    pub format: String,
    pub frequency: String,
    pub recipient_email: String,
    pub next_run_date: NaiveDate,
    pub is_active: bool,
    pub last_sent_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateScheduledReportRequest {
    pub name: String,
    pub report_type: String,
    pub format: Option<String>,
    pub frequency: String,
    pub recipient_email: String,
    pub next_run_date: NaiveDate,
}

// =============================================================================
// Customer & Vendor Portals
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct PortalTokenRecord {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub portal_type: String,
    pub customer_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
    pub party_name: String,
    pub label: String,
    pub expires_at: DateTime<Utc>,
    pub is_revoked: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CreatePortalTokenResponse {
    pub record: PortalTokenRecord,
    pub portal_token: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreatePortalTokenRequest {
    pub portal_type: String,
    pub customer_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
    pub label: Option<String>,
    pub expires_in_days: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct PortalComment {
    pub id: Uuid,
    pub author_type: String,
    pub author_name: String,
    pub resource_type: String,
    pub resource_id: Uuid,
    pub comment: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PortalWorkspace {
    pub portal_type: String,
    pub organization_id: Uuid,
    pub organization_name: String,
    pub party_id: Uuid,
    pub party_name: String,
    pub summary_items: serde_json::Value,
    pub comments: Vec<PortalComment>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PortalCommentRequest {
    pub resource_type: String,
    pub resource_id: Uuid,
    pub comment: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PortalPayInvoiceRequest {
    pub invoice_id: Uuid,
    pub amount: Decimal,
    pub payment_method: Option<String>,
    pub reference: Option<String>,
}

// =============================================================================
// India Compliance Pack: TDS, GSTR-2B, e-Invoice & e-Way Bill
// =============================================================================

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TdsSectionSpec {
    pub section_code: &'static str,
    pub title: &'static str,
    pub default_rate: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct TdsDeduction {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub deduction_number: String,
    pub section_code: String,
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub bill_id: Option<Uuid>,
    pub deduction_date: NaiveDate,
    pub gross_amount: Decimal,
    pub tds_rate: Decimal,
    pub tds_amount: Decimal,
    pub net_payable: Decimal,
    pub challan_number: Option<String>,
    pub status: String,
    pub journal_entry_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct DeductTdsRequest {
    pub section_code: String,
    pub supplier_id: Uuid,
    pub bill_id: Option<Uuid>,
    pub deduction_date: NaiveDate,
    pub gross_amount: Decimal,
    pub tds_rate: Decimal,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct DepositTdsRequest {
    pub challan_number: String,
    pub deposit_date: NaiveDate,
    pub cash_account_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct Gstr2bInputEntry {
    pub supplier_gstin: String,
    pub supplier_name: String,
    pub invoice_number: String,
    pub invoice_date: NaiveDate,
    pub taxable_value: Decimal,
    pub tax_amount: Decimal,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ReconcileGstr2bRequest {
    pub return_period: String,
    pub entries: Vec<Gstr2bInputEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Gstr2bReconciliation {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub return_period: String,
    pub total_entries: i32,
    pub matched_count: i32,
    pub mismatch_count: i32,
    pub missing_in_books_count: i32,
    pub eligible_itc_total: Decimal,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Gstr2bEntryView {
    pub id: Uuid,
    pub supplier_gstin: String,
    pub supplier_name: String,
    pub invoice_number: String,
    pub invoice_date: NaiveDate,
    pub taxable_value: Decimal,
    pub tax_amount: Decimal,
    pub matched_bill_id: Option<Uuid>,
    pub match_status: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Gstr2bReconciliationDetail {
    pub summary: Gstr2bReconciliation,
    pub entries: Vec<Gstr2bEntryView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct IndiaEInvoiceRecord {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub document_type: String,
    pub invoice_id: Option<Uuid>,
    pub challan_id: Option<Uuid>,
    pub irn: Option<String>,
    pub ack_number: Option<String>,
    pub ack_date: Option<DateTime<Utc>>,
    pub eway_bill_number: Option<String>,
    pub signed_qr_payload: Option<String>,
    pub payload_json: serde_json::Value,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct GenerateIndiaComplianceDocRequest {
    pub document_type: String, // einvoice | eway_bill
    pub invoice_id: Option<Uuid>,
    pub challan_id: Option<Uuid>,
    pub transporter_id: Option<String>,
    pub vehicle_number: Option<String>,
    pub distance_km: Option<i32>,
}
