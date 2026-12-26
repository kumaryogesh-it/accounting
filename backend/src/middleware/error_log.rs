use axum::{
    extract::{Request, State},
    http::header,
    middleware::Next,
    response::Response,
};
use serde_json::json;

use crate::auth::service::AuthService;
use crate::common::{context::SourceInterface, error::CapturedErrorInfo};
use crate::middleware::auth::AppState;
use crate::modules::error_logs::{model::NewErrorLog, service::ErrorLogService};

/// Global HTTP middleware that captures every 4xx/5xx error response into `error_logs`
/// and structured file logs without leaking credentials.
pub async fn error_capture_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let method = req.method().to_string();
    let path = req
        .uri()
        .path_and_query()
        .map(|pq| pq.as_str().to_string())
        .unwrap_or_else(|| req.uri().path().to_string());

    // Skip self-ingestion endpoint to avoid recursive logging if it returns a 4xx.
    let is_client_error_endpoint = path.starts_with("/api/v1/error-logs/client");

    let user_agent = req
        .headers()
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    let request_id = req
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    let bearer = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    let response = next.run(req).await;
    let status = response.status();

    if (status.is_server_error() || status.is_client_error()) && !is_client_error_endpoint {
        let req_id = request_id.or_else(|| {
            response
                .headers()
                .get("x-request-id")
                .and_then(|v| v.to_str().ok())
                .map(ToString::to_string)
        });

        let captured = response.extensions().get::<CapturedErrorInfo>().cloned();

        let (tenant_id, user_id) = match bearer {
            Some(tok) => match AuthService::authenticate_bearer(
                &state.pool,
                &state.config,
                &tok,
                SourceInterface::RestApi,
                None,
                None,
                req_id.clone(),
            )
            .await
            {
                Ok(ctx) => (Some(ctx.tenant_id), Some(ctx.user_id)),
                Err(_) => (None, None),
            },
            None => (None, None),
        };

        let (severity, source, error_code, message, detail_str) = match captured {
            Some(info) => (
                info.severity,
                info.source,
                info.code.to_string(),
                info.internal_detail.clone(),
                info.internal_detail,
            ),
            None => {
                let sev = if status.is_server_error() {
                    "error"
                } else {
                    "warn"
                };
                let reason = status
                    .canonical_reason()
                    .unwrap_or("HTTP Error")
                    .to_string();
                (
                    sev,
                    "backend_http",
                    format!("HTTP_{}", status.as_u16()),
                    reason.clone(),
                    reason,
                )
            }
        };

        let _ = ErrorLogService::record(
            &state.pool,
            NewErrorLog {
                tenant_id,
                organization_id: None,
                user_id,
                severity,
                source,
                error_code,
                http_status: Some(status.as_u16() as i16),
                method: Some(method),
                path: Some(path),
                request_id: req_id,
                message,
                details: json!({ "detail": detail_str }),
                user_agent,
                ip_address: None,
            },
        )
        .await;
    }

    response
}
