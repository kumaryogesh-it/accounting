use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use sqlx::PgPool;

use crate::auth::service::AuthService;
use crate::common::{
    context::{AuthContext, SourceInterface},
    error::AppError,
};
use crate::config::AppConfig;

/// Application state shared across Axum handlers and MCP server.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: AppConfig,
}

/// Axum extractor resolving `AuthContext` from `Authorization: Bearer <token>`.
pub struct AuthenticatedUser(pub AuthContext);

impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("Missing Authorization header".to_string()))?;

        let token = auth_header
            .strip_prefix("Bearer ")
            .or_else(|| auth_header.strip_prefix("bearer "))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AppError::Unauthorized("Authorization header must use Bearer scheme".to_string())
            })?;

        let source = match parts
            .headers
            .get("x-source-interface")
            .and_then(|v| v.to_str().ok())
        {
            Some("web") => SourceInterface::Web,
            _ => SourceInterface::RestApi,
        };

        let request_id = parts
            .headers
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string);

        let ctx = AuthService::authenticate_bearer(
            &state.pool,
            &state.config,
            token,
            source,
            None,
            None,
            request_id,
        )
        .await?;

        Ok(AuthenticatedUser(ctx))
    }
}
