pub mod accounting;
pub mod assets_budgets;
pub mod banking;
pub mod billing;
pub mod commercial;
pub mod documents;
pub mod integrations;
pub mod inventory;
pub mod payroll;
pub mod recurring;
pub mod reports;
pub mod taxation;
pub mod zoho_suite;

use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::service::{AuthService, CreateMcpTokenRequest};
use crate::common::{
    context::AuthContext, error::AppError, export::encode_base64, pagination::PaginationParams,
};
use crate::config::AppConfig;
use crate::mcp::{permissions::required_permission_for_tool, protocol::McpToolDefinition};
use crate::modules::{
    ai_chat::{model::SendAiChatRequest, service::AiChatService},
    audit::{
        model::{AuditLogFilter, UpsertWorkpaperRequest},
        service::AuditService,
    },
    error_logs::{model::ErrorLogFilter, service::ErrorLogService},
    organizations::{
        model::{
            CreateOrganizationRequest, OrganizationFilter, UpdateOrganizationRequest,
            UpdateOrganizationSettingsRequest,
        },
        service::OrganizationService,
    },
    rbac::service::RbacService,
    tenants::{
        model::{AddTenantMemberRequest, UpdateTenantRequest},
        service::TenantService,
    },
    users::{model::UpdateUserPreferencesRequest, service::UserService},
};

/// Returns the catalog of MCP tools with JSON Input Schemas.
pub fn list_tool_definitions() -> Vec<McpToolDefinition> {
    let mut defs = vec![
        McpToolDefinition {
            name: "auth_me",
            description: "Retrieve the authenticated user profile, active tenant, effective RBAC permissions, and available tenants.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "user_preferences_update",
            description: "Update the authenticated user's preferred interface/report language (en, ar, es, fr, hi, de, ja).",
            input_schema: json!({
                "type": "object",
                "required": ["preferred_language"],
                "properties": {
                    "preferred_language": { "type": "string", "enum": ["en", "ar", "es", "fr", "hi", "de", "ja"] }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tenant_get",
            description: "Retrieve the authenticated tenant profile and settings.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tenant_update",
            description: "Update the authenticated tenant's name or configuration settings.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "minLength": 2, "maxLength": 255 },
                    "settings": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tenant_member_list",
            description: "List users belonging to the authenticated tenant along with their assigned RBAC role.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tenant_member_add",
            description: "Invite or add a user to the authenticated tenant with an assigned RBAC role.",
            input_schema: json!({
                "type": "object",
                "required": ["email", "role_slug"],
                "properties": {
                    "email": { "type": "string", "format": "email" },
                    "full_name": { "type": "string" },
                    "password": { "type": "string", "minLength": 8 },
                    "role_slug": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "rbac_role_list",
            description: "List available RBAC roles and their granted permission codes.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "rbac_permission_list",
            description: "List all system permission codes grouped by module.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "mcp_token_list",
            description: "List issued MCP access tokens (prefix, scopes, allowed organization IDs, revocation, and last used timestamp).",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "mcp_token_create",
            description: "Issue a new scoped, optionally organization-restricted MCP token for an external application or AI agent.",
            input_schema: json!({
                "type": "object",
                "required": ["name", "scopes"],
                "properties": {
                    "name": { "type": "string", "minLength": 2, "maxLength": 255 },
                    "scopes": { "type": "array", "items": { "type": "string" }, "minItems": 1 },
                    "allowed_organization_ids": { "type": "array", "items": { "type": "string", "format": "uuid" } },
                    "is_service_account": { "type": "boolean", "default": true },
                    "expires_in_days": { "type": "integer", "minimum": 1 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "mcp_token_revoke",
            description: "Revoke an active MCP access token by ID so it can no longer authenticate.",
            input_schema: json!({
                "type": "object",
                "required": ["token_id"],
                "properties": {
                    "token_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "organization_list",
            description: "List organizations belonging to the authenticated tenant with optional filtering and pagination.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "status": { "type": "string", "enum": ["active", "archived"] },
                    "search": { "type": "string" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "organization_get",
            description: "Retrieve an organization and its accounting settings by organization ID.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "organization_create",
            description: "Create a new organization (legal entity) with functional currency, full accounting/reporting/AI/MCP/integration features, default Chart of Accounts, current fiscal year periods, and country tax codes. No cap on total companies.",
            input_schema: json!({
                "type": "object",
                "required": ["name", "code", "legal_name", "country_code", "functional_currency"],
                "properties": {
                    "name": { "type": "string", "minLength": 2, "maxLength": 255 },
                    "code": { "type": "string", "minLength": 2, "maxLength": 64 },
                    "legal_name": { "type": "string", "minLength": 2, "maxLength": 255 },
                    "tax_id": { "type": "string" },
                    "country_code": { "type": "string", "minLength": 2, "maxLength": 2 },
                    "functional_currency": { "type": "string", "minLength": 3, "maxLength": 3 },
                    "default_language": { "type": "string" },
                    "timezone": { "type": "string" },
                    "fiscal_year_start_month": { "type": "integer", "minimum": 1, "maximum": 12 },
                    "accounting_basis": { "type": "string", "enum": ["accrual", "cash"] },
                    "accounting_framework": { "type": "string", "enum": ["ifrs", "ifrs_sme", "us_gaap", "local"] },
                    "coa_template": { "type": "string", "enum": ["ifrs_standard", "us_gaap_standard", "none"], "description": "Chart of Accounts template to initialize (defaults automatically based on accounting_framework; pass 'none' to skip)" },
                    "generate_fiscal_year": { "type": "integer", "minimum": 2000, "maximum": 2100, "description": "Fiscal year to generate 12 monthly accounting periods (defaults to current calendar year)" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "organization_update",
            description: "Update an active organization's profile metadata and base/functional currency.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "name": { "type": "string", "minLength": 2, "maxLength": 255 },
                    "legal_name": { "type": "string", "minLength": 2, "maxLength": 255 },
                    "tax_id": { "type": "string" },
                    "country_code": { "type": "string", "minLength": 2, "maxLength": 2 },
                    "functional_currency": { "type": "string", "minLength": 3, "maxLength": 3, "description": "ISO 4217 base/functional currency code (e.g., USD, EUR, GBP, INR)" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "organization_archive",
            description: "Archive an organization within the current tenant.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "organization_settings_get",
            description: "Get accounting, localization, and approval settings for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "organization_settings_update",
            description: "Update accounting, localization, and approval settings for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "default_language": { "type": "string" },
                    "timezone": { "type": "string" },
                    "date_format": { "type": "string" },
                    "number_format": { "type": "string" },
                    "fiscal_year_start_month": { "type": "integer", "minimum": 1, "maximum": 12 },
                    "accounting_basis": { "type": "string", "enum": ["accrual", "cash"] },
                    "accounting_framework": { "type": "string", "enum": ["ifrs", "ifrs_sme", "us_gaap", "local"] },
                    "require_journal_approval": { "type": "boolean" },
                    "extra_settings": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "currency_list",
            description: "List active ISO 4217 currencies supported by the platform.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "audit_log_list",
            description: "Query immutable audit logs for the current tenant.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "resource_type": { "type": "string" },
                    "action": { "type": "string" },
                    "source_interface": { "type": "string" },
                    "search": { "type": "string" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "audit_health_check",
            description: "Run automated CPA audit control checks, anomaly detection (SoD, duplicate bills, outliers, weekend/backdated cutoff, bank recon, tax filings), and calculate an Audit Health Score for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": { "type": "string", "format": "uuid" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "audit_provenance_trace",
            description: "Trace full audit provenance from a financial document (invoice, bill, journal_entry, inventory_movement, payroll_run, tax_return) to its GL journal entry, immutable audit logs, and workpapers.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "resource_type", "resource_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "resource_type": { "type": "string" },
                    "resource_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "audit_workpaper_list",
            description: "List auditor workpaper sign-offs, notes, and cleared/flagged statuses for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": { "type": "string", "format": "uuid" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "audit_workpaper_upsert",
            description: "Create or update an auditor workpaper review sign-off (in_review, cleared, flagged, resolved) with investigation notes.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "finding_key", "category", "severity", "status", "title", "auditor_notes"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "finding_key": { "type": "string" },
                    "category": { "type": "string" },
                    "severity": { "type": "string", "enum": ["critical", "high", "medium", "low", "info"] },
                    "status": { "type": "string", "enum": ["open", "in_review", "cleared", "flagged", "resolved"] },
                    "title": { "type": "string" },
                    "resource_type": { "type": "string" },
                    "resource_id": { "type": "string", "format": "uuid" },
                    "auditor_notes": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "audit_pack_export",
            description: "Export the Audit Readiness & Control Pack (findings, workpapers, audit health score) as PDF, XLSX, CSV, or JSON.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "format": { "type": "string", "enum": ["pdf", "xlsx", "csv", "json"], "default": "json" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "error_log_list",
            description: "Query persistent system and application error logs for the current tenant.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "severity": { "type": "string", "enum": ["warn", "error", "critical"] },
                    "source": { "type": "string" },
                    "resolved": { "type": "boolean" },
                    "search": { "type": "string" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "error_log_resolve",
            description: "Mark a persistent error log entry as resolved.",
            input_schema: json!({
                "type": "object",
                "required": ["error_log_id"],
                "properties": {
                    "error_log_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "ai_chat_config_get",
            description: "Inspect the active OpenRouter AI configuration, model options, and key availability for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "ai_chat_sessions_list",
            description: "List recent AI financial assistant chat sessions for the user in an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "ai_chat_ask",
            description: "Ask the OpenRouter AI Financial Assistant a question or request an authorized accounting task.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "message"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "session_id": { "type": "string", "format": "uuid" },
                    "message": { "type": "string" },
                    "model": { "type": "string" },
                    "execute_actions": { "type": "boolean", "default": true }
                },
                "additionalProperties": false
            }),
        },
    ];
    defs.extend(accounting::accounting_tool_definitions());
    defs.extend(billing::billing_tool_definitions());
    defs.extend(banking::banking_tool_definitions());
    defs.extend(reports::reporting_tool_definitions());
    defs.extend(integrations::integration_tool_definitions());
    defs.extend(inventory::inventory_tool_definitions());
    defs.extend(payroll::payroll_tool_definitions());
    defs.extend(taxation::taxation_tool_definitions());
    defs.extend(commercial::commercial_tool_definitions());
    defs.extend(recurring::recurring_tool_definitions());
    defs.extend(assets_budgets::assets_budgets_tool_definitions());
    defs.extend(documents::document_tool_definitions());
    defs.extend(zoho_suite::zoho_suite_tool_definitions());
    defs
}

#[derive(Deserialize)]
struct OrgIdArg {
    organization_id: Uuid,
}

#[derive(Deserialize)]
struct OrgListArgs {
    status: Option<String>,
    search: Option<String>,
    #[serde(default = "default_page")]
    page: i64,
    #[serde(default = "default_per_page")]
    per_page: i64,
}

#[derive(Deserialize)]
struct OrgUpdateArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: UpdateOrganizationRequest,
}

#[derive(Deserialize)]
struct OrgSettingsUpdateArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: UpdateOrganizationSettingsRequest,
}

#[derive(Deserialize)]
struct AuditListArgs {
    organization_id: Option<Uuid>,
    resource_type: Option<String>,
    action: Option<String>,
    source_interface: Option<String>,
    search: Option<String>,
    #[serde(default = "default_page")]
    page: i64,
    #[serde(default = "default_per_page")]
    per_page: i64,
}

#[derive(Deserialize)]
struct AuditTraceArgs {
    organization_id: Uuid,
    resource_type: String,
    resource_id: Uuid,
}

#[derive(Deserialize)]
struct AuditWorkpaperArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: UpsertWorkpaperRequest,
}

#[derive(Deserialize)]
struct ErrorListArgs {
    severity: Option<String>,
    source: Option<String>,
    resolved: Option<bool>,
    search: Option<String>,
    #[serde(default = "default_page")]
    page: i64,
    #[serde(default = "default_per_page")]
    per_page: i64,
}

#[derive(Deserialize)]
struct ErrorResolveArg {
    error_log_id: Uuid,
}

#[derive(Deserialize)]
struct McpTokenRevokeArg {
    token_id: Uuid,
}

#[derive(Deserialize)]
struct AuditPackExportArg {
    organization_id: Uuid,
    format: Option<String>,
}

#[derive(Deserialize)]
struct AiChatAskArg {
    organization_id: Uuid,
    session_id: Option<Uuid>,
    message: String,
    model: Option<String>,
    execute_actions: Option<bool>,
}

fn default_page() -> i64 {
    1
}
fn default_per_page() -> i64 {
    25
}

fn parse_args<T: for<'de> Deserialize<'de>>(args: Value) -> Result<T, AppError> {
    serde_json::from_value(args)
        .map_err(|e| AppError::Validation(format!("Invalid arguments: {}", e)))
}

/// Executes an MCP tool call through the shared application services,
/// enforcing centralized MCP permission mappings, token scopes, and org allowlists.
pub async fn call_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    name: &str,
    arguments: Value,
) -> Result<Value, AppError> {
    let required_perm = required_permission_for_tool(name)
        .ok_or_else(|| AppError::NotFound(format!("Unknown MCP tool '{}'", name)))?;

    let org_id = arguments
        .get("organization_id")
        .and_then(|v| v.as_str())
        .map(Uuid::parse_str)
        .transpose()
        .map_err(|e| AppError::Validation(format!("Invalid organization_id UUID: {}", e)))?;

    RbacService::require_permission(pool, ctx, org_id, required_perm).await?;

    match name {
        "auth_me" => {
            let res = AuthService::me(pool, ctx).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "user_preferences_update" => {
            let req: UpdateUserPreferencesRequest = parse_args(arguments)?;
            let res = UserService::update_preferences(pool, ctx.user_id, req).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "tenant_get" => {
            let tenant = TenantService::get_current(pool, ctx).await?;
            Ok(serde_json::to_value(tenant).unwrap_or(Value::Null))
        }
        "tenant_update" => {
            let req: UpdateTenantRequest = parse_args(arguments)?;
            let tenant = TenantService::update_current(pool, ctx, req).await?;
            Ok(serde_json::to_value(tenant).unwrap_or(Value::Null))
        }
        "tenant_member_list" => {
            let res = TenantService::list_members(pool, ctx).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "tenant_member_add" => {
            let req: AddTenantMemberRequest = parse_args(arguments)?;
            let res = TenantService::add_member(pool, ctx, req).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "rbac_role_list" => {
            let res = RbacService::list_roles(pool, ctx).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "rbac_permission_list" => {
            let res = RbacService::list_permissions(pool, ctx).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "mcp_token_list" => {
            let res = AuthService::list_mcp_tokens(pool, ctx).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "mcp_token_create" => {
            let req: CreateMcpTokenRequest = parse_args(arguments)?;
            let res = AuthService::create_mcp_token(pool, ctx, req).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "mcp_token_revoke" => {
            let args: McpTokenRevokeArg = parse_args(arguments)?;
            AuthService::revoke_mcp_token(pool, ctx, args.token_id).await?;
            Ok(json!({ "revoked": true, "token_id": args.token_id }))
        }
        "organization_list" => {
            let args: OrgListArgs = parse_args(arguments)?;
            let res = OrganizationService::list(
                pool,
                ctx,
                OrganizationFilter {
                    status: args.status,
                    search: args.search,
                },
                PaginationParams {
                    page: args.page,
                    per_page: args.per_page,
                },
            )
            .await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "organization_get" => {
            let args: OrgIdArg = parse_args(arguments)?;
            let res = OrganizationService::get(pool, ctx, args.organization_id).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "organization_create" => {
            let req: CreateOrganizationRequest = parse_args(arguments)?;
            let res = OrganizationService::create(pool, ctx, req).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "organization_update" => {
            let args: OrgUpdateArgs = parse_args(arguments)?;
            let res =
                OrganizationService::update(pool, ctx, args.organization_id, args.payload).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "organization_archive" => {
            let args: OrgIdArg = parse_args(arguments)?;
            let res = OrganizationService::archive(pool, ctx, args.organization_id).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "organization_settings_get" => {
            let args: OrgIdArg = parse_args(arguments)?;
            let res = OrganizationService::get_settings(pool, ctx, args.organization_id).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "organization_settings_update" => {
            let args: OrgSettingsUpdateArgs = parse_args(arguments)?;
            let res =
                OrganizationService::update_settings(pool, ctx, args.organization_id, args.payload)
                    .await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "currency_list" => {
            let _ = OrganizationService::list(
                pool,
                ctx,
                OrganizationFilter {
                    status: None,
                    search: None,
                },
                PaginationParams {
                    page: 1,
                    per_page: 1,
                },
            )
            .await?;
            let currencies = OrganizationService::list_currencies(pool).await?;
            Ok(serde_json::to_value(currencies).unwrap_or(Value::Null))
        }
        "audit_log_list" => {
            let args: AuditListArgs = parse_args(arguments)?;
            let res = AuditService::list(
                pool,
                ctx,
                AuditLogFilter {
                    organization_id: args.organization_id,
                    resource_type: args.resource_type,
                    action: args.action,
                    source_interface: args.source_interface,
                    search: args.search,
                },
                PaginationParams {
                    page: args.page,
                    per_page: args.per_page,
                },
            )
            .await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "audit_health_check" => {
            let args: OrgIdArg = parse_args(arguments)?;
            let res = AuditService::run_workbench(pool, ctx, args.organization_id).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "audit_provenance_trace" => {
            let args: AuditTraceArgs = parse_args(arguments)?;
            let res = AuditService::trace_provenance(
                pool,
                ctx,
                args.organization_id,
                &args.resource_type,
                args.resource_id,
            )
            .await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "audit_workpaper_list" => {
            let args: OrgIdArg = parse_args(arguments)?;
            let res = AuditService::list_workpapers(pool, ctx, args.organization_id).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "audit_workpaper_upsert" => {
            let args: AuditWorkpaperArgs = parse_args(arguments)?;
            let res = AuditService::upsert_workpaper(pool, ctx, args.organization_id, args.payload)
                .await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "audit_pack_export" => {
            let args: AuditPackExportArg = parse_args(arguments)?;
            let fmt = args.format.as_deref().unwrap_or("json");
            let (filename, content_type, bytes) =
                AuditService::export_audit_pack(pool, ctx, args.organization_id, fmt).await?;
            let is_text = content_type.starts_with("text/") || content_type.contains("json");
            Ok(if is_text {
                json!({
                    "filename": filename,
                    "content_type": content_type,
                    "encoding": "utf-8",
                    "content": String::from_utf8_lossy(&bytes)
                })
            } else {
                json!({
                    "filename": filename,
                    "content_type": content_type,
                    "encoding": "base64",
                    "content": encode_base64(&bytes)
                })
            })
        }
        "error_log_list" => {
            let args: ErrorListArgs = parse_args(arguments)?;
            let res = ErrorLogService::list(
                pool,
                ctx,
                ErrorLogFilter {
                    severity: args.severity,
                    source: args.source,
                    resolved: args.resolved,
                    search: args.search,
                },
                PaginationParams {
                    page: args.page,
                    per_page: args.per_page,
                },
            )
            .await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "error_log_resolve" => {
            let args: ErrorResolveArg = parse_args(arguments)?;
            let res = ErrorLogService::resolve(pool, ctx, args.error_log_id).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "ai_chat_config_get" => {
            let args: OrgIdArg = parse_args(arguments)?;
            let cfg = AppConfig::from_env().map_err(|e| AppError::Internal(e.to_string()))?;
            let res = AiChatService::get_config(pool, &cfg, ctx, args.organization_id).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "ai_chat_sessions_list" => {
            let args: OrgIdArg = parse_args(arguments)?;
            let res = AiChatService::list_sessions(pool, ctx, args.organization_id).await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        "ai_chat_ask" => {
            let args: AiChatAskArg = parse_args(arguments)?;
            let cfg = AppConfig::from_env().map_err(|e| AppError::Internal(e.to_string()))?;
            let res = Box::pin(AiChatService::send_message(
                pool,
                &cfg,
                ctx,
                args.organization_id,
                SendAiChatRequest {
                    session_id: args.session_id,
                    message: args.message,
                    model: args.model,
                    execute_actions: args.execute_actions,
                    voice_mode: None,
                    attachment: None,
                    attachment_document_ids: None,
                },
            ))
            .await?;
            Ok(serde_json::to_value(res).unwrap_or(Value::Null))
        }
        other => {
            if let Some(res) =
                accounting::call_accounting_tool(pool, ctx, other, arguments.clone()).await
            {
                res
            } else if let Some(res) =
                billing::call_billing_tool(pool, ctx, other, arguments.clone()).await
            {
                res
            } else if let Some(res) =
                banking::call_banking_tool(pool, ctx, other, arguments.clone()).await
            {
                res
            } else if let Some(res) =
                reports::call_reporting_tool(pool, ctx, other, arguments.clone()).await
            {
                res
            } else if let Some(res) =
                integrations::call_integration_tool(pool, ctx, other, arguments.clone()).await
            {
                res
            } else if let Some(res) =
                inventory::call_inventory_tool(pool, ctx, other, arguments.clone()).await
            {
                res
            } else if let Some(res) =
                payroll::call_payroll_tool(pool, ctx, other, arguments.clone()).await
            {
                res
            } else if let Some(res) =
                taxation::call_taxation_tool(pool, ctx, other, arguments.clone()).await
            {
                res
            } else if let Some(res) =
                commercial::call_commercial_tool(pool, ctx, other, arguments.clone()).await
            {
                res
            } else if let Some(res) =
                recurring::call_recurring_tool(pool, ctx, other, arguments.clone()).await
            {
                res
            } else if let Some(res) =
                assets_budgets::call_assets_budgets_tool(pool, ctx, other, arguments.clone()).await
            {
                res
            } else if let Some(res) =
                documents::call_document_tool(pool, ctx, other, arguments.clone()).await
            {
                res
            } else if let Some(res) =
                zoho_suite::call_zoho_suite_tool(pool, ctx, other, arguments).await
            {
                res
            } else {
                Err(AppError::NotFound(format!("Unknown MCP tool '{}'", other)))
            }
        }
    }
}
