use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError, export::encode_base64};
use crate::config::AppConfig;
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::documents::{
    model::{
        CorrectExtractionRequest, CreateBillFromDocumentRequest, DocumentFilter,
        UploadDocumentRequest,
    },
    service::DocumentsService,
};

pub fn document_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        McpToolDefinition {
            name: "document_list",
            description: "List uploaded invoices, receipts, and financial documents with OCR status.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "category": { "type": "string" },
                    "ocr_status": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "document_get",
            description: "Retrieve an uploaded document's metadata, raw OCR text, and extracted accounting fields.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "document_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "document_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "document_download",
            description: "Download an uploaded document's original file bytes as Base64 along with file name and MIME type.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "document_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "document_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "document_upload",
            description: "Upload a base64-encoded supplier invoice or receipt (PDF, PNG, JPG, TXT, CSV, JSON) and optionally run OCR immediately.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "file_name", "content_base64"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "file_name": { "type": "string" },
                    "mime_type": { "type": "string" },
                    "content_base64": { "type": "string" },
                    "category": { "type": "string" },
                    "auto_process": { "type": "boolean", "default": true }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "document_ocr_process",
            description: "Run OCR text extraction and intelligent accounting field extraction on an uploaded document.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "document_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "document_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "document_extract_fields",
            description: "Update or correct extracted supplier, date, tax, total, or line-item fields on an OCR-processed document.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "document_id", "payload"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "document_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "document_create_bill",
            description: "Push an OCR-extracted document into Accounts Payable as a validated Draft Supplier Bill.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "document_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "document_id": { "type": "string", "format": "uuid" },
                    "supplier_id": { "type": "string", "format": "uuid" },
                    "expense_account_id": { "type": "string", "format": "uuid" },
                    "tax_code_id": { "type": "string", "format": "uuid" },
                    "notes": { "type": "string" },
                    "auto_create_supplier": { "type": "boolean", "default": true }
                },
                "additionalProperties": false
            }),
        },
    ]
}

fn parse<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, AppError> {
    serde_json::from_value(v).map_err(|e| AppError::Validation(format!("Invalid args: {}", e)))
}

#[derive(Deserialize)]
struct ListArgs {
    organization_id: Uuid,
    category: Option<String>,
    ocr_status: Option<String>,
}
#[derive(Deserialize)]
struct DocIdArg {
    organization_id: Uuid,
    document_id: Uuid,
}
#[derive(Deserialize)]
struct UploadArgs {
    organization_id: Uuid,
    file_name: String,
    mime_type: Option<String>,
    content_base64: String,
    category: Option<String>,
    auto_process: Option<bool>,
}
#[derive(Deserialize)]
struct CorrectArgs {
    organization_id: Uuid,
    document_id: Uuid,
    payload: CorrectExtractionRequest,
}
#[derive(Deserialize)]
struct PushBillArgs {
    organization_id: Uuid,
    document_id: Uuid,
    supplier_id: Option<Uuid>,
    expense_account_id: Option<Uuid>,
    tax_code_id: Option<Uuid>,
    notes: Option<String>,
    auto_create_supplier: Option<bool>,
}

fn load_config() -> Result<AppConfig, AppError> {
    AppConfig::from_env().map_err(|e| AppError::Internal(format!("Config error: {}", e)))
}

pub async fn call_document_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    tool_name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match tool_name {
        "document_list" => Some(
            async {
                let a: ListArgs = parse(arguments)?;
                let r = DocumentsService::list_documents(
                    pool,
                    ctx,
                    a.organization_id,
                    DocumentFilter {
                        category: a.category,
                        ocr_status: a.ocr_status,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "document_get" => Some(
            async {
                let a: DocIdArg = parse(arguments)?;
                let r = DocumentsService::get_document(pool, ctx, a.organization_id, a.document_id)
                    .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "document_download" => Some(
            async {
                let a: DocIdArg = parse(arguments)?;
                let cfg = load_config()?;
                let (file_name, mime_type, bytes) = DocumentsService::download_document(
                    pool,
                    &cfg,
                    ctx,
                    a.organization_id,
                    a.document_id,
                )
                .await?;
                Ok(json!({
                    "file_name": file_name,
                    "mime_type": mime_type,
                    "encoding": "base64",
                    "content_base64": encode_base64(&bytes)
                }))
            }
            .await,
        ),
        "document_upload" => Some(
            async {
                let a: UploadArgs = parse(arguments)?;
                let cfg = load_config()?;
                let r = DocumentsService::upload_document(
                    pool,
                    &cfg,
                    ctx,
                    a.organization_id,
                    UploadDocumentRequest {
                        file_name: a.file_name,
                        mime_type: a.mime_type,
                        content_base64: a.content_base64,
                        category: a.category,
                        auto_process: a.auto_process,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "document_ocr_process" => Some(
            async {
                let a: DocIdArg = parse(arguments)?;
                let cfg = load_config()?;
                let r = DocumentsService::process_ocr(
                    pool,
                    &cfg,
                    ctx,
                    a.organization_id,
                    a.document_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "document_extract_fields" => Some(
            async {
                let a: CorrectArgs = parse(arguments)?;
                let r = DocumentsService::correct_extraction(
                    pool,
                    ctx,
                    a.organization_id,
                    a.document_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "document_create_bill" => Some(
            async {
                let a: PushBillArgs = parse(arguments)?;
                let r = DocumentsService::create_bill_from_document(
                    pool,
                    ctx,
                    a.organization_id,
                    a.document_id,
                    CreateBillFromDocumentRequest {
                        supplier_id: a.supplier_id,
                        expense_account_id: a.expense_account_id,
                        tax_code_id: a.tax_code_id,
                        notes: a.notes,
                        auto_create_supplier: a.auto_create_supplier,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        _ => None,
    }
}
