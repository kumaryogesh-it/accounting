use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError};
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::integrations::{
    model::{
        AuthorizeUrlRequest, ConnectIntegrationRequest, OAuthCallbackRequest, RemoteReadRequest,
        RemoteWriteRequest, RunSyncRequest, UpdateAiPermissionsRequest, UpsertMappingRequest,
        WriteAccountPayload, WriteBillPayload, WriteInvoicePayload, WriteJournalPayload,
    },
    service::IntegrationService,
};

fn org_prop() -> Value {
    json!({ "type": "string", "format": "uuid" })
}

fn id_prop() -> Value {
    json!({ "type": "string", "format": "uuid" })
}

pub fn integration_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        McpToolDefinition {
            name: "integration_providers",
            description: "List all 16 supported external accounting & ERP platforms (QuickBooks Online, Xero, DATEV/Datav, Zoho Books, Sage, Exact Online, FreshBooks, Wave, Dynamics 365, Odoo, SAP Business One, AFAS Profit, NetSuite, MYOB, FreeAgent, TallyPrime) and their capabilities.",
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        McpToolDefinition {
            name: "integration_list",
            description: "List configured external accounting integrations for an organization, including connection status and whether LLM Read / LLM Write access is permitted.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "integration_connect",
            description: "Connect or configure any of the 17 supported external accounting/ERP systems (xero, quickbooks_online, datev/datav, zoho_books, sage, exact_online, freshbooks, wave, dynamics_365, odoo, sap_business_one, sap_s4hana, afas, netsuite, myob, freeagent, tally_prime) with OAuth/API credentials and AI read/write settings.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "provider"],
                "properties": {
                    "organization_id": org_prop(),
                    "provider": { "type": "string" },
                    "display_name": { "type": "string" },
                    "environment": { "type": "string", "enum": ["production", "sandbox", "custom"] },
                    "api_base_url": { "type": "string" },
                    "external_realm_id": { "type": "string" },
                    "client_id": { "type": "string" },
                    "client_secret": { "type": "string" },
                    "access_token": { "type": "string" },
                    "refresh_token": { "type": "string" },
                    "ai_read_enabled": { "type": "boolean", "default": false },
                    "ai_write_enabled": { "type": "boolean", "default": false }
                }
            }),
        },
        McpToolDefinition {
            name: "integration_disconnect",
            description: "Disconnect an external accounting integration, clear stored OAuth tokens, and revoke AI read/write access.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id"],
                "properties": { "organization_id": org_prop(), "integration_id": id_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "integration_ai_permissions_update",
            description: "Grant or revoke explicit LLM/AI read and write access (ai_read_enabled / ai_write_enabled) on a connected external accounting integration.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id", "ai_read_enabled", "ai_write_enabled"],
                "properties": {
                    "organization_id": org_prop(),
                    "integration_id": id_prop(),
                    "ai_read_enabled": { "type": "boolean" },
                    "ai_write_enabled": { "type": "boolean" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "integration_oauth_authorize_url",
            description: "Generate a PKCE-enabled OAuth2 authorization URL and state token for connecting an external accounting provider.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id", "redirect_uri"],
                "properties": {
                    "organization_id": org_prop(),
                    "integration_id": id_prop(),
                    "redirect_uri": { "type": "string" },
                    "scopes": { "type": "array", "items": { "type": "string" } },
                    "use_pkce": { "type": "boolean", "default": true }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "integration_oauth_callback",
            description: "Exchange an OAuth2 authorization code for provider tokens and mark the integration connected.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id", "code", "redirect_uri"],
                "properties": {
                    "organization_id": org_prop(),
                    "integration_id": id_prop(),
                    "code": { "type": "string" },
                    "state": { "type": "string" },
                    "redirect_uri": { "type": "string" },
                    "external_realm_id": { "type": "string" },
                    "token_url_override": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "integration_test_connection",
            description: "Test live API connectivity to the external accounting platform (requires LLM Read permission on the integration).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id"],
                "properties": { "organization_id": org_prop(), "integration_id": id_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "integration_status",
            description: "Get detailed connection status, masked credential metadata, sync job history, and sync logs for an integration.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id"],
                "properties": { "organization_id": org_prop(), "integration_id": id_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "integration_remote_read",
            description: "Read live accounting records (accounts, customers, suppliers, invoices, bills, journals) directly from Xero, QuickBooks, DATEV, etc. Requires integration:read AND ai_read_enabled.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id", "entity_type"],
                "properties": {
                    "organization_id": org_prop(),
                    "integration_id": id_prop(),
                    "entity_type": { "type": "string", "enum": ["accounts", "customers", "suppliers", "invoices", "bills", "journals"] },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "integration_remote_write",
            description: "Write an account, invoice, bill, or balanced double-entry journal directly onto Xero, QuickBooks, DATEV, etc. Requires integration:write AND ai_write_enabled.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id", "entity_type"],
                "properties": {
                    "organization_id": org_prop(),
                    "integration_id": id_prop(),
                    "entity_type": { "type": "string", "enum": ["account", "invoice", "bill", "journal"] },
                    "local_entity_id": { "type": "string", "format": "uuid" },
                    "account": { "type": "object" },
                    "invoice": { "type": "object" },
                    "bill": { "type": "object" },
                    "journal": { "type": "object" }
                }
            }),
        },
        McpToolDefinition {
            name: "integration_import",
            description: "Import accounts, customers, suppliers, invoices, bills, and journals in dependency order from an external accounting platform into LedgerAI with deduplication. Requires integration:sync AND ai_read_enabled.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "integration_id": id_prop(),
                    "entity_types": { "type": "array", "items": { "type": "string" } },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "integration_export",
            description: "Export unmapped local Chart of Accounts entries to an external accounting system. Requires integration:sync, integration:write, AND ai_write_enabled.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "integration_id": id_prop(),
                    "entity_types": { "type": "array", "items": { "type": "string" } },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "integration_sync",
            description: "Run an import, export, or bidirectional sync job on an external accounting integration (respects AI Read / AI Write permission flags).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id", "direction"],
                "properties": {
                    "organization_id": org_prop(),
                    "integration_id": id_prop(),
                    "direction": { "type": "string", "enum": ["import", "export", "bidirectional"] },
                    "entity_types": { "type": "array", "items": { "type": "string" } },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "integration_mappings_list",
            description: "List entity ID mappings between LedgerAI and the external accounting system.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id"],
                "properties": { "organization_id": org_prop(), "integration_id": id_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "integration_mapping_upsert",
            description: "Map a local LedgerAI entity ID to an external provider entity ID/code.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "integration_id", "entity_type", "local_entity_id", "external_entity_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "integration_id": id_prop(),
                    "entity_type": { "type": "string" },
                    "local_entity_id": id_prop(),
                    "external_entity_id": { "type": "string" },
                    "external_code": { "type": "string" },
                    "external_name": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
    ]
}

fn parse<T: for<'de> Deserialize<'de>>(args: Value) -> Result<T, AppError> {
    serde_json::from_value(args)
        .map_err(|e| AppError::Validation(format!("Invalid arguments: {}", e)))
}

#[derive(Deserialize)]
struct OrgArgs {
    organization_id: Uuid,
}

#[derive(Deserialize)]
struct IntIdArgs {
    organization_id: Uuid,
    integration_id: Uuid,
}

#[derive(Deserialize)]
struct ConnectArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    req: ConnectIntegrationRequest,
}

#[derive(Deserialize)]
struct AiPermArgs {
    organization_id: Uuid,
    integration_id: Uuid,
    ai_read_enabled: bool,
    ai_write_enabled: bool,
}

#[derive(Deserialize)]
struct RemoteReadArgs {
    organization_id: Uuid,
    integration_id: Uuid,
    entity_type: String,
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct RemoteWriteArgs {
    organization_id: Uuid,
    integration_id: Uuid,
    entity_type: String,
    local_entity_id: Option<Uuid>,
    account: Option<WriteAccountPayload>,
    invoice: Option<WriteInvoicePayload>,
    bill: Option<WriteBillPayload>,
    journal: Option<WriteJournalPayload>,
}

#[derive(Deserialize)]
struct SyncArgs {
    organization_id: Uuid,
    integration_id: Uuid,
    direction: Option<String>,
    entity_types: Option<Vec<String>>,
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct MappingArgs {
    organization_id: Uuid,
    integration_id: Uuid,
    #[serde(flatten)]
    req: UpsertMappingRequest,
}

#[derive(Deserialize)]
struct OAuthAuthorizeArgs {
    organization_id: Uuid,
    integration_id: Uuid,
    #[serde(flatten)]
    req: AuthorizeUrlRequest,
}

#[derive(Deserialize)]
struct OAuthCallbackArgs {
    organization_id: Uuid,
    integration_id: Uuid,
    #[serde(flatten)]
    req: OAuthCallbackRequest,
}

pub async fn call_integration_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match name {
        "integration_providers" => Some(Ok(serde_json::to_value(
            IntegrationService::list_providers(),
        )
        .unwrap_or(Value::Null))),
        "integration_list" => Some(
            async {
                let a: OrgArgs = parse(arguments)?;
                let res = IntegrationService::list(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "integration_connect" => Some(
            async {
                let a: ConnectArgs = parse(arguments)?;
                let res = IntegrationService::connect(pool, ctx, a.organization_id, a.req).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "integration_disconnect" => Some(
            async {
                let a: IntIdArgs = parse(arguments)?;
                let res =
                    IntegrationService::disconnect(pool, ctx, a.organization_id, a.integration_id)
                        .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "integration_ai_permissions_update" => Some(
            async {
                let a: AiPermArgs = parse(arguments)?;
                let res = IntegrationService::update_ai_permissions(
                    pool,
                    ctx,
                    a.organization_id,
                    a.integration_id,
                    UpdateAiPermissionsRequest {
                        ai_read_enabled: a.ai_read_enabled,
                        ai_write_enabled: a.ai_write_enabled,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "integration_oauth_authorize_url" => Some(
            async {
                let a: OAuthAuthorizeArgs = parse(arguments)?;
                let res = IntegrationService::build_authorize_url(
                    pool,
                    ctx,
                    a.organization_id,
                    a.integration_id,
                    a.req,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "integration_oauth_callback" => Some(
            async {
                let a: OAuthCallbackArgs = parse(arguments)?;
                let res = IntegrationService::handle_oauth_callback(
                    pool,
                    ctx,
                    a.organization_id,
                    a.integration_id,
                    a.req,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "integration_test_connection" => Some(
            async {
                let a: IntIdArgs = parse(arguments)?;
                let res = IntegrationService::test_connection(
                    pool,
                    ctx,
                    a.organization_id,
                    a.integration_id,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "integration_status" => Some(
            async {
                let a: IntIdArgs = parse(arguments)?;
                let res =
                    IntegrationService::get(pool, ctx, a.organization_id, a.integration_id).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "integration_remote_read" => Some(
            async {
                let a: RemoteReadArgs = parse(arguments)?;
                let res = IntegrationService::remote_read(
                    pool,
                    ctx,
                    a.organization_id,
                    a.integration_id,
                    RemoteReadRequest {
                        entity_type: a.entity_type,
                        limit: a.limit,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "integration_remote_write" => Some(
            async {
                let a: RemoteWriteArgs = parse(arguments)?;
                let res = IntegrationService::remote_write(
                    pool,
                    ctx,
                    a.organization_id,
                    a.integration_id,
                    RemoteWriteRequest {
                        entity_type: a.entity_type,
                        local_entity_id: a.local_entity_id,
                        account: a.account,
                        invoice: a.invoice,
                        bill: a.bill,
                        journal: a.journal,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "integration_import" | "integration_export" | "integration_sync" => Some(
            async {
                let a: SyncArgs = parse(arguments)?;
                let direction = match name {
                    "integration_import" => "import".to_string(),
                    "integration_export" => "export".to_string(),
                    _ => a.direction.unwrap_or_else(|| "bidirectional".to_string()),
                };
                let res = IntegrationService::run_sync(
                    pool,
                    ctx,
                    a.organization_id,
                    a.integration_id,
                    RunSyncRequest {
                        direction,
                        entity_types: a.entity_types,
                        limit: a.limit,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "integration_mappings_list" => Some(
            async {
                let a: IntIdArgs = parse(arguments)?;
                let res = IntegrationService::list_mappings(
                    pool,
                    ctx,
                    a.organization_id,
                    a.integration_id,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "integration_mapping_upsert" => Some(
            async {
                let a: MappingArgs = parse(arguments)?;
                let res = IntegrationService::upsert_mapping(
                    pool,
                    ctx,
                    a.organization_id,
                    a.integration_id,
                    a.req,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        _ => None,
    }
}
