use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::auth::service::{
    AuthService, CreateMcpTokenRequest, CreateMcpTokenResponse, McpTokenRecord,
};
use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};

#[utoipa::path(
    get,
    path = "/api/v1/mcp-tokens",
    tag = "MCP Tokens",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Scoped MCP tokens", body = [McpTokenRecord]))
)]
pub async fn list(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
) -> Result<Json<Vec<McpTokenRecord>>, AppError> {
    let res = AuthService::list_mcp_tokens(&state.pool, &ctx).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/mcp-tokens",
    tag = "MCP Tokens",
    security(("bearer_auth" = [])),
    request_body = CreateMcpTokenRequest,
    responses((status = 201, description = "Scoped MCP token created", body = CreateMcpTokenResponse))
)]
pub async fn create(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Json(req): Json<CreateMcpTokenRequest>,
) -> Result<(StatusCode, Json<CreateMcpTokenResponse>), AppError> {
    let res = AuthService::create_mcp_token(&state.pool, &ctx, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    post,
    path = "/api/v1/mcp-tokens/{id}/revoke",
    tag = "MCP Tokens",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "MCP token ID")),
    responses((status = 204, description = "MCP token revoked"))
)]
pub async fn revoke(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    AuthService::revoke_mcp_token(&state.pool, &ctx, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
