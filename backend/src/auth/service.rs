use chrono::{DateTime, Duration, Utc};
use rand::{distributions::Alphanumeric, Rng};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::auth::{
    jwt::{decode_access_token, encode_access_token},
    password::{hash_password, verify_password},
};
use crate::common::{
    context::{AuthContext, SourceInterface},
    error::AppError,
};
use crate::config::AppConfig;
use crate::modules::{
    audit::{model::AuditEvent, service::AuditService},
    demo::service::DemoCompanyService,
    rbac::service::RbacService,
    tenants::model::Tenant,
    users::model::UserProfile,
};

const ORG_ADMIN_ROLE_ID: &str = "00000000-0000-0000-0000-000000000002";

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct RegisterRequest {
    #[validate(email)]
    pub email: String,
    #[validate(length(min = 8, max = 128))]
    pub password: String,
    #[validate(length(min = 2, max = 255))]
    pub full_name: String,
    #[validate(length(min = 2, max = 255))]
    pub tenant_name: String,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct LoginRequest {
    #[validate(email)]
    pub email: String,
    #[validate(length(min = 1))]
    pub password: String,
    pub tenant_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct RefreshRequest {
    pub refresh_token: String,
    pub tenant_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct LogoutRequest {
    pub refresh_token: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: i64,
    pub user: UserProfile,
    pub tenant: Tenant,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MeResponse {
    pub user: UserProfile,
    pub tenant: Tenant,
    pub permissions: Vec<String>,
    pub available_tenants: Vec<TenantSummary>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct TenantSummary {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub role_slug: String,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct CreateMcpTokenRequest {
    #[validate(length(min = 2, max = 255))]
    pub name: String,
    pub scopes: Vec<String>,
    pub allowed_organization_ids: Option<Vec<Uuid>>,
    #[serde(default)]
    pub is_service_account: bool,
    pub expires_in_days: Option<i64>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct McpTokenRecord {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub token_prefix: String,
    pub scopes: Vec<String>,
    pub allowed_organization_ids: Option<Vec<Uuid>>,
    pub is_service_account: bool,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CreateMcpTokenResponse {
    pub token: McpTokenRecord,
    /// Returned once upon creation; never stored or retrievable in plaintext later.
    pub plaintext_token: String,
}

#[derive(sqlx::FromRow)]
struct RefreshTokenRow {
    id: Uuid,
    user_id: Uuid,
    expires_at: DateTime<Utc>,
    revoked_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct McpAuthRow {
    id: Uuid,
    tenant_id: Uuid,
    user_id: Uuid,
    scopes: Vec<String>,
    allowed_organization_ids: Option<Vec<Uuid>>,
    expires_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
    name: String,
    email: String,
    is_active: bool,
    is_super_admin: bool,
}

pub struct AuthService;

impl AuthService {
    pub async fn register(
        pool: &PgPool,
        config: &AppConfig,
        req: RegisterRequest,
        source: SourceInterface,
    ) -> Result<AuthResponse, AppError> {
        req.validate()?;
        let email = req.email.trim().to_lowercase();
        let password_hash = hash_password(&req.password)?;

        let mut tx = pool.begin().await?;

        let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
            .bind(&email)
            .fetch_optional(&mut *tx)
            .await?;
        if exists.is_some() {
            return Err(AppError::Conflict(
                "An account with this email already exists".to_string(),
            ));
        }

        let user = sqlx::query_as::<_, UserProfile>(
            r#"
            INSERT INTO users (email, password_hash, full_name)
            VALUES ($1, $2, $3)
            RETURNING id, email, full_name, preferred_language, is_active, is_super_admin, last_login_at, created_at
            "#,
        )
        .bind(&email)
        .bind(&password_hash)
        .bind(req.full_name.trim())
        .fetch_one(&mut *tx)
        .await?;

        let base_slug = slugify(&req.tenant_name);
        let suffix: String = rand::thread_rng()
            .sample_iter(&Alphanumeric)
            .take(6)
            .map(char::from)
            .collect::<String>()
            .to_lowercase();
        let slug = format!("{}-{}", base_slug, suffix);

        let tenant = sqlx::query_as::<_, Tenant>(
            r#"
            INSERT INTO tenants (name, slug)
            VALUES ($1, $2)
            RETURNING id, name, slug, status, plan, settings, created_at, updated_at
            "#,
        )
        .bind(req.tenant_name.trim())
        .bind(&slug)
        .fetch_one(&mut *tx)
        .await?;

        let role_id = Uuid::parse_str(ORG_ADMIN_ROLE_ID)
            .map_err(|e| AppError::Internal(format!("Invalid role UUID: {}", e)))?;

        sqlx::query(
            r#"
            INSERT INTO tenant_users (tenant_id, user_id, role_id, status)
            VALUES ($1, $2, $3, 'active')
            "#,
        )
        .bind(tenant.id)
        .bind(user.id)
        .bind(role_id)
        .execute(&mut *tx)
        .await?;

        DemoCompanyService::assign_user_to_demo_tenant_tx(&mut tx, user.id).await?;

        let refresh_plaintext = generate_random_token("rt", 48);
        let refresh_hash = sha256_hex(&refresh_plaintext);
        let refresh_expires = Utc::now() + Duration::seconds(config.jwt_refresh_ttl_seconds);

        sqlx::query(
            "INSERT INTO refresh_tokens (user_id, token_hash, expires_at) VALUES ($1, $2, $3)",
        )
        .bind(user.id)
        .bind(&refresh_hash)
        .bind(refresh_expires)
        .execute(&mut *tx)
        .await?;

        let ctx = AuthContext {
            user_id: user.id,
            tenant_id: tenant.id,
            email: user.email.clone(),
            is_super_admin: user.is_super_admin,
            source_interface: source,
            mcp_token_id: None,
            mcp_client_name: None,
            token_scopes: None,
            allowed_organization_ids: None,
            ip_address: None,
            request_id: None,
        };

        AuditService::record(
            &mut *tx,
            &ctx,
            AuditEvent {
                organization_id: None,
                action: "auth.registered",
                resource_type: "tenant",
                resource_id: Some(tenant.id),
                previous_values: None,
                new_values: Some(json!({ "email": user.email, "tenant_slug": tenant.slug })),
            },
        )
        .await?;

        tx.commit().await?;

        let permissions = RbacService::get_effective_permissions(pool, &ctx, None).await?;
        let access_token = encode_access_token(
            &config.jwt_secret,
            config.jwt_access_ttl_seconds,
            user.id,
            tenant.id,
            &user.email,
            user.is_super_admin,
        )?;

        Ok(AuthResponse {
            access_token,
            refresh_token: refresh_plaintext,
            token_type: "Bearer".to_string(),
            expires_in: config.jwt_access_ttl_seconds,
            user,
            tenant,
            permissions,
        })
    }

    pub async fn login(
        pool: &PgPool,
        config: &AppConfig,
        req: LoginRequest,
        source: SourceInterface,
    ) -> Result<AuthResponse, AppError> {
        req.validate()?;
        let email = req.email.trim().to_lowercase();

        let row: Option<(UserProfile, String)> = sqlx::query_as::<_, (Uuid, String, String, String, bool, bool, Option<DateTime<Utc>>, DateTime<Utc>, String)>(
            r#"
            SELECT id, email, full_name, preferred_language, is_active, is_super_admin, last_login_at, created_at, password_hash
            FROM users
            WHERE email = $1
            "#,
        )
        .bind(&email)
        .fetch_optional(pool)
        .await?
        .map(|r| {
            (
                UserProfile {
                    id: r.0,
                    email: r.1,
                    full_name: r.2,
                    preferred_language: r.3,
                    is_active: r.4,
                    is_super_admin: r.5,
                    last_login_at: r.6,
                    created_at: r.7,
                },
                r.8,
            )
        });

        let (user, password_hash) =
            row.ok_or_else(|| AppError::Unauthorized("Invalid email or password".to_string()))?;

        if !user.is_active {
            return Err(AppError::Forbidden("User account is disabled".to_string()));
        }

        if !verify_password(&req.password, &password_hash)? {
            return Err(AppError::Unauthorized(
                "Invalid email or password".to_string(),
            ));
        }

        let tenant = resolve_user_tenant(pool, user.id, req.tenant_id).await?;

        sqlx::query("UPDATE users SET last_login_at = NOW() WHERE id = $1")
            .bind(user.id)
            .execute(pool)
            .await?;

        let refresh_plaintext = generate_random_token("rt", 48);
        let refresh_hash = sha256_hex(&refresh_plaintext);
        let refresh_expires = Utc::now() + Duration::seconds(config.jwt_refresh_ttl_seconds);

        sqlx::query(
            "INSERT INTO refresh_tokens (user_id, token_hash, expires_at) VALUES ($1, $2, $3)",
        )
        .bind(user.id)
        .bind(&refresh_hash)
        .bind(refresh_expires)
        .execute(pool)
        .await?;

        let ctx = AuthContext {
            user_id: user.id,
            tenant_id: tenant.id,
            email: user.email.clone(),
            is_super_admin: user.is_super_admin,
            source_interface: source,
            mcp_token_id: None,
            mcp_client_name: None,
            token_scopes: None,
            allowed_organization_ids: None,
            ip_address: None,
            request_id: None,
        };

        AuditService::record(
            pool,
            &ctx,
            AuditEvent {
                organization_id: None,
                action: "auth.logged_in",
                resource_type: "user",
                resource_id: Some(user.id),
                previous_values: None,
                new_values: None,
            },
        )
        .await?;

        let permissions = RbacService::get_effective_permissions(pool, &ctx, None).await?;
        let access_token = encode_access_token(
            &config.jwt_secret,
            config.jwt_access_ttl_seconds,
            user.id,
            tenant.id,
            &user.email,
            user.is_super_admin,
        )?;

        Ok(AuthResponse {
            access_token,
            refresh_token: refresh_plaintext,
            token_type: "Bearer".to_string(),
            expires_in: config.jwt_access_ttl_seconds,
            user,
            tenant,
            permissions,
        })
    }

    pub async fn refresh(
        pool: &PgPool,
        config: &AppConfig,
        req: RefreshRequest,
    ) -> Result<AuthResponse, AppError> {
        let token_hash = sha256_hex(&req.refresh_token);
        let mut tx = pool.begin().await?;

        let existing = sqlx::query_as::<_, RefreshTokenRow>(
            "SELECT id, user_id, expires_at, revoked_at FROM refresh_tokens WHERE token_hash = $1 FOR UPDATE",
        )
        .bind(&token_hash)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::Unauthorized("Invalid refresh token".to_string()))?;

        if existing.revoked_at.is_some() || existing.expires_at < Utc::now() {
            return Err(AppError::Unauthorized(
                "Refresh token has expired or been revoked".to_string(),
            ));
        }

        sqlx::query("UPDATE refresh_tokens SET revoked_at = NOW() WHERE id = $1")
            .bind(existing.id)
            .execute(&mut *tx)
            .await?;

        let new_refresh = generate_random_token("rt", 48);
        let new_hash = sha256_hex(&new_refresh);
        let new_expires = Utc::now() + Duration::seconds(config.jwt_refresh_ttl_seconds);

        sqlx::query(
            "INSERT INTO refresh_tokens (user_id, token_hash, expires_at) VALUES ($1, $2, $3)",
        )
        .bind(existing.user_id)
        .bind(&new_hash)
        .bind(new_expires)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        let user_id = existing.user_id;

        let user = sqlx::query_as::<_, UserProfile>(
            r#"
            SELECT id, email, full_name, preferred_language, is_active, is_super_admin, last_login_at, created_at
            FROM users WHERE id = $1
            "#,
        )
        .bind(user_id)
        .fetch_one(pool)
        .await?;

        if !user.is_active {
            return Err(AppError::Forbidden("User account is disabled".to_string()));
        }

        let tenant = resolve_user_tenant(pool, user.id, req.tenant_id).await?;
        let ctx = AuthContext {
            user_id: user.id,
            tenant_id: tenant.id,
            email: user.email.clone(),
            is_super_admin: user.is_super_admin,
            source_interface: SourceInterface::RestApi,
            mcp_token_id: None,
            mcp_client_name: None,
            token_scopes: None,
            allowed_organization_ids: None,
            ip_address: None,
            request_id: None,
        };

        let permissions = RbacService::get_effective_permissions(pool, &ctx, None).await?;
        let access_token = encode_access_token(
            &config.jwt_secret,
            config.jwt_access_ttl_seconds,
            user.id,
            tenant.id,
            &user.email,
            user.is_super_admin,
        )?;

        Ok(AuthResponse {
            access_token,
            refresh_token: new_refresh,
            token_type: "Bearer".to_string(),
            expires_in: config.jwt_access_ttl_seconds,
            user,
            tenant,
            permissions,
        })
    }

    pub async fn logout(pool: &PgPool, req: LogoutRequest) -> Result<(), AppError> {
        let token_hash = sha256_hex(&req.refresh_token);
        sqlx::query(
            "UPDATE refresh_tokens SET revoked_at = NOW() WHERE token_hash = $1 AND revoked_at IS NULL",
        )
        .bind(&token_hash)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn me(pool: &PgPool, ctx: &AuthContext) -> Result<MeResponse, AppError> {
        let user = sqlx::query_as::<_, UserProfile>(
            r#"
            SELECT id, email, full_name, preferred_language, is_active, is_super_admin, last_login_at, created_at
            FROM users WHERE id = $1
            "#,
        )
        .bind(ctx.user_id)
        .fetch_one(pool)
        .await?;

        let tenant = sqlx::query_as::<_, Tenant>(
            "SELECT id, name, slug, status, plan, settings, created_at, updated_at FROM tenants WHERE id = $1",
        )
        .bind(ctx.tenant_id)
        .fetch_one(pool)
        .await?;

        let available_tenants = sqlx::query_as::<_, TenantSummary>(
            r#"
            SELECT t.id, t.name, t.slug, r.slug AS role_slug
            FROM tenant_users tu
            JOIN tenants t ON t.id = tu.tenant_id
            JOIN roles r ON r.id = tu.role_id
            WHERE tu.user_id = $1 AND tu.status = 'active'
            ORDER BY t.name ASC
            "#,
        )
        .bind(ctx.user_id)
        .fetch_all(pool)
        .await?;

        let permissions = RbacService::get_effective_permissions(pool, ctx, None).await?;

        Ok(MeResponse {
            user,
            tenant,
            permissions,
            available_tenants,
        })
    }

    pub async fn create_mcp_token(
        pool: &PgPool,
        ctx: &AuthContext,
        req: CreateMcpTokenRequest,
    ) -> Result<CreateMcpTokenResponse, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, None, "mcp_token:manage").await?;

        if req.scopes.is_empty() {
            return Err(AppError::Validation(
                "At least one scope must be specified for an MCP token".to_string(),
            ));
        }

        let plaintext = generate_random_token("mcp", 40);
        let prefix: String = plaintext.chars().take(12).collect();
        let token_hash = sha256_hex(&plaintext);
        let expires_at = req
            .expires_in_days
            .map(|days| Utc::now() + Duration::days(days));

        let mut tx = pool.begin().await?;

        let record = sqlx::query_as::<_, McpTokenRecord>(
            r#"
            INSERT INTO mcp_tokens (
                tenant_id, user_id, name, token_prefix, token_hash, scopes,
                allowed_organization_ids, is_service_account, expires_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id, tenant_id, user_id, name, token_prefix, scopes,
                      allowed_organization_ids, is_service_account, expires_at,
                      revoked_at, last_used_at, created_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(ctx.user_id)
        .bind(req.name.trim())
        .bind(&prefix)
        .bind(&token_hash)
        .bind(&req.scopes)
        .bind(&req.allowed_organization_ids)
        .bind(req.is_service_account)
        .bind(expires_at)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: None,
                action: "mcp_token.created",
                resource_type: "mcp_token",
                resource_id: Some(record.id),
                previous_values: None,
                new_values: Some(json!({
                    "name": record.name,
                    "scopes": record.scopes,
                    "is_service_account": record.is_service_account
                })),
            },
        )
        .await?;

        tx.commit().await?;

        Ok(CreateMcpTokenResponse {
            token: record,
            plaintext_token: plaintext,
        })
    }

    pub async fn list_mcp_tokens(
        pool: &PgPool,
        ctx: &AuthContext,
    ) -> Result<Vec<McpTokenRecord>, AppError> {
        RbacService::require_permission(pool, ctx, None, "mcp_token:read").await?;

        let tokens = sqlx::query_as::<_, McpTokenRecord>(
            r#"
            SELECT id, tenant_id, user_id, name, token_prefix, scopes,
                   allowed_organization_ids, is_service_account, expires_at,
                   revoked_at, last_used_at, created_at
            FROM mcp_tokens
            WHERE tenant_id = $1
            ORDER BY created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .fetch_all(pool)
        .await?;

        Ok(tokens)
    }

    pub async fn revoke_mcp_token(
        pool: &PgPool,
        ctx: &AuthContext,
        token_id: Uuid,
    ) -> Result<(), AppError> {
        RbacService::require_permission(pool, ctx, None, "mcp_token:manage").await?;

        let mut tx = pool.begin().await?;
        let res = sqlx::query(
            r#"
            UPDATE mcp_tokens
            SET revoked_at = NOW()
            WHERE id = $1 AND tenant_id = $2 AND revoked_at IS NULL
            "#,
        )
        .bind(token_id)
        .bind(ctx.tenant_id)
        .execute(&mut *tx)
        .await?;

        if res.rows_affected() == 0 {
            return Err(AppError::NotFound(
                "Active MCP token not found in current tenant".to_string(),
            ));
        }

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: None,
                action: "mcp_token.revoked",
                resource_type: "mcp_token",
                resource_id: Some(token_id),
                previous_values: None,
                new_values: Some(json!({ "revoked": true })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(())
    }

    /// Authenticates either a JWT access token or a scoped `mcp_` token.
    pub async fn authenticate_bearer(
        pool: &PgPool,
        config: &AppConfig,
        bearer: &str,
        source: SourceInterface,
        mcp_client_name: Option<String>,
        ip_address: Option<String>,
        request_id: Option<String>,
    ) -> Result<AuthContext, AppError> {
        if bearer.starts_with("mcp_") {
            let token_hash = sha256_hex(bearer);
            let row = sqlx::query_as::<_, McpAuthRow>(
                r#"
                SELECT m.id, m.tenant_id, m.user_id, m.scopes, m.allowed_organization_ids,
                       m.expires_at, m.revoked_at, m.name, u.email, u.is_active, u.is_super_admin
                FROM mcp_tokens m
                JOIN users u ON u.id = m.user_id
                WHERE m.token_hash = $1
                "#,
            )
            .bind(&token_hash)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AppError::Unauthorized("Invalid MCP token".to_string()))?;

            if !row.is_active {
                return Err(AppError::Forbidden("User account is disabled".to_string()));
            }
            if row.revoked_at.is_some() {
                return Err(AppError::Unauthorized(
                    "MCP token has been revoked".to_string(),
                ));
            }
            if let Some(exp) = row.expires_at {
                if exp < Utc::now() {
                    return Err(AppError::Unauthorized("MCP token has expired".to_string()));
                }
            }

            let _ = sqlx::query("UPDATE mcp_tokens SET last_used_at = NOW() WHERE id = $1")
                .bind(row.id)
                .execute(pool)
                .await;

            Ok(AuthContext {
                user_id: row.user_id,
                tenant_id: row.tenant_id,
                email: row.email,
                is_super_admin: row.is_super_admin,
                source_interface: source,
                mcp_token_id: Some(row.id),
                mcp_client_name: mcp_client_name.or(Some(row.name)),
                token_scopes: Some(row.scopes),
                allowed_organization_ids: row.allowed_organization_ids,
                ip_address,
                request_id,
            })
        } else {
            let claims = decode_access_token(&config.jwt_secret, bearer)?;
            Ok(AuthContext {
                user_id: claims.sub,
                tenant_id: claims.tenant_id,
                email: claims.email,
                is_super_admin: claims.is_super_admin,
                source_interface: source,
                mcp_token_id: None,
                mcp_client_name,
                token_scopes: None,
                allowed_organization_ids: None,
                ip_address,
                request_id,
            })
        }
    }
}

async fn resolve_user_tenant(
    pool: &PgPool,
    user_id: Uuid,
    requested_tenant_id: Option<Uuid>,
) -> Result<Tenant, AppError> {
    let tenant = match requested_tenant_id {
        Some(tid) => {
            sqlx::query_as::<_, Tenant>(
                r#"
                SELECT t.id, t.name, t.slug, t.status, t.plan, t.settings, t.created_at, t.updated_at
                FROM tenant_users tu
                JOIN tenants t ON t.id = tu.tenant_id
                WHERE tu.user_id = $1 AND tu.tenant_id = $2 AND tu.status = 'active' AND t.status = 'active'
                "#,
            )
            .bind(user_id)
            .bind(tid)
            .fetch_optional(pool)
            .await?
        }
        None => {
            sqlx::query_as::<_, Tenant>(
                r#"
                SELECT t.id, t.name, t.slug, t.status, t.plan, t.settings, t.created_at, t.updated_at
                FROM tenant_users tu
                JOIN tenants t ON t.id = tu.tenant_id
                WHERE tu.user_id = $1 AND tu.status = 'active' AND t.status = 'active'
                ORDER BY (t.slug = 'demo-sandbox') ASC, tu.created_at ASC
                LIMIT 1
                "#,
            )
            .bind(user_id)
            .fetch_optional(pool)
            .await?
        }
    };

    tenant
        .ok_or_else(|| AppError::Forbidden("User does not belong to an active tenant".to_string()))
}

pub fn generate_random_token(prefix: &str, len: usize) -> String {
    let body: String = rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(len)
        .map(char::from)
        .collect();
    format!("{}_{}", prefix, body)
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

fn slugify(input: &str) -> String {
    let s: String = input
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = s.trim_matches('-');
    if trimmed.is_empty() {
        "tenant".to_string()
    } else {
        trimmed.chars().take(40).collect()
    }
}
