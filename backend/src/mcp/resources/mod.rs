use serde_json::json;
use sqlx::PgPool;

use crate::common::{context::AuthContext, error::AppError, pagination::PaginationParams};
use crate::mcp::protocol::McpResourceDefinition;
use crate::modules::{
    organizations::{model::OrganizationFilter, service::OrganizationService},
    rbac::service::RbacService,
    taxation::service::TaxationService,
    tenants::service::TenantService,
};

pub fn list_resources() -> Vec<McpResourceDefinition> {
    vec![
        McpResourceDefinition {
            uri: "accounting://tenant/current",
            name: "Current Tenant",
            description: "Profile and settings of the authenticated tenant",
            mime_type: "application/json",
        },
        McpResourceDefinition {
            uri: "accounting://organizations",
            name: "Organizations",
            description: "List of organizations in the authenticated tenant",
            mime_type: "application/json",
        },
        McpResourceDefinition {
            uri: "accounting://session/permissions",
            name: "Authenticated MCP Session & Scopes",
            description: "Effective RBAC permissions, token scopes, and allowed organization IDs for the active credential",
            mime_type: "application/json",
        },
        McpResourceDefinition {
            uri: "accounting://tax/regimes",
            name: "Supported Country Tax Regimes",
            description: "GST/VAT/Sales Tax templates and compliance metadata across supported countries",
            mime_type: "application/json",
        },
    ]
}

pub async fn read_resource(
    pool: &PgPool,
    ctx: &AuthContext,
    uri: &str,
) -> Result<serde_json::Value, AppError> {
    match uri {
        "accounting://tenant/current" => {
            let tenant = TenantService::get_current(pool, ctx).await?;
            let text = serde_json::to_string_pretty(&tenant).unwrap_or_default();
            Ok(json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": text
                }]
            }))
        }
        "accounting://organizations" => {
            let orgs = OrganizationService::list(
                pool,
                ctx,
                OrganizationFilter {
                    status: None,
                    search: None,
                },
                PaginationParams {
                    page: 1,
                    per_page: 100,
                },
            )
            .await?;
            let text = serde_json::to_string_pretty(&orgs).unwrap_or_default();
            Ok(json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": text
                }]
            }))
        }
        "accounting://session/permissions" => {
            let effective_permissions =
                RbacService::get_effective_permissions(pool, ctx, None).await?;
            let payload = json!({
                "user_id": ctx.user_id,
                "email": ctx.email,
                "tenant_id": ctx.tenant_id,
                "source_interface": ctx.source_interface.as_str(),
                "mcp_token_id": ctx.mcp_token_id,
                "mcp_client_name": ctx.mcp_client_name,
                "token_scopes": ctx.token_scopes,
                "allowed_organization_ids": ctx.allowed_organization_ids,
                "effective_permissions": effective_permissions,
            });
            Ok(json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&payload).unwrap_or_default()
                }]
            }))
        }
        "accounting://tax/regimes" => {
            let regimes = TaxationService::list_country_templates();
            Ok(json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&regimes).unwrap_or_default()
                }]
            }))
        }
        _ => Err(AppError::NotFound(format!(
            "Unknown MCP resource '{}'",
            uri
        ))),
    }
}
