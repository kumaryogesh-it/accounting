use serde_json::{Map, Value};
use sqlx::PgPool;
use uuid::Uuid;
use validator::Validate;

use crate::common::{
    context::AuthContext,
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::modules::{
    error_logs::model::{ClientErrorReportRequest, ErrorLog, ErrorLogFilter, NewErrorLog},
    rbac::service::RbacService,
};

const SENSITIVE_KEYS: &[&str] = &[
    "password",
    "password_hash",
    "token",
    "access_token",
    "refresh_token",
    "plaintext_token",
    "secret",
    "api_key",
    "authorization",
];

pub struct ErrorLogService;

impl ErrorLogService {
    /// Persists an error event into PostgreSQL `error_logs` (with automatic secret redaction)
    /// and emits a structured tracing log entry to file/stderr.
    pub async fn record(pool: &PgPool, entry: NewErrorLog) -> Result<Uuid, AppError> {
        let redacted_details = redact_json(entry.details);

        match entry.severity {
            "critical" | "error" => tracing::error!(
                source = entry.source,
                error_code = %entry.error_code,
                http_status = ?entry.http_status,
                method = ?entry.method,
                path = ?entry.path,
                request_id = ?entry.request_id,
                tenant_id = ?entry.tenant_id,
                user_id = ?entry.user_id,
                message = %entry.message,
                "Application error recorded"
            ),
            _ => tracing::warn!(
                source = entry.source,
                error_code = %entry.error_code,
                http_status = ?entry.http_status,
                method = ?entry.method,
                path = ?entry.path,
                request_id = ?entry.request_id,
                tenant_id = ?entry.tenant_id,
                user_id = ?entry.user_id,
                message = %entry.message,
                "Application warning recorded"
            ),
        }

        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO error_logs (
                tenant_id, organization_id, user_id, severity, source, error_code,
                http_status, method, path, request_id, message, details, user_agent, ip_address
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            RETURNING id
            "#,
        )
        .bind(entry.tenant_id)
        .bind(entry.organization_id)
        .bind(entry.user_id)
        .bind(entry.severity)
        .bind(entry.source)
        .bind(&entry.error_code)
        .bind(entry.http_status)
        .bind(&entry.method)
        .bind(&entry.path)
        .bind(&entry.request_id)
        .bind(&entry.message)
        .bind(&redacted_details)
        .bind(&entry.user_agent)
        .bind(&entry.ip_address)
        .fetch_one(pool)
        .await?;

        Ok(id)
    }

    /// Records a client/frontend/proxy error report into `error_logs`.
    pub async fn ingest_client_error(
        pool: &PgPool,
        ctx: Option<&AuthContext>,
        user_agent: Option<String>,
        req: ClientErrorReportRequest,
    ) -> Result<Uuid, AppError> {
        req.validate()?;
        let severity = match req.severity.as_deref() {
            Some("critical") => "critical",
            Some("warn") => "warn",
            _ => "error",
        };
        let source = match req.source.as_deref() {
            Some("proxy") => "proxy",
            _ => "frontend",
        };

        Self::record(
            pool,
            NewErrorLog {
                tenant_id: ctx.map(|c| c.tenant_id),
                organization_id: None,
                user_id: ctx.map(|c| c.user_id),
                severity,
                source,
                error_code: req.error_code,
                http_status: req.http_status,
                method: req.method,
                path: req.path,
                request_id: req.request_id,
                message: req.message,
                details: req.details.unwrap_or(Value::Object(Map::new())),
                user_agent,
                ip_address: ctx.and_then(|c| c.ip_address.clone()),
            },
        )
        .await
    }

    /// Queries error logs strictly scoped to the caller's tenant (or all tenants for super_admin).
    pub async fn list(
        pool: &PgPool,
        ctx: &AuthContext,
        filter: ErrorLogFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<ErrorLog>, AppError> {
        RbacService::require_permission(pool, ctx, None, "error_log:read").await?;

        let (page, per_page, offset) = pagination.normalized();
        let search_pattern = filter.search.as_ref().map(|s| format!("%{}%", s.trim()));

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM error_logs
            WHERE ($1::boolean OR tenant_id = $2)
              AND ($3::text IS NULL OR severity = $3)
              AND ($4::text IS NULL OR source = $4)
              AND ($5::boolean IS NULL OR resolved = $5)
              AND ($6::text IS NULL OR message ILIKE $6 OR error_code ILIKE $6 OR path ILIKE $6)
            "#,
        )
        .bind(ctx.is_super_admin)
        .bind(ctx.tenant_id)
        .bind(&filter.severity)
        .bind(&filter.source)
        .bind(filter.resolved)
        .bind(&search_pattern)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, ErrorLog>(
            r#"
            SELECT id, tenant_id, organization_id, user_id, severity, source, error_code,
                   http_status, method, path, request_id, message, details, user_agent,
                   ip_address, resolved, resolved_at, created_at
            FROM error_logs
            WHERE ($1::boolean OR tenant_id = $2)
              AND ($3::text IS NULL OR severity = $3)
              AND ($4::text IS NULL OR source = $4)
              AND ($5::boolean IS NULL OR resolved = $5)
              AND ($6::text IS NULL OR message ILIKE $6 OR error_code ILIKE $6 OR path ILIKE $6)
            ORDER BY created_at DESC
            LIMIT $7 OFFSET $8
            "#,
        )
        .bind(ctx.is_super_admin)
        .bind(ctx.tenant_id)
        .bind(&filter.severity)
        .bind(&filter.source)
        .bind(filter.resolved)
        .bind(&search_pattern)
        .bind(per_page)
        .bind(offset)
        .fetch_all(pool)
        .await?;

        Ok(PaginatedResponse {
            items,
            page,
            per_page,
            total: total.0,
        })
    }

    /// Marks an error log as resolved within the caller's tenant.
    pub async fn resolve(
        pool: &PgPool,
        ctx: &AuthContext,
        error_log_id: Uuid,
    ) -> Result<ErrorLog, AppError> {
        RbacService::require_permission(pool, ctx, None, "error_log:manage").await?;

        let updated = sqlx::query_as::<_, ErrorLog>(
            r#"
            UPDATE error_logs
            SET resolved = TRUE, resolved_at = NOW()
            WHERE id = $1 AND ($2::boolean OR tenant_id = $3)
            RETURNING id, tenant_id, organization_id, user_id, severity, source, error_code,
                      http_status, method, path, request_id, message, details, user_agent,
                      ip_address, resolved, resolved_at, created_at
            "#,
        )
        .bind(error_log_id)
        .bind(ctx.is_super_admin)
        .bind(ctx.tenant_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Error log not found".to_string()))?;

        Ok(updated)
    }
}

/// Recursively redacts sensitive credential fields before storing error payloads.
pub fn redact_json(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                let lower = k.to_lowercase();
                if SENSITIVE_KEYS.iter().any(|s| lower.contains(s)) {
                    out.insert(k, Value::String("[REDACTED]".to_string()));
                } else {
                    out.insert(k, redact_json(v));
                }
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.into_iter().map(redact_json).collect()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn redact_json_strips_nested_secrets_and_passwords() {
        let input = json!({
            "email": "user@example.com",
            "password": "secret-password",
            "nested": {
                "access_token": "jwt-123",
                "authorization": "Bearer xyz",
                "safe_field": 42
            },
            "items": [{ "api_key": "k-999", "code": "APEX-US" }]
        });

        let redacted = redact_json(input);
        assert_eq!(redacted["email"], "user@example.com");
        assert_eq!(redacted["password"], "[REDACTED]");
        assert_eq!(redacted["nested"]["access_token"], "[REDACTED]");
        assert_eq!(redacted["nested"]["authorization"], "[REDACTED]");
        assert_eq!(redacted["nested"]["safe_field"], 42);
        assert_eq!(redacted["items"][0]["api_key"], "[REDACTED]");
        assert_eq!(redacted["items"][0]["code"], "APEX-US");
    }
}
