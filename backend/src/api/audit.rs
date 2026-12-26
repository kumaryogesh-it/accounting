use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::common::{
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::audit::{
    model::{
        AuditLog, AuditLogFilter, AuditProvenanceChain, AuditWorkbenchReport, AuditWorkpaper,
        TraceProvenanceQuery, UpsertWorkpaperRequest,
    },
    service::AuditService,
};

#[derive(Deserialize)]
pub struct AuditExportQuery {
    pub format: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api/v1/audit-logs",
    tag = "Audit",
    security(("bearer_auth" = [])),
    params(AuditLogFilter, PaginationParams),
    responses((status = 200, description = "Immutable audit logs", body = PaginatedResponse<AuditLog>))
)]
pub async fn list(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Query(filter): Query<AuditLogFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<AuditLog>>, AppError> {
    let res = AuditService::list(&state.pool, &ctx, filter, pagination).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/audit/workbench",
    tag = "Audit",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Accountant automated audit checks, anomalies, and health score", body = AuditWorkbenchReport))
)]
pub async fn get_workbench(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<AuditWorkbenchReport>, AppError> {
    let res = AuditService::run_workbench(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/audit/workpapers",
    tag = "Audit",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Auditor workpaper sign-offs and notes", body = Vec<AuditWorkpaper>))
)]
pub async fn list_workpapers(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<AuditWorkpaper>>, AppError> {
    let res = AuditService::list_workpapers(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/audit/workpapers",
    tag = "Audit",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = UpsertWorkpaperRequest,
    responses((status = 200, description = "Auditor workpaper created or updated", body = AuditWorkpaper))
)]
pub async fn upsert_workpaper(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<UpsertWorkpaperRequest>,
) -> Result<Json<AuditWorkpaper>, AppError> {
    let res = AuditService::upsert_workpaper(&state.pool, &ctx, org_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/audit/provenance",
    tag = "Audit",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), TraceProvenanceQuery),
    responses((status = 200, description = "Full document -> GL journal -> audit event provenance chain", body = AuditProvenanceChain))
)]
pub async fn trace_provenance(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<TraceProvenanceQuery>,
) -> Result<Json<AuditProvenanceChain>, AppError> {
    let res = AuditService::trace_provenance(
        &state.pool,
        &ctx,
        org_id,
        &query.resource_type,
        query.resource_id,
    )
    .await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/audit/export",
    tag = "Audit",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("format" = Option<String>, Query, description = "pdf | xlsx | csv | json")
    ),
    responses((status = 200, description = "Exported Audit Readiness & Control Pack"))
)]
pub async fn export_audit_pack(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<AuditExportQuery>,
) -> Result<impl IntoResponse, AppError> {
    let fmt = query.format.as_deref().unwrap_or("pdf");
    let (filename, content_type, bytes) =
        AuditService::export_audit_pack(&state.pool, &ctx, org_id, fmt).await?;
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    if let Ok(disp) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", filename)) {
        headers.insert(header::CONTENT_DISPOSITION, disp);
    }
    Ok((StatusCode::OK, headers, bytes))
}
