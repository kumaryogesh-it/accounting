use chrono::{Duration, Utc};
use rust_decimal::Decimal;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

use crate::common::{
    context::{AuthContext, SourceInterface},
    crypto::{decrypt_secret, encrypt_secret, generate_random_urlsafe, pkce_code_challenge},
    error::AppError,
    pagination::PaginationParams,
};
use crate::modules::{
    accounts_payable::{
        model::{BillLineInput, CreateBillRequest, CreateSupplierRequest},
        service::AccountsPayableService,
    },
    accounts_receivable::{
        model::{CreateCustomerRequest, CreateInvoiceRequest, InvoiceLineInput},
        service::AccountsReceivableService,
    },
    audit::{model::AuditEvent, service::AuditService},
    chart_of_accounts::{
        model::{AccountFilter, CreateAccountRequest},
        service::ChartOfAccountsService,
    },
    integrations::{
        connector::{url_encode, ResolvedCredentials},
        model::{
            AuthorizeUrlRequest, AuthorizeUrlResponse, ConnectIntegrationRequest, ConnectionHealth,
            ExternalJournalLine, IntegrationCredentialSummary, IntegrationDetail,
            IntegrationMapping, IntegrationProvider, IntegrationRecord, IntegrationSyncJob,
            IntegrationSyncLog, OAuthCallbackRequest, ProviderCatalogEntry, RemoteReadRequest,
            RemoteReadResponse, RemoteWriteRequest, RemoteWriteResponse, RunSyncRequest,
            UpdateAiPermissionsRequest, UpsertMappingRequest, WriteAccountPayload,
            WriteBillPayload, WriteInvoicePayload, WriteJournalPayload, WriteLineInput,
        },
        providers::{connector_for, exchange_oauth_code, provider_catalog, refresh_oauth_token},
    },
    journal_entries::{
        model::{CreateJournalRequest, JournalLineInput},
        service::JournalService,
    },
    rbac::service::RbacService,
};

#[derive(sqlx::FromRow)]
struct CredentialRow {
    client_id: Option<String>,
    client_secret_enc: Option<String>,
    access_token_enc: Option<String>,
    refresh_token_enc: Option<String>,
    token_type: String,
    expires_at: Option<chrono::DateTime<Utc>>,
    scopes: Value,
    extra_headers: Value,
    oauth_state: Option<String>,
    code_verifier_enc: Option<String>,
}

pub struct IntegrationService;

impl IntegrationService {
    pub fn list_providers() -> Vec<ProviderCatalogEntry> {
        provider_catalog()
    }

    async fn load_integration(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        integration_id: Uuid,
    ) -> Result<IntegrationRecord, AppError> {
        sqlx::query_as::<_, IntegrationRecord>(
            r#"
            SELECT id, tenant_id, organization_id, provider, display_name, environment,
                   api_base_url, external_realm_id, status, ai_read_enabled, ai_write_enabled,
                   config, last_sync_at, last_error, created_by, created_at, updated_at
            FROM integrations
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(integration_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Integration not found in this organization".into()))
    }

    fn is_llm_caller(ctx: &AuthContext) -> bool {
        matches!(
            ctx.source_interface,
            SourceInterface::McpHttp | SourceInterface::McpStdio
        )
    }

    fn enforce_ai_gate(integration: &IntegrationRecord, is_write: bool) -> Result<(), AppError> {
        if is_write && !integration.ai_write_enabled {
            return Err(AppError::Forbidden(
                "LLM/MCP write access is disabled for this integration. Grant 'Allow LLM Write' in Integrations settings."
                    .to_string(),
            ));
        }
        if !is_write && !integration.ai_read_enabled {
            return Err(AppError::Forbidden(
                "LLM/MCP read access is disabled for this integration. Grant 'Allow LLM Read' in Integrations settings."
                    .to_string(),
            ));
        }
        Ok(())
    }

    async fn resolve_credentials(
        pool: &PgPool,
        integration: &IntegrationRecord,
    ) -> Result<ResolvedCredentials, AppError> {
        let provider = IntegrationProvider::parse(&integration.provider)?;
        let row = sqlx::query_as::<_, CredentialRow>(
            r#"
            SELECT client_id, client_secret_enc, access_token_enc, refresh_token_enc,
                   token_type, expires_at, scopes, extra_headers, oauth_state, code_verifier_enc
            FROM integration_credentials
            WHERE integration_id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(integration.id)
        .bind(integration.tenant_id)
        .bind(integration.organization_id)
        .fetch_optional(pool)
        .await?;

        let mut client_id = None;
        let mut client_secret = None;
        let mut access_token = None;
        let mut refresh_token = None;
        let mut expires_at = None;
        let mut extra_headers = HashMap::new();

        if let Some(r) = row {
            client_id = r.client_id;
            if let Some(enc) = &r.client_secret_enc {
                client_secret = Some(decrypt_secret(enc)?);
            }
            if let Some(enc) = &r.access_token_enc {
                access_token = Some(decrypt_secret(enc)?);
            }
            if let Some(enc) = &r.refresh_token_enc {
                refresh_token = Some(decrypt_secret(enc)?);
            }
            expires_at = r.expires_at;
            if let Some(map) = r.extra_headers.as_object() {
                for (k, v) in map {
                    if let Some(s) = v.as_str() {
                        extra_headers.insert(k.clone(), s.to_string());
                    }
                }
            }
        }

        // Transparently refresh expired OAuth tokens if refresh_token + client_id exist
        if let (Some(exp), Some(rt), Some(cid)) =
            (expires_at, refresh_token.clone(), client_id.clone())
        {
            if exp <= Utc::now() + Duration::seconds(60) {
                let connector = connector_for(provider);
                let token_url = integration
                    .config
                    .get("token_url_override")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| connector.metadata().token_url);
                if let Ok(refreshed) =
                    refresh_oauth_token(&token_url, &cid, client_secret.as_deref(), &rt).await
                {
                    let new_at_enc = encrypt_secret(&refreshed.access_token);
                    let new_rt = refreshed.refresh_token.unwrap_or(rt);
                    let new_rt_enc = encrypt_secret(&new_rt);
                    let new_exp = refreshed
                        .expires_in
                        .map(|secs| Utc::now() + Duration::seconds(secs));
                    sqlx::query(
                        r#"
                        UPDATE integration_credentials
                        SET access_token_enc = $1, refresh_token_enc = $2, expires_at = $3
                        WHERE integration_id = $4
                        "#,
                    )
                    .bind(new_at_enc)
                    .bind(new_rt_enc)
                    .bind(new_exp)
                    .bind(integration.id)
                    .execute(pool)
                    .await?;
                    access_token = Some(refreshed.access_token);
                    refresh_token = Some(new_rt);
                    expires_at = new_exp;
                }
            }
        }

        Ok(ResolvedCredentials {
            provider,
            environment: integration.environment.clone(),
            api_base_url: integration.api_base_url.clone(),
            external_realm_id: integration.external_realm_id.clone(),
            client_id,
            client_secret,
            access_token,
            refresh_token,
            expires_at,
            extra_headers,
        })
    }

    pub async fn list(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<IntegrationRecord>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:read").await?;
        let rows = sqlx::query_as::<_, IntegrationRecord>(
            r#"
            SELECT id, tenant_id, organization_id, provider, display_name, environment,
                   api_base_url, external_realm_id, status, ai_read_enabled, ai_write_enabled,
                   config, last_sync_at, last_error, created_by, created_at, updated_at
            FROM integrations
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn get(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        integration_id: Uuid,
    ) -> Result<IntegrationDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:read").await?;
        let integration = Self::load_integration(pool, ctx, org_id, integration_id).await?;
        if Self::is_llm_caller(ctx) {
            Self::enforce_ai_gate(&integration, false)?;
        }

        let cred_row = sqlx::query_as::<_, CredentialRow>(
            r#"
            SELECT client_id, client_secret_enc, access_token_enc, refresh_token_enc,
                   token_type, expires_at, scopes, extra_headers, oauth_state, code_verifier_enc
            FROM integration_credentials
            WHERE integration_id = $1
            "#,
        )
        .bind(integration.id)
        .fetch_optional(pool)
        .await?;

        let credentials = cred_row.map(|r| IntegrationCredentialSummary {
            client_id: r.client_id,
            has_client_secret: r.client_secret_enc.is_some(),
            has_access_token: r.access_token_enc.is_some(),
            has_refresh_token: r.refresh_token_enc.is_some(),
            token_type: r.token_type,
            expires_at: r.expires_at,
            scopes: r.scopes,
            extra_headers: r.extra_headers,
        });

        let recent_jobs = sqlx::query_as::<_, IntegrationSyncJob>(
            r#"
            SELECT id, integration_id, tenant_id, organization_id, direction, entity_types, status,
                   records_processed, records_created, records_updated, records_failed,
                   triggered_by, source_interface, summary, started_at, completed_at
            FROM integration_sync_jobs
            WHERE integration_id = $1
            ORDER BY started_at DESC
            LIMIT 10
            "#,
        )
        .bind(integration.id)
        .fetch_all(pool)
        .await?;

        let recent_logs = sqlx::query_as::<_, IntegrationSyncLog>(
            r#"
            SELECT id, sync_job_id, integration_id, tenant_id, organization_id, level,
                   entity_type, external_entity_id, local_entity_id, message, details, created_at
            FROM integration_sync_logs
            WHERE integration_id = $1
            ORDER BY created_at DESC
            LIMIT 25
            "#,
        )
        .bind(integration.id)
        .fetch_all(pool)
        .await?;

        let mappings_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM integration_mappings WHERE integration_id = $1",
        )
        .bind(integration.id)
        .fetch_one(pool)
        .await?;

        Ok(IntegrationDetail {
            integration,
            credentials,
            recent_jobs,
            recent_logs,
            mappings_count,
        })
    }

    pub async fn connect(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: ConnectIntegrationRequest,
    ) -> Result<IntegrationDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:manage").await?;
        let provider = IntegrationProvider::parse(&req.provider)?;
        let meta = connector_for(provider).metadata();
        let env = req
            .environment
            .as_deref()
            .unwrap_or("production")
            .trim()
            .to_ascii_lowercase();
        if !matches!(env.as_str(), "production" | "sandbox" | "custom") {
            return Err(AppError::Validation(
                "environment must be 'production', 'sandbox', or 'custom'".into(),
            ));
        }
        if env == "custom"
            && req
                .api_base_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .is_none()
        {
            return Err(AppError::Validation(
                "Custom environment requires api_base_url".into(),
            ));
        }

        let display_name = req
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&meta.display_name)
            .to_string();

        let has_token = req
            .access_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_some();
        let status = if has_token {
            "connected"
        } else {
            "disconnected"
        };

        let mut tx = pool.begin().await?;
        let integration = sqlx::query_as::<_, IntegrationRecord>(
            r#"
            INSERT INTO integrations (
                tenant_id, organization_id, provider, display_name, environment, api_base_url,
                external_realm_id, status, ai_read_enabled, ai_write_enabled, config, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            ON CONFLICT (organization_id, provider, display_name)
            DO UPDATE SET
                environment = EXCLUDED.environment,
                api_base_url = COALESCE(EXCLUDED.api_base_url, integrations.api_base_url),
                external_realm_id = COALESCE(EXCLUDED.external_realm_id, integrations.external_realm_id),
                status = EXCLUDED.status,
                ai_read_enabled = EXCLUDED.ai_read_enabled,
                ai_write_enabled = EXCLUDED.ai_write_enabled,
                config = EXCLUDED.config,
                last_error = NULL
            RETURNING id, tenant_id, organization_id, provider, display_name, environment,
                      api_base_url, external_realm_id, status, ai_read_enabled, ai_write_enabled,
                      config, last_sync_at, last_error, created_by, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(provider.as_str())
        .bind(&display_name)
        .bind(&env)
        .bind(req.api_base_url.as_deref().map(str::trim))
        .bind(req.external_realm_id.as_deref().map(str::trim))
        .bind(status)
        .bind(req.ai_read_enabled)
        .bind(req.ai_write_enabled)
        .bind(req.config.unwrap_or_else(|| json!({})))
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        let secret_enc = req
            .client_secret
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(encrypt_secret);
        let access_enc = req
            .access_token
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(encrypt_secret);
        let refresh_enc = req
            .refresh_token
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(encrypt_secret);
        let expires_at = req
            .expires_in_seconds
            .map(|secs| Utc::now() + Duration::seconds(secs));
        let scopes_json = json!(req.scopes.unwrap_or(meta.default_scopes));
        let extra_headers = req.extra_headers.unwrap_or_else(|| json!({}));

        sqlx::query(
            r#"
            INSERT INTO integration_credentials (
                integration_id, tenant_id, organization_id, client_id, client_secret_enc,
                access_token_enc, refresh_token_enc, expires_at, scopes, extra_headers
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            ON CONFLICT (integration_id)
            DO UPDATE SET
                client_id = COALESCE(EXCLUDED.client_id, integration_credentials.client_id),
                client_secret_enc = COALESCE(EXCLUDED.client_secret_enc, integration_credentials.client_secret_enc),
                access_token_enc = COALESCE(EXCLUDED.access_token_enc, integration_credentials.access_token_enc),
                refresh_token_enc = COALESCE(EXCLUDED.refresh_token_enc, integration_credentials.refresh_token_enc),
                expires_at = COALESCE(EXCLUDED.expires_at, integration_credentials.expires_at),
                scopes = EXCLUDED.scopes,
                extra_headers = EXCLUDED.extra_headers
            "#,
        )
        .bind(integration.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.client_id.as_deref().map(str::trim))
        .bind(secret_enc)
        .bind(access_enc)
        .bind(refresh_enc)
        .bind(expires_at)
        .bind(scopes_json)
        .bind(extra_headers)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "integration.connect",
                resource_type: "integration",
                resource_id: Some(integration.id),
                previous_values: None,
                new_values: Some(json!({
                    "provider": integration.provider,
                    "display_name": integration.display_name,
                    "environment": integration.environment,
                    "status": integration.status,
                    "ai_read_enabled": integration.ai_read_enabled,
                    "ai_write_enabled": integration.ai_write_enabled,
                    "credentials": "[REDACTED]"
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::get(pool, ctx, org_id, integration.id).await
    }

    pub async fn disconnect(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        integration_id: Uuid,
    ) -> Result<IntegrationRecord, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:manage").await?;
        let existing = Self::load_integration(pool, ctx, org_id, integration_id).await?;
        let mut tx = pool.begin().await?;

        sqlx::query(
            r#"
            UPDATE integration_credentials
            SET access_token_enc = NULL, refresh_token_enc = NULL, expires_at = NULL
            WHERE integration_id = $1
            "#,
        )
        .bind(integration_id)
        .execute(&mut *tx)
        .await?;

        let updated = sqlx::query_as::<_, IntegrationRecord>(
            r#"
            UPDATE integrations
            SET status = 'disconnected', ai_read_enabled = FALSE, ai_write_enabled = FALSE
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            RETURNING id, tenant_id, organization_id, provider, display_name, environment,
                      api_base_url, external_realm_id, status, ai_read_enabled, ai_write_enabled,
                      config, last_sync_at, last_error, created_by, created_at, updated_at
            "#,
        )
        .bind(integration_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "integration.disconnect",
                resource_type: "integration",
                resource_id: Some(integration_id),
                previous_values: Some(json!({ "status": existing.status })),
                new_values: Some(json!({ "status": "disconnected", "ai_read_enabled": false, "ai_write_enabled": false })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(updated)
    }

    pub async fn update_ai_permissions(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        integration_id: Uuid,
        req: UpdateAiPermissionsRequest,
    ) -> Result<IntegrationRecord, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:manage").await?;
        let existing = Self::load_integration(pool, ctx, org_id, integration_id).await?;
        let mut tx = pool.begin().await?;

        let updated = sqlx::query_as::<_, IntegrationRecord>(
            r#"
            UPDATE integrations
            SET ai_read_enabled = $1, ai_write_enabled = $2
            WHERE id = $3 AND tenant_id = $4 AND organization_id = $5
            RETURNING id, tenant_id, organization_id, provider, display_name, environment,
                      api_base_url, external_realm_id, status, ai_read_enabled, ai_write_enabled,
                      config, last_sync_at, last_error, created_by, created_at, updated_at
            "#,
        )
        .bind(req.ai_read_enabled)
        .bind(req.ai_write_enabled)
        .bind(integration_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "integration.ai_permissions_update",
                resource_type: "integration",
                resource_id: Some(integration_id),
                previous_values: Some(json!({
                    "ai_read_enabled": existing.ai_read_enabled,
                    "ai_write_enabled": existing.ai_write_enabled
                })),
                new_values: Some(json!({
                    "ai_read_enabled": updated.ai_read_enabled,
                    "ai_write_enabled": updated.ai_write_enabled
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(updated)
    }

    pub async fn build_authorize_url(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        integration_id: Uuid,
        req: AuthorizeUrlRequest,
    ) -> Result<AuthorizeUrlResponse, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:manage").await?;
        let integration = Self::load_integration(pool, ctx, org_id, integration_id).await?;
        let provider = IntegrationProvider::parse(&integration.provider)?;
        let meta = connector_for(provider).metadata();

        let cred_row = sqlx::query_as::<_, CredentialRow>(
            r#"
            SELECT client_id, client_secret_enc, access_token_enc, refresh_token_enc,
                   token_type, expires_at, scopes, extra_headers, oauth_state, code_verifier_enc
            FROM integration_credentials
            WHERE integration_id = $1
            "#,
        )
        .bind(integration_id)
        .fetch_optional(pool)
        .await?;

        let client_id = cred_row
            .as_ref()
            .and_then(|c| c.client_id.clone())
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                AppError::Validation("Integration requires client_id before OAuth authorize".into())
            })?;

        let state = generate_random_urlsafe(24);
        let verifier = if req.use_pkce {
            Some(generate_random_urlsafe(32))
        } else {
            None
        };
        let verifier_enc = verifier.as_deref().map(encrypt_secret);

        sqlx::query(
            r#"
            UPDATE integration_credentials
            SET oauth_state = $1, code_verifier_enc = $2
            WHERE integration_id = $3
            "#,
        )
        .bind(&state)
        .bind(&verifier_enc)
        .bind(integration_id)
        .execute(pool)
        .await?;

        let scopes = req.scopes.unwrap_or(meta.default_scopes).join(" ");
        let mut url = format!(
            "{}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}",
            meta.authorize_url,
            url_encode(&client_id),
            url_encode(&req.redirect_uri),
            url_encode(&scopes),
            url_encode(&state),
        );
        if let Some(v) = &verifier {
            url.push_str(&format!(
                "&code_challenge={}&code_challenge_method=S256",
                url_encode(&pkce_code_challenge(v))
            ));
        }

        Ok(AuthorizeUrlResponse {
            integration_id,
            provider: integration.provider,
            authorize_url: url,
            state,
            pkce_enabled: req.use_pkce,
        })
    }

    pub async fn handle_oauth_callback(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        integration_id: Uuid,
        req: OAuthCallbackRequest,
    ) -> Result<IntegrationDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:manage").await?;
        let integration = Self::load_integration(pool, ctx, org_id, integration_id).await?;
        let provider = IntegrationProvider::parse(&integration.provider)?;
        let meta = connector_for(provider).metadata();

        let cred_row = sqlx::query_as::<_, CredentialRow>(
            r#"
            SELECT client_id, client_secret_enc, access_token_enc, refresh_token_enc,
                   token_type, expires_at, scopes, extra_headers, oauth_state, code_verifier_enc
            FROM integration_credentials
            WHERE integration_id = $1
            "#,
        )
        .bind(integration_id)
        .fetch_one(pool)
        .await?;

        if let (Some(expected_state), Some(provided_state)) =
            (cred_row.oauth_state.as_deref(), req.state.as_deref())
        {
            if expected_state != provided_state {
                return Err(AppError::Validation("OAuth CSRF state mismatch".into()));
            }
        }

        let client_id = cred_row
            .client_id
            .ok_or_else(|| AppError::Validation("Missing OAuth client_id".into()))?;
        let client_secret = cred_row
            .client_secret_enc
            .as_deref()
            .map(decrypt_secret)
            .transpose()?;
        let verifier = cred_row
            .code_verifier_enc
            .as_deref()
            .map(decrypt_secret)
            .transpose()?;

        let token_url = req
            .token_url_override
            .as_deref()
            .or_else(|| {
                integration
                    .config
                    .get("token_url_override")
                    .and_then(|v| v.as_str())
            })
            .unwrap_or(&meta.token_url);

        let exchanged = exchange_oauth_code(
            token_url,
            &client_id,
            client_secret.as_deref(),
            &req.code,
            &req.redirect_uri,
            verifier.as_deref(),
        )
        .await?;

        let expires_at = exchanged
            .expires_in
            .map(|secs| Utc::now() + Duration::seconds(secs));
        let access_enc = encrypt_secret(&exchanged.access_token);
        let refresh_enc = exchanged.refresh_token.as_deref().map(encrypt_secret);

        let mut tx = pool.begin().await?;
        sqlx::query(
            r#"
            UPDATE integration_credentials
            SET access_token_enc = $1,
                refresh_token_enc = COALESCE($2, refresh_token_enc),
                expires_at = $3,
                oauth_state = NULL,
                code_verifier_enc = NULL
            WHERE integration_id = $4
            "#,
        )
        .bind(access_enc)
        .bind(refresh_enc)
        .bind(expires_at)
        .bind(integration_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            UPDATE integrations
            SET status = 'connected',
                external_realm_id = COALESCE($1, external_realm_id),
                last_error = NULL
            WHERE id = $2
            "#,
        )
        .bind(req.external_realm_id.as_deref().map(str::trim))
        .bind(integration_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "integration.oauth_callback",
                resource_type: "integration",
                resource_id: Some(integration_id),
                previous_values: None,
                new_values: Some(json!({ "status": "connected", "tokens": "[REDACTED]" })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::get(pool, ctx, org_id, integration_id).await
    }

    pub async fn test_connection(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        integration_id: Uuid,
    ) -> Result<ConnectionHealth, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:read").await?;
        let integration = Self::load_integration(pool, ctx, org_id, integration_id).await?;
        if Self::is_llm_caller(ctx) {
            Self::enforce_ai_gate(&integration, false)?;
        }

        let creds = Self::resolve_credentials(pool, &integration).await?;
        let connector = connector_for(creds.provider);
        match connector.test_connection(&creds).await {
            Ok(health) => {
                sqlx::query(
                    "UPDATE integrations SET status = 'connected', last_error = NULL WHERE id = $1",
                )
                .bind(integration_id)
                .execute(pool)
                .await?;
                Ok(health)
            }
            Err(e) => {
                sqlx::query(
                    "UPDATE integrations SET status = 'error', last_error = $1 WHERE id = $2",
                )
                .bind(e.to_string())
                .bind(integration_id)
                .execute(pool)
                .await?;
                Err(e)
            }
        }
    }

    pub async fn remote_read(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        integration_id: Uuid,
        req: RemoteReadRequest,
    ) -> Result<RemoteReadResponse, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:read").await?;
        let integration = Self::load_integration(pool, ctx, org_id, integration_id).await?;
        if Self::is_llm_caller(ctx) {
            Self::enforce_ai_gate(&integration, false)?;
        }

        let creds = Self::resolve_credentials(pool, &integration).await?;
        let connector = connector_for(creds.provider);
        let limit = req.limit.unwrap_or(50).clamp(1, 200);
        let entity = req.entity_type.trim().to_ascii_lowercase();

        let (count, records): (usize, Value) = match entity.as_str() {
            "accounts" | "account" => {
                let items = connector.list_accounts(&creds, limit).await?;
                (items.len(), json!(items))
            }
            "customers" | "customer" => {
                let items = connector.list_customers(&creds, limit).await?;
                (items.len(), json!(items))
            }
            "suppliers" | "supplier" | "vendors" => {
                let items = connector.list_suppliers(&creds, limit).await?;
                (items.len(), json!(items))
            }
            "invoices" | "invoice" => {
                let items = connector.list_invoices(&creds, limit).await?;
                (items.len(), json!(items))
            }
            "bills" | "bill" => {
                let items = connector.list_bills(&creds, limit).await?;
                (items.len(), json!(items))
            }
            "journals" | "journal" => {
                let items = connector.list_journals(&creds, limit).await?;
                (items.len(), json!(items))
            }
            _ => {
                return Err(AppError::Validation(format!(
                    "Unsupported entity_type '{}'. Supported: accounts, customers, suppliers, invoices, bills, journals",
                    req.entity_type
                )))
            }
        };

        let mut tx = pool.begin().await?;
        let job_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO integration_sync_jobs (
                integration_id, tenant_id, organization_id, direction, entity_types, status,
                records_processed, triggered_by, source_interface, summary, completed_at
            )
            VALUES ($1, $2, $3, 'remote_read', $4, 'completed', $5, $6, $7, $8, NOW())
            RETURNING id
            "#,
        )
        .bind(integration_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(json!([entity]))
        .bind(count as i32)
        .bind(ctx.user_id)
        .bind(ctx.source_interface.as_str())
        .bind(json!({ "entity_type": entity, "count": count }))
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO integration_sync_logs (
                sync_job_id, integration_id, tenant_id, organization_id, level, entity_type, message
            )
            VALUES ($1, $2, $3, $4, 'info', $5, $6)
            "#,
        )
        .bind(job_id)
        .bind(integration_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&entity)
        .bind(format!(
            "Read {} {} records via {} ({})",
            count,
            entity,
            ctx.source_interface.as_str(),
            integration.provider
        ))
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "integration.remote_read",
                resource_type: "integration",
                resource_id: Some(integration_id),
                previous_values: None,
                new_values: Some(json!({ "provider": integration.provider, "entity_type": entity, "count": count })),
            },
        )
        .await?;

        tx.commit().await?;

        Ok(RemoteReadResponse {
            integration_id,
            provider: integration.provider,
            entity_type: entity,
            count,
            records,
        })
    }

    pub async fn remote_write(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        integration_id: Uuid,
        req: RemoteWriteRequest,
    ) -> Result<RemoteWriteResponse, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:write").await?;
        let integration = Self::load_integration(pool, ctx, org_id, integration_id).await?;
        if Self::is_llm_caller(ctx) {
            Self::enforce_ai_gate(&integration, true)?;
        }

        let creds = Self::resolve_credentials(pool, &integration).await?;
        let connector = connector_for(creds.provider);
        let entity = req.entity_type.trim().to_ascii_lowercase();

        let (result, local_id, external_code, external_name): (
            _,
            Option<Uuid>,
            Option<String>,
            Option<String>,
        ) = match entity.as_str() {
            "account" => {
                let payload = if let Some(p) = req.account {
                    p
                } else if let Some(lid) = req.local_entity_id {
                    let acc = ChartOfAccountsService::get(pool, ctx, org_id, lid).await?;
                    WriteAccountPayload {
                        code: acc.code.clone(),
                        name: acc.name.clone(),
                        account_type: acc.account_type.clone(),
                        description: Some(acc.description),
                    }
                } else {
                    return Err(AppError::Validation(
                        "Provide either 'account' payload or 'local_entity_id'".into(),
                    ));
                };
                let res = connector.create_account(&creds, &payload).await?;
                (
                    res,
                    req.local_entity_id,
                    Some(payload.code),
                    Some(payload.name),
                )
            }
            "invoice" => {
                let payload = if let Some(p) = req.invoice {
                    p
                } else if let Some(lid) = req.local_entity_id {
                    let detail =
                        AccountsReceivableService::get_invoice(pool, ctx, org_id, lid).await?;
                    let ext_cust: Option<String> = sqlx::query_scalar(
                        r#"
                        SELECT external_entity_id FROM integration_mappings
                        WHERE integration_id = $1 AND entity_type = 'customer' AND local_entity_id = $2
                        "#,
                    )
                    .bind(integration_id)
                    .bind(detail.invoice.customer_id)
                    .fetch_optional(pool)
                    .await?;
                    WriteInvoicePayload {
                        customer_external_id: ext_cust
                            .unwrap_or_else(|| detail.invoice.customer_id.to_string()),
                        customer_name: Some(detail.invoice.customer_name),
                        invoice_number: Some(detail.invoice.invoice_number.clone()),
                        issue_date: detail.invoice.issue_date,
                        due_date: Some(detail.invoice.due_date),
                        currency_code: Some(detail.invoice.currency_code),
                        status: Some(detail.invoice.status),
                        lines: detail
                            .lines
                            .into_iter()
                            .map(|l| WriteLineInput {
                                description: l.description,
                                quantity: l.quantity,
                                unit_price: l.unit_price,
                                account_code_or_id: Some(l.revenue_account_code),
                                item_id: None,
                            })
                            .collect(),
                    }
                } else {
                    return Err(AppError::Validation(
                        "Provide either 'invoice' payload or 'local_entity_id'".into(),
                    ));
                };
                let num = payload.invoice_number.clone();
                let res = connector.create_invoice(&creds, &payload).await?;
                (res, req.local_entity_id, num.clone(), num)
            }
            "bill" => {
                let payload = if let Some(p) = req.bill {
                    p
                } else if let Some(lid) = req.local_entity_id {
                    let detail = AccountsPayableService::get_bill(pool, ctx, org_id, lid).await?;
                    let ext_sup: Option<String> = sqlx::query_scalar(
                        r#"
                        SELECT external_entity_id FROM integration_mappings
                        WHERE integration_id = $1 AND entity_type = 'supplier' AND local_entity_id = $2
                        "#,
                    )
                    .bind(integration_id)
                    .bind(detail.bill.supplier_id)
                    .fetch_optional(pool)
                    .await?;
                    WriteBillPayload {
                        supplier_external_id: ext_sup
                            .unwrap_or_else(|| detail.bill.supplier_id.to_string()),
                        supplier_name: Some(detail.bill.supplier_name),
                        bill_number: Some(detail.bill.bill_number.clone()),
                        issue_date: detail.bill.issue_date,
                        due_date: Some(detail.bill.due_date),
                        currency_code: Some(detail.bill.currency_code),
                        status: Some(detail.bill.status),
                        lines: detail
                            .lines
                            .into_iter()
                            .map(|l| WriteLineInput {
                                description: l.description,
                                quantity: l.quantity,
                                unit_price: l.unit_price,
                                account_code_or_id: Some(l.expense_account_code),
                                item_id: None,
                            })
                            .collect(),
                    }
                } else {
                    return Err(AppError::Validation(
                        "Provide either 'bill' payload or 'local_entity_id'".into(),
                    ));
                };
                let num = payload.bill_number.clone();
                let res = connector.create_bill(&creds, &payload).await?;
                (res, req.local_entity_id, num.clone(), num)
            }
            "journal" => {
                let payload = if let Some(p) = req.journal {
                    p
                } else if let Some(lid) = req.local_entity_id {
                    let detail = JournalService::get(pool, ctx, org_id, lid).await?;
                    WriteJournalPayload {
                        entry_date: detail.entry.posting_date,
                        reference: Some(detail.entry.journal_number.clone()),
                        narration: detail.entry.description,
                        currency_code: Some(detail.entry.currency_code),
                        lines: detail
                            .lines
                            .into_iter()
                            .map(|l| ExternalJournalLine {
                                account_code_or_id: l.account_code,
                                description: l.description,
                                debit_amount: l.debit_amount,
                                credit_amount: l.credit_amount,
                            })
                            .collect(),
                    }
                } else {
                    return Err(AppError::Validation(
                        "Provide either 'journal' payload or 'local_entity_id'".into(),
                    ));
                };
                let rf = payload.reference.clone();
                let nar = payload.narration.clone();
                let res = connector.create_journal(&creds, &payload).await?;
                (res, req.local_entity_id, rf, Some(nar))
            }
            _ => {
                return Err(AppError::Validation(format!(
                    "Unsupported write entity_type '{}'. Supported: account, invoice, bill, journal",
                    req.entity_type
                )));
            }
        };

        let mut tx = pool.begin().await?;
        if let Some(lid) = local_id {
            sqlx::query(
                r#"
                INSERT INTO integration_mappings (
                    integration_id, tenant_id, organization_id, entity_type, local_entity_id,
                    external_entity_id, external_code, external_name, sync_hash
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                ON CONFLICT (integration_id, entity_type, local_entity_id)
                DO UPDATE SET
                    external_entity_id = EXCLUDED.external_entity_id,
                    external_code = EXCLUDED.external_code,
                    external_name = EXCLUDED.external_name,
                    last_synced_at = NOW()
                "#,
            )
            .bind(integration_id)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(&entity)
            .bind(lid)
            .bind(&result.external_id)
            .bind(&external_code)
            .bind(&external_name)
            .bind(hash_pair(&entity, &result.external_id))
            .execute(&mut *tx)
            .await?;
        }

        let job_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO integration_sync_jobs (
                integration_id, tenant_id, organization_id, direction, entity_types, status,
                records_processed, records_created, triggered_by, source_interface, summary, completed_at
            )
            VALUES ($1, $2, $3, 'remote_write', $4, 'completed', 1, 1, $5, $6, $7, NOW())
            RETURNING id
            "#,
        )
        .bind(integration_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(json!([entity]))
        .bind(ctx.user_id)
        .bind(ctx.source_interface.as_str())
        .bind(json!({ "entity_type": entity, "external_entity_id": result.external_id }))
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO integration_sync_logs (
                sync_job_id, integration_id, tenant_id, organization_id, level,
                entity_type, external_entity_id, local_entity_id, message
            )
            VALUES ($1, $2, $3, $4, 'info', $5, $6, $7, $8)
            "#,
        )
        .bind(job_id)
        .bind(integration_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&entity)
        .bind(&result.external_id)
        .bind(local_id)
        .bind(format!(
            "Wrote {} (external id: {}) to {} via {}",
            entity,
            result.external_id,
            integration.provider,
            ctx.source_interface.as_str()
        ))
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE integrations SET last_sync_at = NOW(), last_error = NULL WHERE id = $1",
        )
        .bind(integration_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "integration.remote_write",
                resource_type: "integration",
                resource_id: Some(integration_id),
                previous_values: None,
                new_values: Some(json!({
                    "provider": integration.provider,
                    "entity_type": entity,
                    "external_entity_id": result.external_id,
                    "local_entity_id": local_id
                })),
            },
        )
        .await?;

        tx.commit().await?;

        Ok(RemoteWriteResponse {
            integration_id,
            provider: integration.provider,
            entity_type: entity,
            external_entity_id: result.external_id,
            local_entity_id: local_id,
            status: result.status,
            raw_response: result.raw,
        })
    }

    pub async fn run_sync(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        integration_id: Uuid,
        req: RunSyncRequest,
    ) -> Result<IntegrationSyncJob, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:sync").await?;
        let direction = req.direction.trim().to_ascii_lowercase();
        if !matches!(direction.as_str(), "import" | "export" | "bidirectional") {
            return Err(AppError::Validation(
                "direction must be 'import', 'export', or 'bidirectional'".into(),
            ));
        }

        let integration = Self::load_integration(pool, ctx, org_id, integration_id).await?;
        if direction == "export" || direction == "bidirectional" {
            RbacService::require_permission(pool, ctx, Some(org_id), "integration:write").await?;
        }
        if Self::is_llm_caller(ctx) {
            if direction == "import" || direction == "bidirectional" {
                Self::enforce_ai_gate(&integration, false)?;
            }
            if direction == "export" || direction == "bidirectional" {
                Self::enforce_ai_gate(&integration, true)?;
            }
        }

        let creds = Self::resolve_credentials(pool, &integration).await?;
        let connector = connector_for(creds.provider);
        let limit = req.limit.unwrap_or(50).clamp(1, 200);
        let entities = req.entity_types.unwrap_or_else(|| {
            vec![
                "accounts".into(),
                "customers".into(),
                "suppliers".into(),
                "invoices".into(),
                "bills".into(),
                "journals".into(),
            ]
        });

        let job_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO integration_sync_jobs (
                integration_id, tenant_id, organization_id, direction, entity_types, status,
                triggered_by, source_interface
            )
            VALUES ($1, $2, $3, $4, $5, 'running', $6, $7)
            RETURNING id
            "#,
        )
        .bind(integration_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&direction)
        .bind(json!(entities))
        .bind(ctx.user_id)
        .bind(ctx.source_interface.as_str())
        .fetch_one(pool)
        .await?;

        let mut processed = 0i32;
        let mut created = 0i32;
        let mut updated = 0i32;
        let mut failed = 0i32;

        // Import phase (processed in strict foreign-key dependency order)
        if direction == "import" || direction == "bidirectional" {
            let ordered_import = [
                "accounts",
                "customers",
                "suppliers",
                "invoices",
                "bills",
                "journals",
            ];
            let import_sequence: Vec<&str> = ordered_import
                .into_iter()
                .filter(|k| entities.iter().any(|e| e.eq_ignore_ascii_case(k)))
                .collect();

            for entity in import_sequence {
                match entity {
                    "accounts" => {
                        if let Ok(ext_accs) = connector.list_accounts(&creds, limit).await {
                            for ea in ext_accs {
                                processed += 1;
                                let existing_local: Option<Uuid> = sqlx::query_scalar(
                                    r#"
                                    SELECT local_entity_id FROM integration_mappings
                                    WHERE integration_id = $1 AND entity_type = 'account' AND external_entity_id = $2
                                    "#,
                                )
                                .bind(integration_id)
                                .bind(&ea.external_id)
                                .fetch_optional(pool)
                                .await?;

                                if existing_local.is_some() {
                                    updated += 1;
                                    continue;
                                }

                                let normalized_type =
                                    normalize_local_account_type(&ea.account_type);
                                let safe_code = if ea.code.is_empty() {
                                    format!(
                                        "EXT-{}",
                                        ea.external_id.chars().take(12).collect::<String>()
                                    )
                                } else {
                                    ea.code.clone()
                                };

                                // If COA already has this account code, auto-link it seamlessly.
                                let matched_by_code: Option<Uuid> = sqlx::query_scalar(
                                    "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = $2 LIMIT 1",
                                )
                                .bind(org_id)
                                .bind(&safe_code)
                                .fetch_optional(pool)
                                .await?;

                                if let Some(local_id) = matched_by_code {
                                    let _ = Self::upsert_mapping_internal(
                                        pool,
                                        ctx.tenant_id,
                                        org_id,
                                        integration_id,
                                        "account",
                                        local_id,
                                        &ea.external_id,
                                        Some(&safe_code),
                                        Some(&ea.name),
                                    )
                                    .await;
                                    updated += 1;
                                    continue;
                                }

                                match ChartOfAccountsService::create(
                                    pool,
                                    ctx,
                                    org_id,
                                    CreateAccountRequest {
                                        parent_id: None,
                                        code: safe_code,
                                        name: ea.name.clone(),
                                        account_type: normalized_type.to_string(),
                                        currency_code: ea.currency_code.clone(),
                                        tax_classification: None,
                                        reporting_classification: None,
                                        description: ea.description.clone(),
                                        opening_balance: None,
                                    },
                                )
                                .await
                                {
                                    Ok(local_acc) => {
                                        let _ = Self::upsert_mapping_internal(
                                            pool,
                                            ctx.tenant_id,
                                            org_id,
                                            integration_id,
                                            "account",
                                            local_acc.id,
                                            &ea.external_id,
                                            Some(&ea.code),
                                            Some(&ea.name),
                                        )
                                        .await;
                                        created += 1;
                                    }
                                    Err(err) => {
                                        failed += 1;
                                        let _ = Self::log_sync(
                                            pool,
                                            job_id,
                                            integration_id,
                                            ctx.tenant_id,
                                            org_id,
                                            "warn",
                                            Some("account"),
                                            Some(&ea.external_id),
                                            None,
                                            &format!("Skipped account '{}': {}", ea.name, err),
                                        )
                                        .await;
                                    }
                                }
                            }
                        }
                    }
                    "customers" => {
                        if let Ok(ext_custs) = connector.list_customers(&creds, limit).await {
                            for ec in ext_custs {
                                processed += 1;
                                let exists: Option<Uuid> = sqlx::query_scalar(
                                    r#"
                                    SELECT local_entity_id FROM integration_mappings
                                    WHERE integration_id = $1 AND entity_type = 'customer' AND external_entity_id = $2
                                    "#,
                                )
                                .bind(integration_id)
                                .bind(&ec.external_id)
                                .fetch_optional(pool)
                                .await?;
                                if exists.is_some() {
                                    updated += 1;
                                    continue;
                                }
                                let code = format!(
                                    "EXTC-{}",
                                    ec.external_id
                                        .chars()
                                        .filter(|c| c.is_ascii_alphanumeric())
                                        .take(12)
                                        .collect::<String>()
                                );
                                match AccountsReceivableService::create_customer(
                                    pool,
                                    ctx,
                                    org_id,
                                    CreateCustomerRequest {
                                        code,
                                        name: ec.name.clone(),
                                        legal_name: None,
                                        email: ec.email.clone(),
                                        phone: None,
                                        tax_id: ec.tax_id.clone(),
                                        billing_address: None,
                                        currency_code: ec.currency_code.clone(),
                                        payment_terms_days: Some(30),
                                        receivable_account_id: None,
                                        notes: Some(format!(
                                            "Imported from {}",
                                            integration.provider
                                        )),
                                    },
                                )
                                .await
                                {
                                    Ok(c) => {
                                        let _ = Self::upsert_mapping_internal(
                                            pool,
                                            ctx.tenant_id,
                                            org_id,
                                            integration_id,
                                            "customer",
                                            c.id,
                                            &ec.external_id,
                                            Some(&c.code),
                                            Some(&ec.name),
                                        )
                                        .await;
                                        created += 1;
                                    }
                                    Err(err) => {
                                        failed += 1;
                                        let _ = Self::log_sync(
                                            pool,
                                            job_id,
                                            integration_id,
                                            ctx.tenant_id,
                                            org_id,
                                            "warn",
                                            Some("customer"),
                                            Some(&ec.external_id),
                                            None,
                                            &format!("Skipped customer '{}': {}", ec.name, err),
                                        )
                                        .await;
                                    }
                                }
                            }
                        }
                    }
                    "suppliers" => {
                        if let Ok(ext_sups) = connector.list_suppliers(&creds, limit).await {
                            for es in ext_sups {
                                processed += 1;
                                let exists: Option<Uuid> = sqlx::query_scalar(
                                    r#"
                                    SELECT local_entity_id FROM integration_mappings
                                    WHERE integration_id = $1 AND entity_type = 'supplier' AND external_entity_id = $2
                                    "#,
                                )
                                .bind(integration_id)
                                .bind(&es.external_id)
                                .fetch_optional(pool)
                                .await?;
                                if exists.is_some() {
                                    updated += 1;
                                    continue;
                                }
                                let code = format!(
                                    "EXTS-{}",
                                    es.external_id
                                        .chars()
                                        .filter(|c| c.is_ascii_alphanumeric())
                                        .take(12)
                                        .collect::<String>()
                                );
                                match AccountsPayableService::create_supplier(
                                    pool,
                                    ctx,
                                    org_id,
                                    CreateSupplierRequest {
                                        code,
                                        name: es.name.clone(),
                                        legal_name: None,
                                        email: es.email.clone(),
                                        phone: None,
                                        tax_id: es.tax_id.clone(),
                                        billing_address: None,
                                        currency_code: es.currency_code.clone(),
                                        payment_terms_days: Some(30),
                                        payable_account_id: None,
                                        default_expense_account_id: None,
                                        notes: Some(format!(
                                            "Imported from {}",
                                            integration.provider
                                        )),
                                    },
                                )
                                .await
                                {
                                    Ok(s) => {
                                        let _ = Self::upsert_mapping_internal(
                                            pool,
                                            ctx.tenant_id,
                                            org_id,
                                            integration_id,
                                            "supplier",
                                            s.id,
                                            &es.external_id,
                                            Some(&s.code),
                                            Some(&es.name),
                                        )
                                        .await;
                                        created += 1;
                                    }
                                    Err(err) => {
                                        failed += 1;
                                        let _ = Self::log_sync(
                                            pool,
                                            job_id,
                                            integration_id,
                                            ctx.tenant_id,
                                            org_id,
                                            "warn",
                                            Some("supplier"),
                                            Some(&es.external_id),
                                            None,
                                            &format!("Skipped supplier '{}': {}", es.name, err),
                                        )
                                        .await;
                                    }
                                }
                            }
                        }
                    }
                    "invoices" => {
                        if let Ok(ext_invs) = connector.list_invoices(&creds, limit).await {
                            let default_rev_acc: Option<Uuid> = sqlx::query_scalar(
                                "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND account_type = 'revenue' AND is_active = TRUE ORDER BY code ASC LIMIT 1",
                            )
                            .bind(org_id)
                            .fetch_optional(pool)
                            .await?;

                            for ei in ext_invs {
                                processed += 1;
                                let existing_inv: Option<Uuid> = sqlx::query_scalar(
                                    r#"
                                    SELECT local_entity_id FROM integration_mappings
                                    WHERE integration_id = $1 AND entity_type = 'invoice' AND external_entity_id = $2
                                    "#,
                                )
                                .bind(integration_id)
                                .bind(&ei.external_id)
                                .fetch_optional(pool)
                                .await?;
                                if existing_inv.is_some() {
                                    updated += 1;
                                    continue;
                                }

                                let cust_ext_key = if ei.customer_external_id.trim().is_empty() {
                                    ei.customer_name
                                        .clone()
                                        .unwrap_or_else(|| "EXT-CUST".into())
                                } else {
                                    ei.customer_external_id.clone()
                                };
                                let mapped_cust: Option<Uuid> = sqlx::query_scalar(
                                    r#"
                                    SELECT local_entity_id FROM integration_mappings
                                    WHERE integration_id = $1 AND entity_type = 'customer' AND external_entity_id = $2
                                    LIMIT 1
                                    "#,
                                )
                                .bind(integration_id)
                                .bind(&cust_ext_key)
                                .fetch_optional(pool)
                                .await?;

                                let local_cust_id = match mapped_cust {
                                    Some(cid) => cid,
                                    None => {
                                        let cust_name = ei
                                            .customer_name
                                            .clone()
                                            .unwrap_or_else(|| cust_ext_key.clone());
                                        let safe_code: String = format!(
                                            "EXTC-{}",
                                            cust_ext_key
                                                .chars()
                                                .filter(|c| c.is_ascii_alphanumeric())
                                                .take(12)
                                                .collect::<String>()
                                        );
                                        match AccountsReceivableService::create_customer(
                                            pool,
                                            ctx,
                                            org_id,
                                            CreateCustomerRequest {
                                                code: if safe_code == "EXTC-" {
                                                    format!(
                                                        "EXTC-{}",
                                                        ei.external_id
                                                            .chars()
                                                            .take(8)
                                                            .collect::<String>()
                                                    )
                                                } else {
                                                    safe_code
                                                },
                                                name: cust_name.clone(),
                                                legal_name: None,
                                                email: None,
                                                phone: None,
                                                tax_id: None,
                                                billing_address: None,
                                                currency_code: Some(ei.currency_code.clone()),
                                                payment_terms_days: Some(30),
                                                receivable_account_id: None,
                                                notes: Some(format!(
                                                    "Auto-created importing {} invoice {}",
                                                    integration.provider, ei.invoice_number
                                                )),
                                            },
                                        )
                                        .await
                                        {
                                            Ok(c) => {
                                                let _ = Self::upsert_mapping_internal(
                                                    pool,
                                                    ctx.tenant_id,
                                                    org_id,
                                                    integration_id,
                                                    "customer",
                                                    c.id,
                                                    &cust_ext_key,
                                                    Some(&c.code),
                                                    Some(&c.name),
                                                )
                                                .await;
                                                c.id
                                            }
                                            Err(err) => {
                                                failed += 1;
                                                let _ = Self::log_sync(
                                                    pool,
                                                    job_id,
                                                    integration_id,
                                                    ctx.tenant_id,
                                                    org_id,
                                                    "warn",
                                                    Some("invoice"),
                                                    Some(&ei.external_id),
                                                    None,
                                                    &format!("Skipped invoice {}: customer resolution failed: {}", ei.invoice_number, err),
                                                )
                                                .await;
                                                continue;
                                            }
                                        }
                                    }
                                };

                                let Some(rev_acc_id) = default_rev_acc else {
                                    failed += 1;
                                    let _ = Self::log_sync(
                                        pool,
                                        job_id,
                                        integration_id,
                                        ctx.tenant_id,
                                        org_id,
                                        "warn",
                                        Some("invoice"),
                                        Some(&ei.external_id),
                                        None,
                                        "Skipped invoice import: no active revenue account in organization",
                                    )
                                    .await;
                                    continue;
                                };

                                let mut lines_in = Vec::new();
                                for l in &ei.lines {
                                    let line_acc = if let Some(ref code) = l.account_code {
                                        let m: Option<Uuid> = sqlx::query_scalar(
                                            "SELECT local_entity_id FROM integration_mappings WHERE integration_id = $1 AND entity_type = 'account' AND (external_entity_id = $2 OR external_code = $2) LIMIT 1",
                                        )
                                        .bind(integration_id)
                                        .bind(code)
                                        .fetch_optional(pool)
                                        .await?;
                                        m.unwrap_or(rev_acc_id)
                                    } else {
                                        rev_acc_id
                                    };
                                    lines_in.push(InvoiceLineInput {
                                        description: l.description.clone(),
                                        quantity: if l.quantity <= Decimal::ZERO {
                                            Decimal::ONE
                                        } else {
                                            l.quantity
                                        },
                                        unit_price: l.unit_price,
                                        tax_rate: Decimal::ZERO,
                                        tax_code_id: None,
                                        inventory_item_id: None,
                                        revenue_account_id: line_acc,
                                    });
                                }
                                if lines_in.is_empty() && ei.total_amount > Decimal::ZERO {
                                    lines_in.push(InvoiceLineInput {
                                        description: format!(
                                            "Imported {} #{}",
                                            integration.provider, ei.invoice_number
                                        ),
                                        quantity: Decimal::ONE,
                                        unit_price: ei.total_amount,
                                        tax_rate: Decimal::ZERO,
                                        tax_code_id: None,
                                        inventory_item_id: None,
                                        revenue_account_id: rev_acc_id,
                                    });
                                }
                                if lines_in.is_empty() {
                                    failed += 1;
                                    continue;
                                }

                                match AccountsReceivableService::create_invoice(
                                    pool,
                                    ctx,
                                    org_id,
                                    CreateInvoiceRequest {
                                        customer_id: local_cust_id,
                                        issue_date: ei.issue_date,
                                        due_date: ei.due_date,
                                        currency_code: Some(ei.currency_code.clone()),
                                        exchange_rate: None,
                                        reference_number: if ei.invoice_number.is_empty() {
                                            Some(ei.external_id.clone())
                                        } else {
                                            Some(ei.invoice_number.clone())
                                        },
                                        notes: Some(format!(
                                            "Imported from {} ({})",
                                            integration.provider, ei.status
                                        )),
                                        receivable_account_id: None,
                                        lines: lines_in,
                                    },
                                )
                                .await
                                {
                                    Ok(inv) => {
                                        let _ = Self::upsert_mapping_internal(
                                            pool,
                                            ctx.tenant_id,
                                            org_id,
                                            integration_id,
                                            "invoice",
                                            inv.invoice.id,
                                            &ei.external_id,
                                            Some(&inv.invoice.invoice_number),
                                            Some(&ei.invoice_number),
                                        )
                                        .await;
                                        created += 1;
                                    }
                                    Err(err) => {
                                        failed += 1;
                                        let _ = Self::log_sync(
                                            pool,
                                            job_id,
                                            integration_id,
                                            ctx.tenant_id,
                                            org_id,
                                            "warn",
                                            Some("invoice"),
                                            Some(&ei.external_id),
                                            None,
                                            &format!(
                                                "Skipped invoice {}: {}",
                                                ei.invoice_number, err
                                            ),
                                        )
                                        .await;
                                    }
                                }
                            }
                        }
                    }
                    "bills" => {
                        if let Ok(ext_bills) = connector.list_bills(&creds, limit).await {
                            let default_exp_acc: Option<Uuid> = sqlx::query_scalar(
                                "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND account_type IN ('expenses', 'cost_of_goods_sold') AND is_active = TRUE ORDER BY code ASC LIMIT 1",
                            )
                            .bind(org_id)
                            .fetch_optional(pool)
                            .await?;

                            for eb in ext_bills {
                                processed += 1;
                                let existing_bill: Option<Uuid> = sqlx::query_scalar(
                                    r#"
                                    SELECT local_entity_id FROM integration_mappings
                                    WHERE integration_id = $1 AND entity_type = 'bill' AND external_entity_id = $2
                                    "#,
                                )
                                .bind(integration_id)
                                .bind(&eb.external_id)
                                .fetch_optional(pool)
                                .await?;
                                if existing_bill.is_some() {
                                    updated += 1;
                                    continue;
                                }

                                let sup_ext_key = if eb.supplier_external_id.trim().is_empty() {
                                    eb.supplier_name.clone().unwrap_or_else(|| "EXT-SUP".into())
                                } else {
                                    eb.supplier_external_id.clone()
                                };
                                let mapped_sup: Option<Uuid> = sqlx::query_scalar(
                                    r#"
                                    SELECT local_entity_id FROM integration_mappings
                                    WHERE integration_id = $1 AND entity_type = 'supplier' AND external_entity_id = $2
                                    LIMIT 1
                                    "#,
                                )
                                .bind(integration_id)
                                .bind(&sup_ext_key)
                                .fetch_optional(pool)
                                .await?;

                                let local_sup_id = match mapped_sup {
                                    Some(sid) => sid,
                                    None => {
                                        let sup_name = eb
                                            .supplier_name
                                            .clone()
                                            .unwrap_or_else(|| sup_ext_key.clone());
                                        let safe_code: String = format!(
                                            "EXTS-{}",
                                            sup_ext_key
                                                .chars()
                                                .filter(|c| c.is_ascii_alphanumeric())
                                                .take(12)
                                                .collect::<String>()
                                        );
                                        match AccountsPayableService::create_supplier(
                                            pool,
                                            ctx,
                                            org_id,
                                            CreateSupplierRequest {
                                                code: if safe_code == "EXTS-" {
                                                    format!(
                                                        "EXTS-{}",
                                                        eb.external_id
                                                            .chars()
                                                            .take(8)
                                                            .collect::<String>()
                                                    )
                                                } else {
                                                    safe_code
                                                },
                                                name: sup_name,
                                                legal_name: None,
                                                email: None,
                                                phone: None,
                                                tax_id: None,
                                                billing_address: None,
                                                currency_code: Some(eb.currency_code.clone()),
                                                payment_terms_days: Some(30),
                                                payable_account_id: None,
                                                default_expense_account_id: None,
                                                notes: Some(format!(
                                                    "Auto-created importing {} bill {}",
                                                    integration.provider, eb.bill_number
                                                )),
                                            },
                                        )
                                        .await
                                        {
                                            Ok(s) => {
                                                let _ = Self::upsert_mapping_internal(
                                                    pool,
                                                    ctx.tenant_id,
                                                    org_id,
                                                    integration_id,
                                                    "supplier",
                                                    s.id,
                                                    &sup_ext_key,
                                                    Some(&s.code),
                                                    Some(&s.name),
                                                )
                                                .await;
                                                s.id
                                            }
                                            Err(err) => {
                                                failed += 1;
                                                let _ = Self::log_sync(
                                                    pool,
                                                    job_id,
                                                    integration_id,
                                                    ctx.tenant_id,
                                                    org_id,
                                                    "warn",
                                                    Some("bill"),
                                                    Some(&eb.external_id),
                                                    None,
                                                    &format!("Skipped bill {}: supplier resolution failed: {}", eb.bill_number, err),
                                                )
                                                .await;
                                                continue;
                                            }
                                        }
                                    }
                                };

                                let Some(exp_acc_id) = default_exp_acc else {
                                    failed += 1;
                                    let _ = Self::log_sync(
                                        pool,
                                        job_id,
                                        integration_id,
                                        ctx.tenant_id,
                                        org_id,
                                        "warn",
                                        Some("bill"),
                                        Some(&eb.external_id),
                                        None,
                                        "Skipped bill import: no active expense account in organization",
                                    )
                                    .await;
                                    continue;
                                };

                                let mut lines_in = Vec::new();
                                for l in &eb.lines {
                                    let line_acc = if let Some(ref code) = l.account_code {
                                        let m: Option<Uuid> = sqlx::query_scalar(
                                            "SELECT local_entity_id FROM integration_mappings WHERE integration_id = $1 AND entity_type = 'account' AND (external_entity_id = $2 OR external_code = $2) LIMIT 1",
                                        )
                                        .bind(integration_id)
                                        .bind(code)
                                        .fetch_optional(pool)
                                        .await?;
                                        m.unwrap_or(exp_acc_id)
                                    } else {
                                        exp_acc_id
                                    };
                                    lines_in.push(BillLineInput {
                                        description: l.description.clone(),
                                        quantity: if l.quantity <= Decimal::ZERO {
                                            Decimal::ONE
                                        } else {
                                            l.quantity
                                        },
                                        unit_price: l.unit_price,
                                        tax_rate: Decimal::ZERO,
                                        tax_code_id: None,
                                        inventory_item_id: None,
                                        expense_account_id: line_acc,
                                    });
                                }
                                if lines_in.is_empty() && eb.total_amount > Decimal::ZERO {
                                    lines_in.push(BillLineInput {
                                        description: format!(
                                            "Imported {} #{}",
                                            integration.provider, eb.bill_number
                                        ),
                                        quantity: Decimal::ONE,
                                        unit_price: eb.total_amount,
                                        tax_rate: Decimal::ZERO,
                                        tax_code_id: None,
                                        inventory_item_id: None,
                                        expense_account_id: exp_acc_id,
                                    });
                                }
                                if lines_in.is_empty() {
                                    failed += 1;
                                    continue;
                                }

                                match AccountsPayableService::create_bill(
                                    pool,
                                    ctx,
                                    org_id,
                                    CreateBillRequest {
                                        supplier_id: local_sup_id,
                                        supplier_invoice_number: if eb.bill_number.is_empty() {
                                            Some(eb.external_id.clone())
                                        } else {
                                            Some(eb.bill_number.clone())
                                        },
                                        issue_date: eb.issue_date,
                                        due_date: eb.due_date,
                                        currency_code: Some(eb.currency_code.clone()),
                                        exchange_rate: None,
                                        notes: Some(format!(
                                            "Imported from {} ({})",
                                            integration.provider, eb.status
                                        )),
                                        payable_account_id: None,
                                        lines: lines_in,
                                    },
                                )
                                .await
                                {
                                    Ok(bill) => {
                                        let _ = Self::upsert_mapping_internal(
                                            pool,
                                            ctx.tenant_id,
                                            org_id,
                                            integration_id,
                                            "bill",
                                            bill.bill.id,
                                            &eb.external_id,
                                            Some(&bill.bill.bill_number),
                                            Some(&eb.bill_number),
                                        )
                                        .await;
                                        created += 1;
                                    }
                                    Err(err) => {
                                        failed += 1;
                                        let _ = Self::log_sync(
                                            pool,
                                            job_id,
                                            integration_id,
                                            ctx.tenant_id,
                                            org_id,
                                            "warn",
                                            Some("bill"),
                                            Some(&eb.external_id),
                                            None,
                                            &format!("Skipped bill {}: {}", eb.bill_number, err),
                                        )
                                        .await;
                                    }
                                }
                            }
                        }
                    }
                    "journals" => {
                        if let Ok(ext_jes) = connector.list_journals(&creds, limit).await {
                            for ej in ext_jes {
                                processed += 1;
                                let exists: Option<Uuid> = sqlx::query_scalar(
                                    r#"
                                    SELECT local_entity_id FROM integration_mappings
                                    WHERE integration_id = $1 AND entity_type = 'journal' AND external_entity_id = $2
                                    "#,
                                )
                                .bind(integration_id)
                                .bind(&ej.external_id)
                                .fetch_optional(pool)
                                .await?;
                                if exists.is_some() {
                                    updated += 1;
                                    continue;
                                }

                                // Resolve external account IDs/codes to local COA accounts via mapping or code match
                                let mut local_lines = Vec::new();
                                let mut missing_account = false;
                                for l in &ej.lines {
                                    let mapped_acc: Option<Uuid> = sqlx::query_scalar(
                                        r#"
                                        SELECT local_entity_id FROM integration_mappings
                                        WHERE integration_id = $1 AND entity_type = 'account' AND (external_entity_id = $2 OR external_code = $2)
                                        LIMIT 1
                                        "#,
                                    )
                                    .bind(integration_id)
                                    .bind(&l.account_code_or_id)
                                    .fetch_optional(pool)
                                    .await?;

                                    let local_acc_id = match mapped_acc {
                                        Some(id) => Some(id),
                                        None => {
                                            sqlx::query_scalar(
                                                "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = $2 LIMIT 1",
                                            )
                                            .bind(org_id)
                                            .bind(&l.account_code_or_id)
                                            .fetch_optional(pool)
                                            .await?
                                        }
                                    };

                                    if let Some(acc_id) = local_acc_id {
                                        local_lines.push(JournalLineInput {
                                            account_id: acc_id,
                                            description: Some(l.description.clone()),
                                            debit_amount: l.debit_amount,
                                            credit_amount: l.credit_amount,
                                        });
                                    } else {
                                        missing_account = true;
                                        break;
                                    }
                                }

                                if missing_account || local_lines.len() < 2 {
                                    failed += 1;
                                    let _ = Self::log_sync(
                                        pool,
                                        job_id,
                                        integration_id,
                                        ctx.tenant_id,
                                        org_id,
                                        "warn",
                                        Some("journal"),
                                        Some(&ej.external_id),
                                        None,
                                        "Skipped external journal: unmapped account code(s) or < 2 lines",
                                    )
                                    .await;
                                    continue;
                                }

                                match JournalService::create(
                                    pool,
                                    ctx,
                                    org_id,
                                    CreateJournalRequest {
                                        transaction_date: ej.entry_date,
                                        posting_date: Some(ej.entry_date),
                                        period_id: None,
                                        currency_code: Some(ej.currency_code.clone()),
                                        exchange_rate: Some(Decimal::ONE),
                                        reference_number: ej.reference.clone(),
                                        description: format!(
                                            "[{}] {}",
                                            integration.provider, ej.narration
                                        ),
                                        lines: local_lines,
                                    },
                                )
                                .await
                                {
                                    Ok(detail) => {
                                        let _ = Self::upsert_mapping_internal(
                                            pool,
                                            ctx.tenant_id,
                                            org_id,
                                            integration_id,
                                            "journal",
                                            detail.entry.id,
                                            &ej.external_id,
                                            ej.reference.as_deref(),
                                            Some(&ej.narration),
                                        )
                                        .await;
                                        created += 1;
                                    }
                                    Err(err) => {
                                        failed += 1;
                                        let _ = Self::log_sync(
                                            pool,
                                            job_id,
                                            integration_id,
                                            ctx.tenant_id,
                                            org_id,
                                            "warn",
                                            Some("journal"),
                                            Some(&ej.external_id),
                                            None,
                                            &format!(
                                                "Skipped external journal {}: {}",
                                                ej.external_id, err
                                            ),
                                        )
                                        .await;
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        // Export phase (push unmapped local active accounts / posted journals)
        if direction == "export" || direction == "bidirectional" {
            for entity in &entities {
                if entity == "accounts" {
                    let local_accs = ChartOfAccountsService::list(
                        pool,
                        ctx,
                        org_id,
                        AccountFilter {
                            account_type: None,
                            is_active: Some(true),
                            search: None,
                        },
                        PaginationParams {
                            page: 1,
                            per_page: limit as i64,
                        },
                    )
                    .await?;
                    for acc in local_accs.items {
                        let mapped: Option<String> = sqlx::query_scalar(
                            "SELECT external_entity_id FROM integration_mappings WHERE integration_id = $1 AND entity_type = 'account' AND local_entity_id = $2",
                        )
                        .bind(integration_id)
                        .bind(acc.id)
                        .fetch_optional(pool)
                        .await?;
                        if mapped.is_some() {
                            continue;
                        }
                        processed += 1;
                        match connector
                            .create_account(
                                &creds,
                                &WriteAccountPayload {
                                    code: acc.code.clone(),
                                    name: acc.name.clone(),
                                    account_type: acc.account_type.clone(),
                                    description: Some(acc.description.clone()),
                                },
                            )
                            .await
                        {
                            Ok(res) => {
                                let _ = Self::upsert_mapping_internal(
                                    pool,
                                    ctx.tenant_id,
                                    org_id,
                                    integration_id,
                                    "account",
                                    acc.id,
                                    &res.external_id,
                                    Some(&acc.code),
                                    Some(&acc.name),
                                )
                                .await;
                                created += 1;
                            }
                            Err(err) => {
                                failed += 1;
                                let _ = Self::log_sync(
                                    pool,
                                    job_id,
                                    integration_id,
                                    ctx.tenant_id,
                                    org_id,
                                    "error",
                                    Some("account"),
                                    None,
                                    Some(acc.id),
                                    &format!("Export failed for account {}: {}", acc.code, err),
                                )
                                .await;
                            }
                        }
                    }
                }
            }
        }

        let final_status = if failed > 0 && created == 0 && updated == 0 {
            "failed"
        } else if failed > 0 {
            "partial"
        } else {
            "completed"
        };

        let job = sqlx::query_as::<_, IntegrationSyncJob>(
            r#"
            UPDATE integration_sync_jobs
            SET status = $1,
                records_processed = $2,
                records_created = $3,
                records_updated = $4,
                records_failed = $5,
                summary = $6,
                completed_at = NOW()
            WHERE id = $7
            RETURNING id, integration_id, tenant_id, organization_id, direction, entity_types, status,
                      records_processed, records_created, records_updated, records_failed,
                      triggered_by, source_interface, summary, started_at, completed_at
            "#,
        )
        .bind(final_status)
        .bind(processed)
        .bind(created)
        .bind(updated)
        .bind(failed)
        .bind(json!({
            "direction": direction,
            "processed": processed,
            "created": created,
            "updated": updated,
            "failed": failed
        }))
        .bind(job_id)
        .fetch_one(pool)
        .await?;

        sqlx::query(
            "UPDATE integrations SET last_sync_at = NOW(), last_error = NULL WHERE id = $1",
        )
        .bind(integration_id)
        .execute(pool)
        .await?;

        AuditService::record(
            pool,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "integration.sync",
                resource_type: "integration_sync_job",
                resource_id: Some(job.id),
                previous_values: None,
                new_values: Some(json!({
                    "integration_id": integration_id,
                    "direction": direction,
                    "status": job.status,
                    "created": created,
                    "failed": failed
                })),
            },
        )
        .await?;

        Ok(job)
    }

    pub async fn list_mappings(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        integration_id: Uuid,
    ) -> Result<Vec<IntegrationMapping>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:read").await?;
        let integration = Self::load_integration(pool, ctx, org_id, integration_id).await?;
        if Self::is_llm_caller(ctx) {
            Self::enforce_ai_gate(&integration, false)?;
        }

        let rows = sqlx::query_as::<_, IntegrationMapping>(
            r#"
            SELECT id, integration_id, tenant_id, organization_id, entity_type,
                   local_entity_id, external_entity_id, external_code, external_name,
                   sync_hash, metadata, last_synced_at
            FROM integration_mappings
            WHERE integration_id = $1 AND tenant_id = $2 AND organization_id = $3
            ORDER BY entity_type ASC, last_synced_at DESC
            "#,
        )
        .bind(integration_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn upsert_mapping(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        integration_id: Uuid,
        req: UpsertMappingRequest,
    ) -> Result<IntegrationMapping, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "integration:manage").await?;
        let _ = Self::load_integration(pool, ctx, org_id, integration_id).await?;
        let mapping = Self::upsert_mapping_internal(
            pool,
            ctx.tenant_id,
            org_id,
            integration_id,
            &req.entity_type,
            req.local_entity_id,
            &req.external_entity_id,
            req.external_code.as_deref(),
            req.external_name.as_deref(),
        )
        .await?;

        AuditService::record(
            pool,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "integration.mapping_upsert",
                resource_type: "integration_mapping",
                resource_id: Some(mapping.id),
                previous_values: None,
                new_values: Some(json!({
                    "entity_type": mapping.entity_type,
                    "local_entity_id": mapping.local_entity_id,
                    "external_entity_id": mapping.external_entity_id
                })),
            },
        )
        .await?;

        Ok(mapping)
    }

    #[allow(clippy::too_many_arguments)]
    async fn upsert_mapping_internal(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        integration_id: Uuid,
        entity_type: &str,
        local_entity_id: Uuid,
        external_entity_id: &str,
        external_code: Option<&str>,
        external_name: Option<&str>,
    ) -> Result<IntegrationMapping, AppError> {
        let row = sqlx::query_as::<_, IntegrationMapping>(
            r#"
            INSERT INTO integration_mappings (
                integration_id, tenant_id, organization_id, entity_type, local_entity_id,
                external_entity_id, external_code, external_name, sync_hash
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            ON CONFLICT (integration_id, entity_type, local_entity_id)
            DO UPDATE SET
                external_entity_id = EXCLUDED.external_entity_id,
                external_code = EXCLUDED.external_code,
                external_name = EXCLUDED.external_name,
                sync_hash = EXCLUDED.sync_hash,
                last_synced_at = NOW()
            RETURNING id, integration_id, tenant_id, organization_id, entity_type,
                      local_entity_id, external_entity_id, external_code, external_name,
                      sync_hash, metadata, last_synced_at
            "#,
        )
        .bind(integration_id)
        .bind(tenant_id)
        .bind(org_id)
        .bind(entity_type)
        .bind(local_entity_id)
        .bind(external_entity_id)
        .bind(external_code)
        .bind(external_name)
        .bind(hash_pair(entity_type, external_entity_id))
        .fetch_one(pool)
        .await?;
        Ok(row)
    }

    #[allow(clippy::too_many_arguments)]
    async fn log_sync(
        pool: &PgPool,
        job_id: Uuid,
        integration_id: Uuid,
        tenant_id: Uuid,
        org_id: Uuid,
        level: &str,
        entity_type: Option<&str>,
        external_entity_id: Option<&str>,
        local_entity_id: Option<Uuid>,
        message: &str,
    ) -> Result<(), AppError> {
        sqlx::query(
            r#"
            INSERT INTO integration_sync_logs (
                sync_job_id, integration_id, tenant_id, organization_id, level,
                entity_type, external_entity_id, local_entity_id, message
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            "#,
        )
        .bind(job_id)
        .bind(integration_id)
        .bind(tenant_id)
        .bind(org_id)
        .bind(level)
        .bind(entity_type)
        .bind(external_entity_id)
        .bind(local_entity_id)
        .bind(message)
        .execute(pool)
        .await?;
        Ok(())
    }
}

fn normalize_local_account_type(ext: &str) -> &'static str {
    let lower = ext.to_ascii_lowercase();
    if lower.contains("asset")
        || lower.contains("bank")
        || lower.contains("receivable")
        || lower == "current"
    {
        "assets"
    } else if lower.contains("liab") || lower.contains("payable") || lower == "currliab" {
        "liabilities"
    } else if lower.contains("equity") || lower.contains("capital") {
        "equity"
    } else if lower.contains("revenue") || lower.contains("income") || lower.contains("sales") {
        "revenue"
    } else if lower.contains("cogs")
        || lower.contains("directcost")
        || lower.contains("cost of goods")
    {
        "cost_of_goods_sold"
    } else {
        "expenses"
    }
}

fn hash_pair(entity_type: &str, external_id: &str) -> String {
    let mut h = Sha256::new();
    h.update(entity_type.as_bytes());
    h.update(b":");
    h.update(external_id.as_bytes());
    hex::encode(h.finalize())
}
