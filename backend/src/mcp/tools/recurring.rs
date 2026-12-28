use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError};
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::recurring::{model::CreateRecurringTemplateRequest, service::RecurringService};

pub fn recurring_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        McpToolDefinition {
            name: "recurring_template_list",
            description: "List recurring invoice and bill templates configured for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "template_type": { "type": "string", "enum": ["invoice", "bill"] }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "recurring_template_create",
            description: "Create a recurring invoice or supplier bill schedule.",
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
            name: "recurring_template_toggle",
            description: "Pause or resume a recurring transaction schedule.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "template_id", "is_active"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "template_id": { "type": "string", "format": "uuid" },
                    "is_active": { "type": "boolean" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "recurring_template_delete",
            description: "Delete a recurring invoice or supplier bill template by ID.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "template_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "template_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "recurring_run_due",
            description: "Run all due recurring invoice and bill templates up to an effective date and advance their next run date.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "as_of_date": { "type": "string", "format": "date" }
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
struct ListArgs {
    organization_id: Uuid,
    template_type: Option<String>,
}
#[derive(Deserialize)]
struct CreateArgs {
    organization_id: Uuid,
    payload: CreateRecurringTemplateRequest,
}
#[derive(Deserialize)]
struct ToggleArgs {
    organization_id: Uuid,
    template_id: Uuid,
    is_active: bool,
}
#[derive(Deserialize)]
struct DeleteTemplateArgs {
    organization_id: Uuid,
    template_id: Uuid,
}
#[derive(Deserialize)]
struct RunDueArgs {
    organization_id: Uuid,
    as_of_date: Option<NaiveDate>,
}

pub async fn call_recurring_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    tool_name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match tool_name {
        "recurring_template_list" => Some(
            async {
                let a: ListArgs = parse(arguments)?;
                let r = RecurringService::list_templates(
                    pool,
                    ctx,
                    a.organization_id,
                    a.template_type.as_deref(),
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "recurring_template_create" => Some(
            async {
                let a: CreateArgs = parse(arguments)?;
                let r = RecurringService::create_template(pool, ctx, a.organization_id, a.payload)
                    .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "recurring_template_toggle" => Some(
            async {
                let a: ToggleArgs = parse(arguments)?;
                let r = RecurringService::toggle_template(
                    pool,
                    ctx,
                    a.organization_id,
                    a.template_id,
                    a.is_active,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "recurring_template_delete" => Some(
            async {
                let a: DeleteTemplateArgs = parse(arguments)?;
                RecurringService::delete_template(pool, ctx, a.organization_id, a.template_id)
                    .await?;
                Ok(json!({ "deleted": true, "template_id": a.template_id }))
            }
            .await,
        ),
        "recurring_run_due" => Some(
            async {
                let a: RunDueArgs = parse(arguments)?;
                let mut r =
                    RecurringService::run_due_templates(pool, ctx, a.organization_id, a.as_of_date)
                        .await?;
                let rj = RecurringService::run_due_recurring_journals(
                    pool,
                    ctx,
                    a.organization_id,
                    a.as_of_date,
                )
                .await?;
                r.generated_count += rj.generated_count;
                r.generated.extend(rj.generated);
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        _ => None,
    }
}
