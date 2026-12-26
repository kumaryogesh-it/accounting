use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    Json,
};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::service::AuthService;
use crate::common::{
    context::SourceInterface,
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::error_logs::{
    model::{ClientErrorReportRequest, ErrorLog, ErrorLogFilter},
    service::ErrorLogService,
};

#[derive(Serialize, ToSchema)]
pub struct ClientErrorAccepted {
    pub id: Uuid,
}

#[utoipa::path(
    get,
    path = "/api/v1/error-logs",
    tag = "Error Logs",
    security(("bearer_auth" = [])),
    params(ErrorLogFilter, PaginationParams),
    responses((status = 200, description = "Paginated persistent error logs", body = PaginatedResponse<ErrorLog>))
)]
pub async fn list(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Query(filter): Query<ErrorLogFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<ErrorLog>>, AppError> {
    let res = ErrorLogService::list(&state.pool, &ctx, filter, pagination).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/error-logs/{id}/resolve",
    tag = "Error Logs",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Error log ID")),
    responses((status = 200, description = "Error log marked resolved", body = ErrorLog))
)]
pub async fn resolve(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ErrorLog>, AppError> {
    let res = ErrorLogService::resolve(&state.pool, &ctx, id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/error-logs/client",
    tag = "Error Logs",
    request_body = ClientErrorReportRequest,
    responses((status = 201, description = "Client error recorded", body = ClientErrorAccepted))
)]
pub async fn ingest_client(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ClientErrorReportRequest>,
) -> Result<(StatusCode, Json<ClientErrorAccepted>), AppError> {
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let ctx = match bearer {
        Some(tok) => AuthService::authenticate_bearer(
            &state.pool,
            &state.config,
            tok,
            SourceInterface::Web,
            None,
            None,
            req.request_id.clone(),
        )
        .await
        .ok(),
        None => None,
    };

    let id =
        ErrorLogService::ingest_client_error(&state.pool, ctx.as_ref(), user_agent, req).await?;
    Ok((StatusCode::CREATED, Json(ClientErrorAccepted { id })))
}
