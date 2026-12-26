use sqlx::{PgExecutor, PgPool};

use crate::common::{
    context::AuthContext,
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::modules::audit::model::{AuditEvent, AuditLog, AuditLogFilter};
use crate::modules::rbac::service::RbacService;

pub struct AuditService;

impl AuditService {
    /// Writes an immutable audit log entry within the provided executor (pool or active transaction).
    pub async fn record<'e, E>(
        executor: E,
        ctx: &AuthContext,
        event: AuditEvent<'_>,
    ) -> Result<(), AppError>
    where
        E: PgExecutor<'e>,
    {
        sqlx::query(
            r#"
            INSERT INTO audit_logs (
                tenant_id, organization_id, user_id, action, resource_type, resource_id,
                previous_values, new_values, source_interface, mcp_client_name, mcp_token_id,
                ip_address, request_id
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(event.organization_id)
        .bind(ctx.user_id)
        .bind(event.action)
        .bind(event.resource_type)
        .bind(event.resource_id)
        .bind(event.previous_values)
        .bind(event.new_values)
        .bind(ctx.source_interface.as_str())
        .bind(&ctx.mcp_client_name)
        .bind(ctx.mcp_token_id)
        .bind(&ctx.ip_address)
        .bind(&ctx.request_id)
        .execute(executor)
        .await?;

        Ok(())
    }

    /// Queries audit logs strictly scoped to the caller's tenant.
    pub async fn list(
        pool: &PgPool,
        ctx: &AuthContext,
        filter: AuditLogFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<AuditLog>, AppError> {
        RbacService::require_permission(pool, ctx, filter.organization_id, "audit:read").await?;

        if let Some(org_id) = filter.organization_id {
            if !ctx.token_allows_organization(org_id) {
                return Err(AppError::Forbidden(
                    "Token is not scoped for this organization".to_string(),
                ));
            }
        }

        let (page, per_page, offset) = pagination.normalized();

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM audit_logs
            WHERE tenant_id = $1
              AND ($2::uuid IS NULL OR organization_id = $2)
              AND ($3::text IS NULL OR resource_type = $3)
              AND ($4::text IS NULL OR action = $4)
              AND ($5::text IS NULL OR source_interface = $5)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(filter.organization_id)
        .bind(&filter.resource_type)
        .bind(&filter.action)
        .bind(&filter.source_interface)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, AuditLog>(
            r#"
            SELECT id, tenant_id, organization_id, user_id, action, resource_type, resource_id,
                   previous_values, new_values, source_interface, mcp_client_name, mcp_token_id,
                   ip_address, request_id, created_at
            FROM audit_logs
            WHERE tenant_id = $1
              AND ($2::uuid IS NULL OR organization_id = $2)
              AND ($3::text IS NULL OR resource_type = $3)
              AND ($4::text IS NULL OR action = $4)
              AND ($5::text IS NULL OR source_interface = $5)
            ORDER BY created_at DESC
            LIMIT $6 OFFSET $7
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(filter.organization_id)
        .bind(&filter.resource_type)
        .bind(&filter.action)
        .bind(&filter.source_interface)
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
}
