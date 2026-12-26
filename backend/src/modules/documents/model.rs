use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct DocumentRecord {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub category: String,
    pub file_name: String,
    pub mime_type: String,
    pub file_size: i64,
    pub sha256_hash: String,
    pub storage_key: String,
    pub ocr_status: String,
    pub ocr_engine: Option<String>,
    pub extracted_text: Option<String>,
    pub confidence_score: Option<Decimal>,
    pub duplicate_bill_id: Option<Uuid>,
    pub linked_bill_id: Option<Uuid>,
    pub error_message: Option<String>,
    pub uploaded_by: Uuid,
    pub processed_at: Option<DateTime<Utc>>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExtractedLineItem {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    #[serde(default)]
    pub tax_rate: Decimal,
    pub line_total: Decimal,
    #[serde(default)]
    pub expense_account_id: Option<Uuid>,
    #[serde(default)]
    pub tax_code_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct DocumentExtraction {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub document_id: Uuid,
    pub matched_supplier_id: Option<Uuid>,
    pub supplier_name: Option<String>,
    pub supplier_tax_id: Option<String>,
    pub invoice_number: Option<String>,
    pub issue_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub subtotal: Option<Decimal>,
    pub tax_total: Option<Decimal>,
    pub total_amount: Option<Decimal>,
    pub line_items_json: serde_json::Value,
    pub field_confidences: serde_json::Value,
    pub validation_warnings: serde_json::Value,
    pub engine_version: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DocumentDetail {
    pub document: DocumentRecord,
    pub extraction: Option<DocumentExtraction>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct UploadDocumentRequest {
    pub file_name: String,
    pub mime_type: Option<String>,
    /// Base64-encoded file bytes (PDF, PNG, JPG, JPEG, WEBP, TIFF, TXT, CSV, JSON).
    pub content_base64: String,
    pub category: Option<String>,
    pub auto_process: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CorrectExtractionRequest {
    pub matched_supplier_id: Option<Uuid>,
    pub supplier_name: Option<String>,
    pub supplier_tax_id: Option<String>,
    pub invoice_number: Option<String>,
    pub issue_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub subtotal: Option<Decimal>,
    pub tax_total: Option<Decimal>,
    pub total_amount: Option<Decimal>,
    pub line_items: Option<Vec<ExtractedLineItem>>,
}

#[derive(Debug, Clone, Deserialize, Default, ToSchema)]
pub struct CreateBillFromDocumentRequest {
    pub supplier_id: Option<Uuid>,
    pub expense_account_id: Option<Uuid>,
    pub tax_code_id: Option<Uuid>,
    pub notes: Option<String>,
    pub auto_create_supplier: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct DocumentFilter {
    pub category: Option<String>,
    pub ocr_status: Option<String>,
}
