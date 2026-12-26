use axum::{extract::State, http::StatusCode, Json};

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::tenants::{
    model::{AddTenantMemberRequest, Tenant, TenantMember, UpdateTenantRequest},
    service::TenantService,
};

#[utoipa::path(
    get,
    path = "/api/v1/tenants/current",
    tag = "Tenants",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Current tenant details", body = Tenant))
)]
pub async fn get_current(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
) -> Result<Json<Tenant>, AppError> {
    let tenant = TenantService::get_current(&state.pool, &ctx).await?;
    Ok(Json(tenant))
}

#[utoipa::path(
    patch,
    path = "/api/v1/tenants/current",
    tag = "Tenants",
    security(("bearer_auth" = [])),
    request_body = UpdateTenantRequest,
    responses((status = 200, description = "Updated tenant", body = Tenant))
)]
pub async fn update_current(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Json(req): Json<UpdateTenantRequest>,
) -> Result<Json<Tenant>, AppError> {
    let tenant = TenantService::update_current(&state.pool, &ctx, req).await?;
    Ok(Json(tenant))
}

#[utoipa::path(
    get,
    path = "/api/v1/tenants/current/users",
    tag = "Tenants",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Tenant members", body = [TenantMember]))
)]
pub async fn list_members(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
) -> Result<Json<Vec<TenantMember>>, AppError> {
    let members = TenantService::list_members(&state.pool, &ctx).await?;
    Ok(Json(members))
}

#[utoipa::path(
    post,
    path = "/api/v1/tenants/current/users",
    tag = "Tenants",
    security(("bearer_auth" = [])),
    request_body = AddTenantMemberRequest,
    responses((status = 201, description = "Member added to tenant", body = TenantMember))
)]
pub async fn add_member(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Json(req): Json<AddTenantMemberRequest>,
) -> Result<(StatusCode, Json<TenantMember>), AppError> {
    let member = TenantService::add_member(&state.pool, &ctx, req).await?;
    Ok((StatusCode::CREATED, Json(member)))
}
