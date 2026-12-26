use axum::{extract::State, http::StatusCode, Json};

use crate::auth::service::{
    AuthResponse, AuthService, LoginRequest, LogoutRequest, MeResponse, RefreshRequest,
    RegisterRequest,
};
use crate::common::{context::SourceInterface, error::AppError};
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::users::{
    model::{UpdateUserPreferencesRequest, UserProfile},
    service::UserService,
};

#[utoipa::path(
    post,
    path = "/api/v1/auth/register",
    tag = "Auth",
    request_body = RegisterRequest,
    responses(
        (status = 201, description = "Account and tenant registered", body = AuthResponse),
        (status = 409, description = "Email already registered")
    )
)]
pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<AuthResponse>), AppError> {
    let res = AuthService::register(&state.pool, &state.config, req, SourceInterface::Web).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "Auth",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Authenticated successfully", body = AuthResponse),
        (status = 401, description = "Invalid credentials")
    )
)]
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    let res = AuthService::login(&state.pool, &state.config, req, SourceInterface::Web).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/refresh",
    tag = "Auth",
    request_body = RefreshRequest,
    responses((status = 200, description = "Tokens rotated", body = AuthResponse))
)]
pub async fn refresh(
    State(state): State<AppState>,
    Json(req): Json<RefreshRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    let res = AuthService::refresh(&state.pool, &state.config, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    tag = "Auth",
    request_body = LogoutRequest,
    responses((status = 204, description = "Refresh token revoked"))
)]
pub async fn logout(
    State(state): State<AppState>,
    Json(req): Json<LogoutRequest>,
) -> Result<StatusCode, AppError> {
    AuthService::logout(&state.pool, req).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    tag = "Auth",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Current authenticated user & tenant", body = MeResponse))
)]
pub async fn me(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
) -> Result<Json<MeResponse>, AppError> {
    let res = AuthService::me(&state.pool, &ctx).await?;
    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/auth/me/preferences",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = UpdateUserPreferencesRequest,
    responses((status = 200, description = "User language preferences updated", body = UserProfile))
)]
pub async fn update_preferences(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Json(req): Json<UpdateUserPreferencesRequest>,
) -> Result<Json<UserProfile>, AppError> {
    let res = UserService::update_preferences(&state.pool, ctx.user_id, req).await?;
    Ok(Json(res))
}
