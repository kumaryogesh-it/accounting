use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::common::{
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::organizations::{
    model::{
        CreateOrganizationRequest, Currency, Organization, OrganizationDetail, OrganizationFilter,
        OrganizationSettings, UpdateOrganizationRequest, UpdateOrganizationSettingsRequest,
    },
    service::OrganizationService,
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    params(OrganizationFilter, PaginationParams),
    responses((status = 200, description = "Paginated organizations", body = PaginatedResponse<Organization>))
)]
pub async fn list(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Query(filter): Query<OrganizationFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<Organization>>, AppError> {
    let res = OrganizationService::list(&state.pool, &ctx, filter, pagination).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    request_body = CreateOrganizationRequest,
    responses((status = 201, description = "Organization created", body = OrganizationDetail))
)]
pub async fn create(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Json(req): Json<CreateOrganizationRequest>,
) -> Result<(StatusCode, Json<OrganizationDetail>), AppError> {
    let res = OrganizationService::create(&state.pool, &ctx, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Organization details", body = OrganizationDetail))
)]
pub async fn get(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<OrganizationDetail>, AppError> {
    let res = OrganizationService::get(&state.pool, &ctx, id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations/{id}",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Organization ID")),
    request_body = UpdateOrganizationRequest,
    responses((status = 200, description = "Organization updated", body = Organization))
)]
pub async fn update(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateOrganizationRequest>,
) -> Result<Json<Organization>, AppError> {
    let res = OrganizationService::update(&state.pool, &ctx, id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/archive",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Organization archived", body = Organization))
)]
pub async fn archive(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Organization>, AppError> {
    let res = OrganizationService::archive(&state.pool, &ctx, id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{id}/settings",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Organization settings", body = OrganizationSettings))
)]
pub async fn get_settings(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<OrganizationSettings>, AppError> {
    let res = OrganizationService::get_settings(&state.pool, &ctx, id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations/{id}/settings",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Organization ID")),
    request_body = UpdateOrganizationSettingsRequest,
    responses((status = 200, description = "Organization settings updated", body = OrganizationSettings))
)]
pub async fn update_settings(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateOrganizationSettingsRequest>,
) -> Result<Json<OrganizationSettings>, AppError> {
    let res = OrganizationService::update_settings(&state.pool, &ctx, id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/currencies",
    tag = "Organizations",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Active ISO 4217 currencies", body = [Currency]))
)]
pub async fn list_currencies(
    State(state): State<AppState>,
    AuthenticatedUser(_ctx): AuthenticatedUser,
) -> Result<Json<Vec<Currency>>, AppError> {
    let res = OrganizationService::list_currencies(&state.pool).await?;
    Ok(Json(res))
}
