use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError};
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::{
    budgets::{model::CreateBudgetRequest, service::BudgetsService},
    fixed_assets::{
        model::{DisposeAssetRequest, RegisterFixedAssetRequest, RunDepreciationRequest},
        service::FixedAssetsService,
    },
};

pub fn assets_budgets_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        McpToolDefinition {
            name: "fixed_asset_list",
            description: "List registered fixed assets and their accumulated depreciation & net book value.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": { "type": "string", "format": "uuid" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "fixed_asset_get",
            description: "Get a fixed asset record with its depreciation schedule and history.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "asset_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "asset_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "fixed_asset_register",
            description: "Register a depreciable fixed asset (straight_line or declining_balance) and optionally capitalize it.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "fixed_asset_run_depreciation",
            description: "Run monthly depreciation across active fixed assets for a depreciation date and post balanced GL journals.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "depreciation_date"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "depreciation_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "fixed_asset_dispose",
            description: "Dispose or sell a fixed asset and post balanced derecognition & gain/loss journal entries.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "asset_id", "disposal_date", "proceeds"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "asset_id": { "type": "string", "format": "uuid" },
                    "disposal_date": { "type": "string", "format": "date" },
                    "proceeds": { "type": "string" },
                    "proceeds_account_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "budget_list",
            description: "List organizational fiscal budgets.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": { "type": "string", "format": "uuid" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "budget_get",
            description: "Retrieve a fiscal budget and its monthly account line allocations by ID.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "budget_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "budget_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "budget_create",
            description: "Create a fiscal year budget with monthly account allocations.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "report_budget_vs_actual",
            description: "Generate a Budget vs Actual variance report comparing budgeted amounts against posted GL actuals.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "budget_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "budget_id": { "type": "string", "format": "uuid" },
                    "through_month": { "type": "integer", "minimum": 1, "maximum": 12 }
                },
                "additionalProperties": false
            }),
        },
    ]
}

fn parse<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, AppError> {
    serde_json::from_value(v).map_err(|e| AppError::Validation(format!("Invalid args: {}", e)))
}

#[derive(Deserialize)]
struct OrgArg {
    organization_id: Uuid,
}
#[derive(Deserialize)]
struct AssetIdArg {
    organization_id: Uuid,
    asset_id: Uuid,
}
#[derive(Deserialize)]
struct BudgetIdArg {
    organization_id: Uuid,
    budget_id: Uuid,
}
#[derive(Deserialize)]
struct RegisterArg {
    organization_id: Uuid,
    payload: RegisterFixedAssetRequest,
}
#[derive(Deserialize)]
struct DepArg {
    organization_id: Uuid,
    depreciation_date: NaiveDate,
}
#[derive(Deserialize)]
struct DisposeArg {
    organization_id: Uuid,
    asset_id: Uuid,
    disposal_date: NaiveDate,
    proceeds: Decimal,
    proceeds_account_id: Option<Uuid>,
}
#[derive(Deserialize)]
struct BudgetCreateArg {
    organization_id: Uuid,
    payload: CreateBudgetRequest,
}
#[derive(Deserialize)]
struct BudgetVsActualArg {
    organization_id: Uuid,
    budget_id: Uuid,
    through_month: Option<i32>,
}

pub async fn call_assets_budgets_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    tool_name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match tool_name {
        "fixed_asset_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = FixedAssetsService::list_assets(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "fixed_asset_get" => Some(
            async {
                let a: AssetIdArg = parse(arguments)?;
                let r =
                    FixedAssetsService::get_asset(pool, ctx, a.organization_id, a.asset_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "fixed_asset_register" => Some(
            async {
                let a: RegisterArg = parse(arguments)?;
                let r = FixedAssetsService::register_asset(pool, ctx, a.organization_id, a.payload)
                    .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "fixed_asset_run_depreciation" => Some(
            async {
                let a: DepArg = parse(arguments)?;
                let r = FixedAssetsService::run_depreciation(
                    pool,
                    ctx,
                    a.organization_id,
                    RunDepreciationRequest {
                        depreciation_date: a.depreciation_date,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "fixed_asset_dispose" => Some(
            async {
                let a: DisposeArg = parse(arguments)?;
                let r = FixedAssetsService::dispose_asset(
                    pool,
                    ctx,
                    a.organization_id,
                    a.asset_id,
                    DisposeAssetRequest {
                        disposal_date: a.disposal_date,
                        proceeds: a.proceeds,
                        proceeds_account_id: a.proceeds_account_id,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "budget_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = BudgetsService::list_budgets(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "budget_get" => Some(
            async {
                let a: BudgetIdArg = parse(arguments)?;
                let r =
                    BudgetsService::get_budget(pool, ctx, a.organization_id, a.budget_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "budget_create" => Some(
            async {
                let a: BudgetCreateArg = parse(arguments)?;
                let r =
                    BudgetsService::create_budget(pool, ctx, a.organization_id, a.payload).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "report_budget_vs_actual" => Some(
            async {
                let a: BudgetVsActualArg = parse(arguments)?;
                let r = BudgetsService::budget_vs_actual(
                    pool,
                    ctx,
                    a.organization_id,
                    a.budget_id,
                    a.through_month,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        _ => None,
    }
}
