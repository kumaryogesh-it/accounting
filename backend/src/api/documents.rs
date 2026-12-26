use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::IntoResponse,
    Json,
};
use uuid::Uuid;

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::{
    accounts_payable::model::BillDetail,
    documents::{
        model::{
            CorrectExtractionRequest, CreateBillFromDocumentRequest, DocumentDetail,
            DocumentFilter, DocumentRecord, UploadDocumentRequest,
        },
        service::DocumentsService,
    },
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/documents",
    tag = "Documents & OCR",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), DocumentFilter),
    responses((status = 200, description = "Uploaded financial documents", body = Vec<DocumentRecord>))
)]
pub async fn list_documents(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<DocumentFilter>,
) -> Result<Json<Vec<DocumentRecord>>, AppError> {
    let res = DocumentsService::list_documents(&state.pool, &ctx, org_id, filter).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/documents",
    tag = "Documents & OCR",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = UploadDocumentRequest,
    responses((status = 201, description = "Document uploaded and OCR-processed", body = DocumentDetail))
)]
pub async fn upload_document(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<UploadDocumentRequest>,
) -> Result<(StatusCode, Json<DocumentDetail>), AppError> {
    let res =
        DocumentsService::upload_document(&state.pool, &state.config, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/documents/{document_id}",
    tag = "Documents & OCR",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("document_id" = Uuid, Path)),
    responses((status = 200, description = "Document detail and extracted bill fields", body = DocumentDetail))
)]
pub async fn get_document(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, document_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<DocumentDetail>, AppError> {
    let res = DocumentsService::get_document(&state.pool, &ctx, org_id, document_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/documents/{document_id}/download",
    tag = "Documents & OCR",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("document_id" = Uuid, Path)),
    responses((status = 200, description = "Original uploaded file bytes"))
)]
pub async fn download_document(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, document_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, AppError> {
    let (file_name, mime_type, bytes) =
        DocumentsService::download_document(&state.pool, &state.config, &ctx, org_id, document_id)
            .await?;
    let mut headers = HeaderMap::new();
    if let Ok(ct) = HeaderValue::from_str(&mime_type) {
        headers.insert(header::CONTENT_TYPE, ct);
    }
    if let Ok(disp) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", file_name)) {
        headers.insert(header::CONTENT_DISPOSITION, disp);
    }
    Ok((StatusCode::OK, headers, bytes))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/documents/{document_id}/process",
    tag = "Documents & OCR",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("document_id" = Uuid, Path)),
    responses((status = 200, description = "OCR extraction completed", body = DocumentDetail))
)]
pub async fn process_ocr(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, document_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<DocumentDetail>, AppError> {
    let res = DocumentsService::process_ocr(&state.pool, &state.config, &ctx, org_id, document_id)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations/{org_id}/documents/{document_id}/extraction",
    tag = "Documents & OCR",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("document_id" = Uuid, Path)),
    request_body = CorrectExtractionRequest,
    responses((status = 200, description = "Extracted fields updated", body = DocumentDetail))
)]
pub async fn correct_extraction(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, document_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CorrectExtractionRequest>,
) -> Result<Json<DocumentDetail>, AppError> {
    let res =
        DocumentsService::correct_extraction(&state.pool, &ctx, org_id, document_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/documents/{document_id}/create-bill",
    tag = "Documents & OCR",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("document_id" = Uuid, Path)),
    request_body = CreateBillFromDocumentRequest,
    responses((status = 201, description = "Draft supplier bill created in Accounts Payable", body = BillDetail))
)]
pub async fn create_bill_from_document(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, document_id)): Path<(Uuid, Uuid)>,
    body: Option<Json<CreateBillFromDocumentRequest>>,
) -> Result<(StatusCode, Json<BillDetail>), AppError> {
    let req = body.map(|b| b.0).unwrap_or_default();
    let res =
        DocumentsService::create_bill_from_document(&state.pool, &ctx, org_id, document_id, req)
            .await?;
    Ok((StatusCode::CREATED, Json(res)))
}
