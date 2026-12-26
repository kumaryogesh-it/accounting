use serde_json::json;
use sqlx::PgPool;

use crate::common::{context::AuthContext, error::AppError, pagination::PaginationParams};
use crate::mcp::protocol::McpResourceDefinition;
use crate::modules::{
    organizations::{model::OrganizationFilter, service::OrganizationService},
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
        _ => Err(AppError::NotFound(format!(
            "Unknown MCP resource '{}'",
            uri
        ))),
    }
}
