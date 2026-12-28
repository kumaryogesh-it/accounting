use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;
use validator::Validate;

use crate::auth::password::hash_password;
use crate::common::{context::AuthContext, error::AppError};
use crate::modules::{
    audit::{model::AuditEvent, service::AuditService},
    demo::service::DemoCompanyService,
    rbac::service::RbacService,
    tenants::model::{AddTenantMemberRequest, Tenant, TenantMember, UpdateTenantRequest},
};

pub struct TenantService;

impl TenantService {
    pub async fn get_current(pool: &PgPool, ctx: &AuthContext) -> Result<Tenant, AppError> {
        RbacService::require_permission(pool, ctx, None, "tenant:read").await?;

        sqlx::query_as::<_, Tenant>(
            "SELECT id, name, slug, status, plan, settings, created_at, updated_at FROM tenants WHERE id = $1",
        )
        .bind(ctx.tenant_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Tenant not found".to_string()))
    }

    pub async fn update_current(
        pool: &PgPool,
        ctx: &AuthContext,
        req: UpdateTenantRequest,
    ) -> Result<Tenant, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, None, "tenant:update").await?;

        let mut tx = pool.begin().await?;

        let previous = sqlx::query_as::<_, Tenant>(
            "SELECT id, name, slug, status, plan, settings, created_at, updated_at FROM tenants WHERE id = $1 FOR UPDATE",
        )
        .bind(ctx.tenant_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Tenant not found".to_string()))?;

        let new_name = req.name.unwrap_or_else(|| previous.name.clone());
        let new_settings = req.settings.unwrap_or_else(|| previous.settings.clone());

        let updated = sqlx::query_as::<_, Tenant>(
            r#"
            UPDATE tenants
            SET name = $2, settings = $3
            WHERE id = $1
            RETURNING id, name, slug, status, plan, settings, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(&new_name)
        .bind(&new_settings)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: None,
                action: "tenant.updated",
                resource_type: "tenant",
                resource_id: Some(updated.id),
                previous_values: Some(
                    json!({ "name": previous.name, "settings": previous.settings }),
                ),
                new_values: Some(json!({ "name": updated.name, "settings": updated.settings })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(updated)
    }

    pub async fn list_members(
        pool: &PgPool,
        ctx: &AuthContext,
    ) -> Result<Vec<TenantMember>, AppError> {
        RbacService::require_permission(pool, ctx, None, "tenant:read").await?;

        let members = sqlx::query_as::<_, TenantMember>(
            r#"
            SELECT tu.id, tu.tenant_id, tu.user_id, u.email, u.full_name,
                   tu.role_id, r.slug AS role_slug, r.name AS role_name,
                   tu.status, tu.created_at
            FROM tenant_users tu
            JOIN users u ON u.id = tu.user_id
            JOIN roles r ON r.id = tu.role_id
            WHERE tu.tenant_id = $1
            ORDER BY tu.created_at ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .fetch_all(pool)
        .await?;

        Ok(members)
    }

    pub async fn add_member(
        pool: &PgPool,
        ctx: &AuthContext,
        req: AddTenantMemberRequest,
    ) -> Result<TenantMember, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, None, "tenant:manage_users").await?;

        let email = req.email.trim().to_lowercase();
        let mut tx = pool.begin().await?;

        // Resolve role within system or current tenant
        let role_id: Uuid = sqlx::query_scalar(
            r#"
            SELECT id FROM roles
            WHERE slug = $1 AND (tenant_id IS NULL OR tenant_id = $2)
            ORDER BY tenant_id NULLS LAST
            LIMIT 1
            "#,
        )
        .bind(&req.role_slug)
        .bind(ctx.tenant_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::Validation(format!("Unknown role slug '{}'", req.role_slug)))?;

        if req.role_slug == "super_admin" && !ctx.is_super_admin {
            return Err(AppError::Forbidden(
                "Only super administrators can assign super_admin role".to_string(),
            ));
        }

        // Find existing user or create one
        let existing_user_id: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
                .bind(&email)
                .fetch_optional(&mut *tx)
                .await?;

        let user_id = match existing_user_id {
            Some(id) => id,
            None => {
                let full_name = req.full_name.as_deref().ok_or_else(|| {
                    AppError::Validation(
                        "full_name is required when creating a new user".to_string(),
                    )
                })?;
                let password = req.password.as_deref().ok_or_else(|| {
                    AppError::Validation(
                        "password is required when creating a new user".to_string(),
                    )
                })?;
                let password_hash = hash_password(password)?;
                sqlx::query_scalar(
                    r#"
                    INSERT INTO users (email, password_hash, full_name)
                    VALUES ($1, $2, $3)
                    RETURNING id
                    "#,
                )
                .bind(&email)
                .bind(&password_hash)
                .bind(full_name)
                .fetch_one(&mut *tx)
                .await?
            }
        };

        let existing_membership: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM tenant_users WHERE tenant_id = $1 AND user_id = $2")
                .bind(ctx.tenant_id)
                .bind(user_id)
                .fetch_optional(&mut *tx)
                .await?;

        if existing_membership.is_some() {
            return Err(AppError::Conflict(
                "User is already a member of this tenant".to_string(),
            ));
        }

        let membership_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO tenant_users (tenant_id, user_id, role_id, status)
            VALUES ($1, $2, $3, 'active')
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(user_id)
        .bind(role_id)
        .fetch_one(&mut *tx)
        .await?;

        DemoCompanyService::assign_user_to_demo_tenant_tx(&mut tx, user_id).await?;

        let member = sqlx::query_as::<_, TenantMember>(
            r#"
            SELECT tu.id, tu.tenant_id, tu.user_id, u.email, u.full_name,
                   tu.role_id, r.slug AS role_slug, r.name AS role_name,
                   tu.status, tu.created_at
            FROM tenant_users tu
            JOIN users u ON u.id = tu.user_id
            JOIN roles r ON r.id = tu.role_id
            WHERE tu.id = $1
            "#,
        )
        .bind(membership_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: None,
                action: "tenant.member_added",
                resource_type: "tenant_user",
                resource_id: Some(member.id),
                previous_values: None,
                new_values: Some(json!({
                    "user_id": member.user_id,
                    "email": member.email,
                    "role_slug": member.role_slug
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(member)
    }
}
