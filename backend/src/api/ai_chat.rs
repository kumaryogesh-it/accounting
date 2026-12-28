use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::ai_chat::{
    model::{
        AiChatConfigView, AiChatSession, AiChatSessionDetail, SendAiChatRequest,
        SendAiChatResponse, UpdateAiConfigRequest,
    },
    service::AiChatService,
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/ai/config",
    tag = "AI Assistant",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Organization AI assistant configuration", body = AiChatConfigView))
)]
pub async fn get_config(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<AiChatConfigView>, AppError> {
    let res = AiChatService::get_config(&state.pool, &state.config, &ctx, org_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations/{org_id}/ai/config",
    tag = "AI Assistant",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = UpdateAiConfigRequest,
    responses((status = 200, description = "Updated AI assistant configuration", body = AiChatConfigView))
)]
pub async fn update_config(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<UpdateAiConfigRequest>,
) -> Result<Json<AiChatConfigView>, AppError> {
    let res = AiChatService::update_config(&state.pool, &state.config, &ctx, org_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/ai/sessions",
    tag = "AI Assistant",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "User's AI chat sessions for organization", body = [AiChatSession]))
)]
pub async fn list_sessions(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<AiChatSession>>, AppError> {
    let res = AiChatService::list_sessions(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/ai/sessions/{session_id}",
    tag = "AI Assistant",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("session_id" = Uuid, Path, description = "Chat Session ID")
    ),
    responses((status = 200, description = "AI chat session transcript", body = AiChatSessionDetail))
)]
pub async fn get_session(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, session_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<AiChatSessionDetail>, AppError> {
    let res = AiChatService::get_session(&state.pool, &ctx, org_id, session_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    delete,
    path = "/api/v1/organizations/{org_id}/ai/sessions/{session_id}",
    tag = "AI Assistant",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("session_id" = Uuid, Path, description = "Chat Session ID")
    ),
    responses((status = 204, description = "AI chat session deleted"))
)]
pub async fn delete_session(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, session_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, AppError> {
    AiChatService::delete_session(&state.pool, &ctx, org_id, session_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/ai/chat",
    tag = "AI Assistant",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = SendAiChatRequest,
    responses((status = 200, description = "AI assistant response with executed accounting tool traces", body = SendAiChatResponse))
)]
pub async fn send_message(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<SendAiChatRequest>,
) -> Result<Json<SendAiChatResponse>, AppError> {
    let res =
        AiChatService::send_message(&state.pool, &state.config, &ctx, org_id, req).await?;
    Ok(Json(res))
}
