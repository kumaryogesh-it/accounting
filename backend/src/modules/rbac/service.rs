use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError};
use crate::modules::rbac::model::{Permission, Role, RoleWithPermissions};

pub struct RbacService;

impl RbacService {
    /// Returns all effective permission codes for the user in the current tenant (and optional org).
    pub async fn get_effective_permissions(
        pool: &PgPool,
        ctx: &AuthContext,
        organization_id: Option<Uuid>,
    ) -> Result<Vec<String>, AppError> {
        let perms: Vec<String> = if ctx.is_super_admin {
            sqlx::query_scalar("SELECT code FROM permissions ORDER BY code")
                .fetch_all(pool)
                .await?
        } else {
            // If a per-organization role override exists, use it; otherwise fall back to tenant role.
            let org_role_id: Option<Uuid> = if let Some(org_id) = organization_id {
                sqlx::query_scalar(
                    r#"
                    SELECT role_id
                    FROM user_organization_roles
                    WHERE tenant_id = $1 AND organization_id = $2 AND user_id = $3
                    "#,
                )
                .bind(ctx.tenant_id)
                .bind(org_id)
                .bind(ctx.user_id)
                .fetch_optional(pool)
                .await?
            } else {
                None
            };

            if let Some(role_id) = org_role_id {
                sqlx::query_scalar(
                    r#"
                    SELECT DISTINCT p.code
                    FROM role_permissions rp
                    JOIN permissions p ON p.id = rp.permission_id
                    WHERE rp.role_id = $1
                    ORDER BY p.code
                    "#,
                )
                .bind(role_id)
                .fetch_all(pool)
                .await?
            } else {
                sqlx::query_scalar(
                    r#"
                    SELECT DISTINCT p.code
                    FROM tenant_users tu
                    JOIN role_permissions rp ON rp.role_id = tu.role_id
                    JOIN permissions p ON p.id = rp.permission_id
                    WHERE tu.tenant_id = $1 AND tu.user_id = $2 AND tu.status = 'active'
                    ORDER BY p.code
                    "#,
                )
                .bind(ctx.tenant_id)
                .bind(ctx.user_id)
                .fetch_all(pool)
                .await?
            }
        };

        // Intersect with scoped MCP token scopes when present
        let filtered = match &ctx.token_scopes {
            None => perms,
            Some(scopes) if scopes.iter().any(|s| s == "*") => perms,
            Some(scopes) => perms
                .into_iter()
                .filter(|p| scopes.iter().any(|s| s == p))
                .collect(),
        };

        Ok(filtered)
    }

    /// Enforces both token scope (if MCP token) and RBAC permission for the tenant/organization.
    pub async fn require_permission(
        pool: &PgPool,
        ctx: &AuthContext,
        organization_id: Option<Uuid>,
        permission: &str,
    ) -> Result<(), AppError> {
        if !ctx.token_allows_scope(permission) {
            return Err(AppError::Forbidden(format!(
                "MCP token lacks required scope '{}'",
                permission
            )));
        }

        if let Some(org_id) = organization_id {
            if !ctx.token_allows_organization(org_id) {
                return Err(AppError::Forbidden(
                    "Token is not authorized for the requested organization".to_string(),
                ));
            }
            if !ctx.is_super_admin {
                let owns_org: Option<Uuid> = sqlx::query_scalar(
                    "SELECT id FROM organizations WHERE id = $1 AND tenant_id = $2",
                )
                .bind(org_id)
                .bind(ctx.tenant_id)
                .fetch_optional(pool)
                .await?;
                if owns_org.is_none() {
                    return Err(AppError::NotFound("Organization not found".to_string()));
                }
            }
        }

        if ctx.is_super_admin {
            return Ok(());
        }

        let effective = Self::get_effective_permissions(pool, ctx, organization_id).await?;
        if effective.iter().any(|p| p == permission) {
            Ok(())
        } else {
            Err(AppError::Forbidden(format!(
                "Missing required permission '{}'",
                permission
            )))
        }
    }

    pub async fn list_roles(
        pool: &PgPool,
        ctx: &AuthContext,
    ) -> Result<Vec<RoleWithPermissions>, AppError> {
        Self::require_permission(pool, ctx, None, "role:read").await?;

        let roles = sqlx::query_as::<_, Role>(
            r#"
            SELECT id, tenant_id, name, slug, description, is_system, created_at
            FROM roles
            WHERE tenant_id IS NULL OR tenant_id = $1
            ORDER BY is_system DESC, name ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .fetch_all(pool)
        .await?;

        let mut result = Vec::with_capacity(roles.len());
        for role in roles {
            let permissions: Vec<String> = sqlx::query_scalar(
                r#"
                SELECT p.code
                FROM role_permissions rp
                JOIN permissions p ON p.id = rp.permission_id
                WHERE rp.role_id = $1
                ORDER BY p.code
                "#,
            )
            .bind(role.id)
            .fetch_all(pool)
            .await?;

            result.push(RoleWithPermissions { role, permissions });
        }

        Ok(result)
    }

    pub async fn list_permissions(
        pool: &PgPool,
        ctx: &AuthContext,
    ) -> Result<Vec<Permission>, AppError> {
        Self::require_permission(pool, ctx, None, "role:read").await?;

        let permissions = sqlx::query_as::<_, Permission>(
            "SELECT id, code, module, description FROM permissions ORDER BY module, code",
        )
        .fetch_all(pool)
        .await?;

        Ok(permissions)
    }
}
