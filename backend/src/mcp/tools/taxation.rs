use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError};
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::taxation::{
    model::{
        AddTaxRateVersionRequest, CalculateTaxRequest, CreateTaxCodeRequest,
        GenerateTaxReturnRequest, SettleTaxReturnRequest,
    },
    service::TaxationService,
};

fn org_prop() -> Value {
    json!({ "type": "string", "format": "uuid" })
}

pub fn taxation_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        McpToolDefinition {
            name: "tax_country_templates_list",
            description: "List supported country GST/VAT/Sales Tax regimes (IN, GB, AE, DE, FR, NL, ES, SG, AU, CA, US) and their default tax codes.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tax_profile_get",
            description: "Get the active organization's country compliance regime profile (GST/VAT authority, form name, statutory ID label, compliance disclaimer).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tax_code_list",
            description: "List configured GST/VAT/Sales Tax codes and current effective rates for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "country_code": { "type": "string" },
                    "active_only": { "type": "boolean" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tax_code_get",
            description: "Retrieve a tax code with its full rate version history by tax ID.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "tax_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "tax_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tax_code_create",
            description: "Create a custom GST/VAT/Sales Tax code with an effective-dated rate and optional component split (e.g. CGST/SGST).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "code", "name", "tax_type", "rate"],
                "properties": {
                    "organization_id": org_prop(),
                    "code": { "type": "string" },
                    "name": { "type": "string" },
                    "tax_type": { "type": "string", "enum": ["gst", "vat", "sales_tax", "withholding", "zero_rated", "exempt"] },
                    "country_code": { "type": "string" },
                    "applies_to": { "type": "string", "enum": ["sales", "purchases", "both"] },
                    "is_reverse_charge": { "type": "boolean" },
                    "hsn_sac_category": { "type": "string" },
                    "description": { "type": "string" },
                    "rate": { "type": "string" },
                    "effective_from": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tax_rate_add_version",
            description: "Add a new effective-dated tax rate version without mutating historical posted invoice/bill rates.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "tax_id", "rate", "effective_from"],
                "properties": {
                    "organization_id": org_prop(),
                    "tax_id": { "type": "string", "format": "uuid" },
                    "rate": { "type": "string" },
                    "effective_from": { "type": "string", "format": "date" },
                    "notes": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tax_bootstrap_country",
            description: "Provision country-specific GST/VAT/Sales Tax codes and rates from country compliance templates.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "country_code": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tax_calculate",
            description: "Calculate deterministic tax amounts, tax-inclusive/exclusive splits, and GST CGST+SGST vs IGST components for a date.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "amount"],
                "properties": {
                    "organization_id": org_prop(),
                    "tax_code_id": { "type": "string", "format": "uuid" },
                    "tax_code": { "type": "string" },
                    "amount": { "type": "string" },
                    "transaction_date": { "type": "string", "format": "date" },
                    "is_tax_inclusive": { "type": "boolean" },
                    "supply_scope": { "type": "string", "enum": ["intra_state", "inter_state"] }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tax_return_list",
            description: "List periodic GST / VAT / Sales Tax returns for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tax_return_get",
            description: "Retrieve a periodic GST / VAT / Sales Tax return and its box lines by return ID.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "return_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "return_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tax_return_generate",
            description: "Generate a periodic GST/VAT return with output tax, input tax credit (ITC), net tax payable, and country return boxes.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "period_start", "period_end"],
                "properties": {
                    "organization_id": org_prop(),
                    "period_start": { "type": "string", "format": "date" },
                    "period_end": { "type": "string", "format": "date" },
                    "notes": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tax_return_file",
            description: "Mark a draft GST/VAT return as filed.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "return_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "return_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "tax_return_settle",
            description: "Settle a filed GST/VAT return and post its balanced GL payment/refund journal entry.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "return_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "return_id": { "type": "string", "format": "uuid" },
                    "settlement_date": { "type": "string", "format": "date" },
                    "tax_account_id": { "type": "string", "format": "uuid" },
                    "cash_account_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
    ]
}

#[derive(Deserialize)]
struct OrgOnlyArgs {
    organization_id: Uuid,
}

#[derive(Deserialize)]
struct ListCodesArgs {
    organization_id: Uuid,
    country_code: Option<String>,
    active_only: Option<bool>,
}

#[derive(Deserialize)]
struct CreateCodeArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreateTaxCodeRequest,
}

#[derive(Deserialize)]
struct TaxIdArgs {
    organization_id: Uuid,
    tax_id: Uuid,
}

#[derive(Deserialize)]
struct AddRateArgs {
    organization_id: Uuid,
    tax_id: Uuid,
    #[serde(flatten)]
    payload: AddTaxRateVersionRequest,
}

#[derive(Deserialize)]
struct BootstrapArgs {
    organization_id: Uuid,
    country_code: Option<String>,
}

#[derive(Deserialize)]
struct CalcArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CalculateTaxRequest,
}

#[derive(Deserialize)]
struct GenerateReturnArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: GenerateTaxReturnRequest,
}

#[derive(Deserialize)]
struct ReturnIdArgs {
    organization_id: Uuid,
    return_id: Uuid,
}

#[derive(Deserialize)]
struct SettleReturnArgs {
    organization_id: Uuid,
    return_id: Uuid,
    #[serde(flatten)]
    payload: SettleTaxReturnRequest,
}

pub async fn call_taxation_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match name {
        "tax_country_templates_list" => Some(Ok(
            json!({ "regimes": TaxationService::list_country_templates() }),
        )),
        "tax_profile_get" => Some(
            async {
                let args: OrgOnlyArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let profile =
                    TaxationService::get_org_regime_info(pool, ctx, args.organization_id).await?;
                Ok(json!(profile))
            }
            .await,
        ),
        "tax_code_list" => Some(
            async {
                let args: ListCodesArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let codes = TaxationService::list_tax_codes(
                    pool,
                    ctx,
                    args.organization_id,
                    args.country_code.as_deref(),
                    args.active_only,
                )
                .await?;
                Ok(json!({ "codes": codes }))
            }
            .await,
        ),
        "tax_code_get" => Some(
            async {
                let args: TaxIdArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let detail =
                    TaxationService::get_tax_code(pool, ctx, args.organization_id, args.tax_id)
                        .await?;
                Ok(json!(detail))
            }
            .await,
        ),
        "tax_code_create" => Some(
            async {
                let args: CreateCodeArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let detail =
                    TaxationService::create_tax_code(pool, ctx, args.organization_id, args.payload)
                        .await?;
                Ok(json!(detail))
            }
            .await,
        ),
        "tax_rate_add_version" => Some(
            async {
                let args: AddRateArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let detail = TaxationService::add_rate_version(
                    pool,
                    ctx,
                    args.organization_id,
                    args.tax_id,
                    args.payload,
                )
                .await?;
                Ok(json!(detail))
            }
            .await,
        ),
        "tax_bootstrap_country" => Some(
            async {
                let args: BootstrapArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let codes = TaxationService::bootstrap_country_taxes(
                    pool,
                    ctx,
                    args.organization_id,
                    args.country_code.as_deref(),
                )
                .await?;
                Ok(json!({ "created_count": codes.len(), "codes": codes }))
            }
            .await,
        ),
        "tax_calculate" => Some(
            async {
                let args: CalcArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let res =
                    TaxationService::calculate_tax(pool, ctx, args.organization_id, args.payload)
                        .await?;
                Ok(json!(res))
            }
            .await,
        ),
        "tax_return_list" => Some(
            async {
                let args: OrgOnlyArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let returns =
                    TaxationService::list_returns(pool, ctx, args.organization_id).await?;
                Ok(json!({ "returns": returns }))
            }
            .await,
        ),
        "tax_return_get" => Some(
            async {
                let args: ReturnIdArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let ret =
                    TaxationService::get_return(pool, ctx, args.organization_id, args.return_id)
                        .await?;
                Ok(json!(ret))
            }
            .await,
        ),
        "tax_return_generate" => Some(
            async {
                let args: GenerateReturnArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let ret =
                    TaxationService::generate_return(pool, ctx, args.organization_id, args.payload)
                        .await?;
                Ok(json!(ret))
            }
            .await,
        ),
        "tax_return_file" => Some(
            async {
                let args: ReturnIdArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let ret =
                    TaxationService::file_return(pool, ctx, args.organization_id, args.return_id)
                        .await?;
                Ok(json!(ret))
            }
            .await,
        ),
        "tax_return_settle" => Some(
            async {
                let args: SettleReturnArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let ret = TaxationService::settle_return(
                    pool,
                    ctx,
                    args.organization_id,
                    args.return_id,
                    args.payload,
                )
                .await?;
                Ok(json!(ret))
            }
            .await,
        ),
        _ => None,
    }
}
