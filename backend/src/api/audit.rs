use axum::{
    extract::{Query, State},
    Json,
};

use crate::common::{
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::audit::{
    model::{AuditLog, AuditLogFilter},
    service::AuditService,
};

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
