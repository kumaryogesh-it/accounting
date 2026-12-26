use axum::{extract::State, Json};

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::rbac::{
    model::{Permission, RoleWithPermissions},
    service::RbacService,
};

#[utoipa::path(
    get,
    path = "/api/v1/rbac/roles",
    tag = "RBAC",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Roles with permissions", body = [RoleWithPermissions]))
)]
pub async fn list_roles(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
) -> Result<Json<Vec<RoleWithPermissions>>, AppError> {
    let res = RbacService::list_roles(&state.pool, &ctx).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/rbac/permissions",
    tag = "RBAC",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "System permissions", body = [Permission]))
)]
pub async fn list_permissions(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
) -> Result<Json<Vec<Permission>>, AppError> {
    let res = RbacService::list_permissions(&state.pool, &ctx).await?;
    Ok(Json(res))
}
