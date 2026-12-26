use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::integrations::{
    model::{
        AuthorizeUrlRequest, AuthorizeUrlResponse, ConnectIntegrationRequest, ConnectionHealth,
        IntegrationDetail, IntegrationMapping, IntegrationRecord, IntegrationSyncJob,
        OAuthCallbackRequest, ProviderCatalogEntry, RemoteReadRequest, RemoteReadResponse,
        RemoteWriteRequest, RemoteWriteResponse, RunSyncRequest, UpdateAiPermissionsRequest,
        UpsertMappingRequest,
    },
    service::IntegrationService,
};

#[derive(Deserialize)]
pub struct RemoteReadQuery {
    pub entity_type: String,
    pub limit: Option<usize>,
}

#[utoipa::path(
    get,
    path = "/api/v1/integrations/providers",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Supported external accounting providers", body = Vec<ProviderCatalogEntry>))
)]
pub async fn list_providers(
    AuthenticatedUser(_ctx): AuthenticatedUser,
) -> Json<Vec<ProviderCatalogEntry>> {
    Json(IntegrationService::list_providers())
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/integrations",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Organization integrations", body = Vec<IntegrationRecord>))
)]
pub async fn list_integrations(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<IntegrationRecord>>, AppError> {
    let items = IntegrationService::list(&state.pool, &ctx, org_id).await?;
    Ok(Json(items))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/integrations",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = ConnectIntegrationRequest,
    responses((status = 201, description = "Integration configured/connected", body = IntegrationDetail))
)]
pub async fn connect_integration(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<ConnectIntegrationRequest>,
) -> Result<(StatusCode, Json<IntegrationDetail>), AppError> {
    let detail = IntegrationService::connect(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/integrations/{integration_id}",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("integration_id" = Uuid, Path, description = "Integration ID")),
    responses((status = 200, description = "Integration detail", body = IntegrationDetail))
)]
pub async fn get_integration(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, integration_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<IntegrationDetail>, AppError> {
    let detail = IntegrationService::get(&state.pool, &ctx, org_id, integration_id).await?;
    Ok(Json(detail))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/integrations/{integration_id}/disconnect",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("integration_id" = Uuid, Path, description = "Integration ID")),
    responses((status = 200, description = "Integration disconnected", body = IntegrationRecord))
)]
pub async fn disconnect_integration(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, integration_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<IntegrationRecord>, AppError> {
    let res = IntegrationService::disconnect(&state.pool, &ctx, org_id, integration_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations/{org_id}/integrations/{integration_id}/ai-permissions",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("integration_id" = Uuid, Path, description = "Integration ID")),
    request_body = UpdateAiPermissionsRequest,
    responses((status = 200, description = "Updated LLM read/write permissions", body = IntegrationRecord))
)]
pub async fn update_ai_permissions(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, integration_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateAiPermissionsRequest>,
) -> Result<Json<IntegrationRecord>, AppError> {
    let res =
        IntegrationService::update_ai_permissions(&state.pool, &ctx, org_id, integration_id, req)
            .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/integrations/{integration_id}/oauth/authorize-url",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("integration_id" = Uuid, Path, description = "Integration ID")),
    request_body = AuthorizeUrlRequest,
    responses((status = 200, description = "Generated OAuth2 authorize URL", body = AuthorizeUrlResponse))
)]
pub async fn build_authorize_url(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, integration_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AuthorizeUrlRequest>,
) -> Result<Json<AuthorizeUrlResponse>, AppError> {
    let res =
        IntegrationService::build_authorize_url(&state.pool, &ctx, org_id, integration_id, req)
            .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/integrations/{integration_id}/oauth/callback",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("integration_id" = Uuid, Path, description = "Integration ID")),
    request_body = OAuthCallbackRequest,
    responses((status = 200, description = "Completed OAuth token exchange", body = IntegrationDetail))
)]
pub async fn oauth_callback(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, integration_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<OAuthCallbackRequest>,
) -> Result<Json<IntegrationDetail>, AppError> {
    let res =
        IntegrationService::handle_oauth_callback(&state.pool, &ctx, org_id, integration_id, req)
            .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/integrations/{integration_id}/test",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("integration_id" = Uuid, Path, description = "Integration ID")),
    responses((status = 200, description = "External connection health", body = ConnectionHealth))
)]
pub async fn test_connection(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, integration_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ConnectionHealth>, AppError> {
    let res =
        IntegrationService::test_connection(&state.pool, &ctx, org_id, integration_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/integrations/{integration_id}/remote",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("integration_id" = Uuid, Path, description = "Integration ID"),
        ("entity_type" = String, Query, description = "accounts|customers|suppliers|invoices|bills|journals"),
        ("limit" = Option<usize>, Query, description = "Max records")
    ),
    responses((status = 200, description = "Live normalized records from external platform", body = RemoteReadResponse))
)]
pub async fn remote_read(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, integration_id)): Path<(Uuid, Uuid)>,
    Query(q): Query<RemoteReadQuery>,
) -> Result<Json<RemoteReadResponse>, AppError> {
    let res = IntegrationService::remote_read(
        &state.pool,
        &ctx,
        org_id,
        integration_id,
        RemoteReadRequest {
            entity_type: q.entity_type,
            limit: q.limit,
        },
    )
    .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/integrations/{integration_id}/remote",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("integration_id" = Uuid, Path, description = "Integration ID")),
    request_body = RemoteWriteRequest,
    responses((status = 200, description = "Write record to external accounting platform", body = RemoteWriteResponse))
)]
pub async fn remote_write(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, integration_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<RemoteWriteRequest>,
) -> Result<Json<RemoteWriteResponse>, AppError> {
    let res =
        IntegrationService::remote_write(&state.pool, &ctx, org_id, integration_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/integrations/{integration_id}/sync",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("integration_id" = Uuid, Path, description = "Integration ID")),
    request_body = RunSyncRequest,
    responses((status = 200, description = "Synchronization job result", body = IntegrationSyncJob))
)]
pub async fn run_sync(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, integration_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<RunSyncRequest>,
) -> Result<Json<IntegrationSyncJob>, AppError> {
    let res = IntegrationService::run_sync(&state.pool, &ctx, org_id, integration_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/integrations/{integration_id}/mappings",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("integration_id" = Uuid, Path, description = "Integration ID")),
    responses((status = 200, description = "Entity ID mappings", body = Vec<IntegrationMapping>))
)]
pub async fn list_mappings(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, integration_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Vec<IntegrationMapping>>, AppError> {
    let res = IntegrationService::list_mappings(&state.pool, &ctx, org_id, integration_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/integrations/{integration_id}/mappings",
    tag = "Integrations",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("integration_id" = Uuid, Path, description = "Integration ID")),
    request_body = UpsertMappingRequest,
    responses((status = 200, description = "Upserted mapping", body = IntegrationMapping))
)]
pub async fn upsert_mapping(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, integration_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpsertMappingRequest>,
) -> Result<Json<IntegrationMapping>, AppError> {
    let res =
        IntegrationService::upsert_mapping(&state.pool, &ctx, org_id, integration_id, req).await?;
    Ok(Json(res))
}
