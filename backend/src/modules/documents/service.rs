use std::path::{Path, PathBuf};

use base64::Engine as _;
use rust_decimal::Decimal;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError};
use crate::config::AppConfig;
use crate::modules::{
    accounts_payable::{
        model::{BillDetail, BillLineInput, CreateBillRequest, CreateSupplierRequest},
        service::AccountsPayableService,
    },
    audit::{model::AuditEvent, service::AuditService},
    rbac::service::RbacService,
};

use super::{
    extractor::extract_bill_fields,
    model::{
        CorrectExtractionRequest, CreateBillFromDocumentRequest, DocumentDetail,
        DocumentExtraction, DocumentFilter, DocumentRecord, ExtractedLineItem,
        UploadDocumentRequest,
    },
    ocr::run_ocr_on_bytes,
};

const MAX_UPLOAD_BYTES: usize = 15 * 1024 * 1024; // 15 MB

pub struct DocumentsService;

fn sanitize_file_name(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("document.bin");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "document.bin".to_string()
    } else {
        cleaned
    }
}

fn infer_mime_type(file_name: &str, explicit: Option<&str>) -> Result<String, AppError> {
    if let Some(m) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
        return Ok(m.to_ascii_lowercase());
    }
    let ext = Path::new(file_name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "tif" | "tiff" => "image/tiff",
        "heic" => "image/heic",
        "txt" | "md" => "text/plain",
        "csv" | "tsv" => "text/csv",
        "json" => "application/json",
        _ => {
            return Err(AppError::Validation(format!(
                "Unsupported document extension '{}'. Supported: pdf, png, jpg, jpeg, webp, tiff, txt, csv, json",
                ext
            )))
        }
    };
    Ok(mime.to_string())
}

fn validate_mime_allowed(mime: &str) -> Result<(), AppError> {
    let ok = matches!(
        mime,
        "application/pdf"
            | "image/png"
            | "image/jpeg"
            | "image/jpg"
            | "image/webp"
            | "image/tiff"
            | "image/heic"
            | "text/plain"
            | "text/csv"
            | "application/json"
    ) || mime.starts_with("text/");
    if !ok {
        return Err(AppError::Validation(format!(
            "Unsupported document MIME type '{}'",
            mime
        )));
    }
    Ok(())
}

impl DocumentsService {
    pub async fn list_documents(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: DocumentFilter,
    ) -> Result<Vec<DocumentRecord>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "document:read").await?;
        let rows = sqlx::query_as::<_, DocumentRecord>(
            r#"
            SELECT id, tenant_id, organization_id, category, file_name, mime_type, file_size,
                   sha256_hash, storage_key, ocr_status, ocr_engine, extracted_text,
                   confidence_score, duplicate_bill_id, linked_bill_id, error_message,
                   uploaded_by, processed_at, approved_by, approved_at, created_at, updated_at
            FROM documents
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::text IS NULL OR category = $3)
              AND ($4::text IS NULL OR ocr_status = $4)
            ORDER BY created_at DESC
            LIMIT 200
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.category)
        .bind(&filter.ocr_status)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_document(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        doc_id: Uuid,
    ) -> Result<DocumentDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "document:read").await?;
        Self::fetch_detail(pool, ctx.tenant_id, org_id, doc_id).await
    }

    pub async fn download_document(
        pool: &PgPool,
        config: &AppConfig,
        ctx: &AuthContext,
        org_id: Uuid,
        doc_id: Uuid,
    ) -> Result<(String, String, Vec<u8>), AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "document:read").await?;
        let doc = Self::fetch_record(pool, ctx.tenant_id, org_id, doc_id).await?;
        let full_path = Self::resolve_storage_path(&config.object_storage_dir, &doc.storage_key);
        let bytes = tokio::fs::read(&full_path).await.map_err(|_| {
            AppError::NotFound("Stored document payload missing from object storage".into())
        })?;
        Ok((doc.file_name, doc.mime_type, bytes))
    }

    pub async fn upload_document(
        pool: &PgPool,
        config: &AppConfig,
        ctx: &AuthContext,
        org_id: Uuid,
        req: UploadDocumentRequest,
    ) -> Result<DocumentDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "document:upload").await?;

        let raw_b64 = req
            .content_base64
            .trim()
            .split_once(',')
            .map(|(_, data)| data)
            .unwrap_or_else(|| req.content_base64.trim());
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(raw_b64)
            .map_err(|e| AppError::Validation(format!("Invalid base64 document payload: {}", e)))?;

        Self::store_uploaded_bytes(
            pool,
            config,
            ctx,
            org_id,
            &req.file_name,
            req.mime_type.as_deref(),
            req.category.as_deref(),
            bytes,
            req.auto_process.unwrap_or(true),
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn store_uploaded_bytes(
        pool: &PgPool,
        config: &AppConfig,
        ctx: &AuthContext,
        org_id: Uuid,
        file_name: &str,
        explicit_mime: Option<&str>,
        category_opt: Option<&str>,
        bytes: Vec<u8>,
        auto_process: bool,
    ) -> Result<DocumentDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "document:upload").await?;

        if bytes.is_empty() || bytes.len() > MAX_UPLOAD_BYTES {
            return Err(AppError::Validation(format!(
                "Document size must be between 1 byte and {} MB",
                MAX_UPLOAD_BYTES / (1024 * 1024)
            )));
        }

        let safe_name = sanitize_file_name(file_name);
        let mime_type = infer_mime_type(&safe_name, explicit_mime)?;
        validate_mime_allowed(&mime_type)?;

        let category = category_opt.unwrap_or("supplier_invoice").trim();
        if !matches!(
            category,
            "supplier_invoice"
                | "purchase_receipt"
                | "customer_invoice"
                | "credit_note"
                | "bank_statement"
                | "other"
        ) {
            return Err(AppError::Validation(format!(
                "Invalid document category '{}'",
                category
            )));
        }

        let doc_id = Uuid::new_v4();
        let sha256_hash = hex::encode(Sha256::digest(&bytes));
        let storage_key = format!("{}/{}/{}_{}", ctx.tenant_id, org_id, doc_id, safe_name);
        let full_path = PathBuf::from(&config.object_storage_dir).join(&storage_key);
        if let Some(parent) = full_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| AppError::Internal(format!("Storage directory error: {}", e)))?;
        }
        tokio::fs::write(&full_path, &bytes)
            .await
            .map_err(|e| AppError::Internal(format!("Failed writing document object: {}", e)))?;

        let mut tx = pool.begin().await?;
        sqlx::query(
            r#"
            INSERT INTO documents (
                id, tenant_id, organization_id, category, file_name, mime_type,
                file_size, sha256_hash, storage_key, ocr_status, uploaded_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'uploaded', $10)
            "#,
        )
        .bind(doc_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(category)
        .bind(&safe_name)
        .bind(&mime_type)
        .bind(bytes.len() as i64)
        .bind(&sha256_hash)
        .bind(&storage_key)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "document.uploaded",
                resource_type: "document",
                resource_id: Some(doc_id),
                previous_values: None,
                new_values: Some(json!({
                    "file_name": safe_name,
                    "mime_type": mime_type,
                    "file_size": bytes.len(),
                    "category": category
                })),
            },
        )
        .await?;

        tx.commit().await?;

        if auto_process {
            Self::process_ocr(pool, config, ctx, org_id, doc_id).await
        } else {
            Self::fetch_detail(pool, ctx.tenant_id, org_id, doc_id).await
        }
    }

    /// Runs OCR reader + AI/rule field extractor + supplier & duplicate matching, storing structured draft fields.
    pub async fn process_ocr(
        pool: &PgPool,
        config: &AppConfig,
        ctx: &AuthContext,
        org_id: Uuid,
        doc_id: Uuid,
    ) -> Result<DocumentDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "document:process").await?;
        let doc = Self::fetch_record(pool, ctx.tenant_id, org_id, doc_id).await?;
        let full_path = Self::resolve_storage_path(&config.object_storage_dir, &doc.storage_key);
        let bytes = tokio::fs::read(&full_path)
            .await
            .map_err(|_| AppError::NotFound("Stored document payload missing".into()))?;

        sqlx::query(
            "UPDATE documents SET ocr_status = 'processing', error_message = NULL WHERE id = $1",
        )
        .bind(doc_id)
        .execute(pool)
        .await?;

        let ocr_res = match run_ocr_on_bytes(&full_path, &doc.mime_type, &bytes).await {
            Ok(r) => r,
            Err(err) => {
                sqlx::query(
                    "UPDATE documents SET ocr_status = 'failed', error_message = $2 WHERE id = $1",
                )
                .bind(doc_id)
                .bind(err.to_string())
                .execute(pool)
                .await?;
                return Err(err);
            }
        };

        let fields = extract_bill_fields(&ocr_res.text, &doc.mime_type);

        // Fuzzy match existing active supplier by tax_id or name
        let matched_supplier_id: Option<Uuid> = if let Some(tid) = fields.supplier_tax_id.as_deref()
        {
            sqlx::query_scalar(
                "SELECT id FROM suppliers WHERE tenant_id = $1 AND organization_id = $2 AND is_active = TRUE AND LOWER(COALESCE(tax_id, '')) = LOWER($3) LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(tid)
            .fetch_optional(pool)
            .await?
        } else {
            None
        };
        let matched_supplier_id = if matched_supplier_id.is_some() {
            matched_supplier_id
        } else if let Some(sname) = fields.supplier_name.as_deref() {
            let pattern = format!("%{}%", sname.trim());
            sqlx::query_scalar(
                "SELECT id FROM suppliers WHERE tenant_id = $1 AND organization_id = $2 AND is_active = TRUE AND (LOWER(name) = LOWER($3) OR name ILIKE $4) LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(sname.trim())
            .bind(pattern)
            .fetch_optional(pool)
            .await?
        } else {
            None
        };

        // Check potential duplicate existing bill in AP
        let duplicate_bill_id: Option<Uuid> = if let Some(inv_no) = fields.invoice_number.as_deref()
        {
            sqlx::query_scalar(
                "SELECT id FROM bills WHERE tenant_id = $1 AND organization_id = $2 AND LOWER(COALESCE(supplier_invoice_number, '')) = LOWER($3) AND status != 'cancelled' LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(inv_no.trim())
            .fetch_optional(pool)
            .await?
        } else {
            None
        };

        let mut warnings = fields.validation_warnings.clone();
        if duplicate_bill_id.is_some() {
            warnings.push(format!(
                "Potential duplicate: a non-cancelled bill already exists with supplier invoice # '{}'.",
                fields.invoice_number.as_deref().unwrap_or("")
            ));
        }

        let conf_dec = Decimal::try_from(ocr_res.confidence)
            .unwrap_or(Decimal::new(85, 2))
            .round_dp(4);
        let lines_json = serde_json::to_value(&fields.line_items).unwrap_or_else(|_| json!([]));
        let conf_json =
            serde_json::to_value(&fields.field_confidences).unwrap_or_else(|_| json!({}));
        let warn_json = json!(warnings);
        let raw_json = json!({
            "supplier_name": fields.supplier_name,
            "supplier_tax_id": fields.supplier_tax_id,
            "invoice_number": fields.invoice_number,
            "issue_date": fields.issue_date,
            "due_date": fields.due_date,
            "currency_code": fields.currency_code,
            "subtotal": fields.subtotal,
            "tax_total": fields.tax_total,
            "total_amount": fields.total_amount,
            "line_items": lines_json,
        });

        let mut tx = pool.begin().await?;
        sqlx::query(
            r#"
            INSERT INTO document_extractions (
                tenant_id, organization_id, document_id, matched_supplier_id,
                supplier_name, supplier_tax_id, invoice_number, issue_date, due_date,
                currency_code, subtotal, tax_total, total_amount, line_items_json,
                field_confidences, validation_warnings, raw_extracted_json, engine_version
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)
            ON CONFLICT (document_id)
            DO UPDATE SET
                matched_supplier_id = EXCLUDED.matched_supplier_id,
                supplier_name = EXCLUDED.supplier_name,
                supplier_tax_id = EXCLUDED.supplier_tax_id,
                invoice_number = EXCLUDED.invoice_number,
                issue_date = EXCLUDED.issue_date,
                due_date = EXCLUDED.due_date,
                currency_code = EXCLUDED.currency_code,
                subtotal = EXCLUDED.subtotal,
                tax_total = EXCLUDED.tax_total,
                total_amount = EXCLUDED.total_amount,
                line_items_json = EXCLUDED.line_items_json,
                field_confidences = EXCLUDED.field_confidences,
                validation_warnings = EXCLUDED.validation_warnings,
                raw_extracted_json = EXCLUDED.raw_extracted_json,
                engine_version = EXCLUDED.engine_version
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(doc_id)
        .bind(matched_supplier_id)
        .bind(&fields.supplier_name)
        .bind(&fields.supplier_tax_id)
        .bind(&fields.invoice_number)
        .bind(fields.issue_date)
        .bind(fields.due_date)
        .bind(&fields.currency_code)
        .bind(fields.subtotal)
        .bind(fields.tax_total)
        .bind(fields.total_amount)
        .bind(&lines_json)
        .bind(&conf_json)
        .bind(&warn_json)
        .bind(&raw_json)
        .bind(&ocr_res.engine)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            UPDATE documents
            SET ocr_status = 'extracted', ocr_engine = $2, extracted_text = $3,
                confidence_score = $4, duplicate_bill_id = $5, processed_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(doc_id)
        .bind(&ocr_res.engine)
        .bind(&ocr_res.text)
        .bind(conf_dec)
        .bind(duplicate_bill_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "document.ocr_processed",
                resource_type: "document",
                resource_id: Some(doc_id),
                previous_values: None,
                new_values: Some(json!({
                    "engine": ocr_res.engine,
                    "confidence": ocr_res.confidence,
                    "invoice_number": fields.invoice_number,
                    "total_amount": fields.total_amount.map(|d| d.to_string())
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_detail(pool, ctx.tenant_id, org_id, doc_id).await
    }

    /// Saves human or AI corrections to extracted invoice/bill fields before pushing to AP.
    pub async fn correct_extraction(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        doc_id: Uuid,
        req: CorrectExtractionRequest,
    ) -> Result<DocumentDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "document:process").await?;
        let detail = Self::fetch_detail(pool, ctx.tenant_id, org_id, doc_id).await?;
        let prev = detail
            .extraction
            .ok_or_else(|| AppError::Conflict("Document has not been OCR processed yet".into()))?;

        let next_lines_json = if let Some(lines) = &req.line_items {
            serde_json::to_value(lines).unwrap_or(prev.line_items_json.clone())
        } else {
            prev.line_items_json.clone()
        };

        let mut tx = pool.begin().await?;
        sqlx::query(
            r#"
            UPDATE document_extractions
            SET matched_supplier_id = $2,
                supplier_name = $3,
                supplier_tax_id = $4,
                invoice_number = $5,
                issue_date = $6,
                due_date = $7,
                currency_code = $8,
                subtotal = $9,
                tax_total = $10,
                total_amount = $11,
                line_items_json = $12,
                corrected_json = $13
            WHERE document_id = $1
            "#,
        )
        .bind(doc_id)
        .bind(req.matched_supplier_id.or(prev.matched_supplier_id))
        .bind(req.supplier_name.or(prev.supplier_name))
        .bind(req.supplier_tax_id.or(prev.supplier_tax_id))
        .bind(req.invoice_number.or(prev.invoice_number))
        .bind(req.issue_date.or(prev.issue_date))
        .bind(req.due_date.or(prev.due_date))
        .bind(
            req.currency_code
                .map(|c| c.to_ascii_uppercase())
                .or(prev.currency_code),
        )
        .bind(req.subtotal.or(prev.subtotal))
        .bind(req.tax_total.or(prev.tax_total))
        .bind(req.total_amount.or(prev.total_amount))
        .bind(&next_lines_json)
        .bind(json!({ "corrected_by": ctx.user_id }))
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE documents SET ocr_status = CASE WHEN ocr_status = 'converted_to_bill' THEN ocr_status ELSE 'reviewed' END WHERE id = $1",
        )
        .bind(doc_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "document.extraction_corrected",
                resource_type: "document",
                resource_id: Some(doc_id),
                previous_values: None,
                new_values: Some(json!({ "reviewed": true })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_detail(pool, ctx.tenant_id, org_id, doc_id).await
    }

    /// Converts an OCR-extracted document into a validated Draft Supplier Bill in Accounts Payable.
    /// Never auto-posts without explicit bill approval (SRS Section 9.5).
    pub async fn create_bill_from_document(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        doc_id: Uuid,
        req: CreateBillFromDocumentRequest,
    ) -> Result<BillDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "document:manage").await?;
        RbacService::require_permission(pool, ctx, Some(org_id), "bill:create").await?;

        let detail = Self::fetch_detail(pool, ctx.tenant_id, org_id, doc_id).await?;
        if let Some(existing_bill) = detail.document.linked_bill_id {
            return Err(AppError::Conflict(format!(
                "Document already converted into bill {}",
                existing_bill
            )));
        }
        let ext = detail.extraction.ok_or_else(|| {
            AppError::Conflict("Run OCR extraction before creating a bill".into())
        })?;

        // Resolve or auto-create Supplier cleanly
        let supplier_id = if let Some(sid) = req.supplier_id.or(ext.matched_supplier_id) {
            sid
        } else if req.auto_create_supplier.unwrap_or(true) {
            let sname = ext
                .supplier_name
                .clone()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| {
                    AppError::Validation(
                        "Cannot create bill: specify supplier_id or supplier_name first".into(),
                    )
                })?;

            // Double-check if supplier with same name already exists in org
            let existing: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM suppliers WHERE tenant_id = $1 AND organization_id = $2 AND LOWER(name) = LOWER($3) LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(sname.trim())
            .fetch_optional(pool)
            .await?;

            if let Some(eid) = existing {
                eid
            } else {
                let code = format!(
                    "SUP-OCR-{}",
                    doc_id.simple().to_string()[..6].to_ascii_uppercase()
                );
                let created_sup = AccountsPayableService::create_supplier(
                    pool,
                    ctx,
                    org_id,
                    CreateSupplierRequest {
                        code,
                        name: sname,
                        legal_name: None,
                        email: None,
                        phone: None,
                        tax_id: ext.supplier_tax_id.clone(),
                        billing_address: None,
                        currency_code: ext.currency_code.clone(),
                        payment_terms_days: Some(30),
                        payable_account_id: None,
                        default_expense_account_id: req.expense_account_id,
                        notes: Some("Auto-created from OCR document import".into()),
                    },
                )
                .await?;
                created_sup.id
            }
        } else {
            return Err(AppError::Validation(
                "supplier_id is required when auto_create_supplier is false".into(),
            ));
        };

        let supplier = AccountsPayableService::get_supplier(pool, ctx, org_id, supplier_id).await?;

        let default_exp_acct: Uuid = if let Some(aid) = req
            .expense_account_id
            .or(supplier.default_expense_account_id)
        {
            aid
        } else {
            sqlx::query_scalar(
                r#"
                SELECT id FROM chart_of_accounts
                WHERE tenant_id = $1 AND organization_id = $2 AND is_active = TRUE
                  AND account_type IN ('expenses', 'cost_of_goods_sold', 'other_expenses')
                ORDER BY CASE WHEN code = '6030' THEN 0 WHEN code = '6010' THEN 1 ELSE 2 END, code ASC
                LIMIT 1
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| {
                AppError::Validation("No active expense account found in organization COA".into())
            })?
        };

        let extracted_lines: Vec<ExtractedLineItem> =
            serde_json::from_value(ext.line_items_json.clone()).unwrap_or_default();

        let bill_lines: Vec<BillLineInput> = if !extracted_lines.is_empty() {
            extracted_lines
                .into_iter()
                .map(|l| BillLineInput {
                    description: l.description,
                    quantity: l.quantity,
                    unit_price: l.unit_price,
                    tax_rate: l.tax_rate,
                    tax_code_id: l.tax_code_id.or(req.tax_code_id),
                    inventory_item_id: None,
                    expense_account_id: l.expense_account_id.unwrap_or(default_exp_acct),
                })
                .collect()
        } else if let Some(tot) = ext.total_amount.filter(|t| *t > Decimal::ZERO) {
            let tax = ext.tax_total.unwrap_or(Decimal::ZERO);
            let sub = ext
                .subtotal
                .unwrap_or_else(|| (tot - tax).max(Decimal::ZERO));
            let rate = if tax > Decimal::ZERO && sub > Decimal::ZERO {
                ((tax / sub) * Decimal::from(100)).round_dp(4)
            } else {
                Decimal::ZERO
            };
            vec![BillLineInput {
                description: format!("{} (OCR Import)", detail.document.file_name),
                quantity: Decimal::ONE,
                unit_price: sub,
                tax_rate: rate,
                tax_code_id: req.tax_code_id,
                inventory_item_id: None,
                expense_account_id: default_exp_acct,
            }]
        } else {
            return Err(AppError::Validation(
                "No positive extracted line items or totals available to push into a bill".into(),
            ));
        };

        let issue_date = ext
            .issue_date
            .unwrap_or_else(|| chrono::Utc::now().date_naive());
        let notes = req.notes.unwrap_or_else(|| {
            format!(
                "Created from OCR document '{}' (engine: {})",
                detail.document.file_name, ext.engine_version
            )
        });

        let bill = AccountsPayableService::create_bill(
            pool,
            ctx,
            org_id,
            CreateBillRequest {
                supplier_id,
                supplier_invoice_number: ext.invoice_number.clone(),
                issue_date,
                due_date: ext.due_date,
                currency_code: ext.currency_code.clone(),
                exchange_rate: None,
                notes: Some(notes),
                payable_account_id: None,
                lines: bill_lines,
            },
        )
        .await?;

        let mut tx = pool.begin().await?;
        sqlx::query("UPDATE bills SET source_document_id = $2 WHERE id = $1")
            .bind(bill.bill.id)
            .bind(doc_id)
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            r#"
            UPDATE documents
            SET ocr_status = 'converted_to_bill', linked_bill_id = $2,
                approved_by = $3, approved_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(doc_id)
        .bind(bill.bill.id)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE document_extractions SET matched_supplier_id = $2 WHERE document_id = $1",
        )
        .bind(doc_id)
        .bind(supplier_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "document.converted_to_bill",
                resource_type: "document",
                resource_id: Some(doc_id),
                previous_values: Some(json!({ "ocr_status": detail.document.ocr_status })),
                new_values: Some(json!({
                    "ocr_status": "converted_to_bill",
                    "bill_id": bill.bill.id,
                    "bill_number": bill.bill.bill_number
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(bill)
    }

    async fn fetch_record(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        doc_id: Uuid,
    ) -> Result<DocumentRecord, AppError> {
        sqlx::query_as::<_, DocumentRecord>(
            r#"
            SELECT id, tenant_id, organization_id, category, file_name, mime_type, file_size,
                   sha256_hash, storage_key, ocr_status, ocr_engine, extracted_text,
                   confidence_score, duplicate_bill_id, linked_bill_id, error_message,
                   uploaded_by, processed_at, approved_by, approved_at, created_at, updated_at
            FROM documents
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(doc_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Document not found".into()))
    }

    async fn fetch_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        doc_id: Uuid,
    ) -> Result<DocumentDetail, AppError> {
        let document = Self::fetch_record(pool, tenant_id, org_id, doc_id).await?;
        let extraction = sqlx::query_as::<_, DocumentExtraction>(
            r#"
            SELECT id, tenant_id, organization_id, document_id, matched_supplier_id,
                   supplier_name, supplier_tax_id, invoice_number, issue_date, due_date,
                   currency_code, subtotal, tax_total, total_amount, line_items_json,
                   field_confidences, validation_warnings, engine_version, created_at, updated_at
            FROM document_extractions
            WHERE document_id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(doc_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?;

        Ok(DocumentDetail {
            document,
            extraction,
        })
    }

    fn resolve_storage_path(base_dir: &str, storage_key: &str) -> PathBuf {
        let primary = PathBuf::from(base_dir).join(storage_key);
        if primary.exists() {
            return primary;
        }
        let test_alt = std::env::temp_dir()
            .join("accounting_test_storage")
            .join(storage_key);
        if test_alt.exists() {
            return test_alt;
        }
        primary
    }
}
