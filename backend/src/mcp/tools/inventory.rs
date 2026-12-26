use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError};
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::inventory::{
    model::{CreateInventoryItemRequest, InventoryFilter, RecordStockMovementRequest},
    service::InventoryService,
};

fn org_prop() -> Value {
    json!({ "type": "string", "format": "uuid" })
}

pub fn inventory_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        McpToolDefinition {
            name: "inventory_item_list",
            description: "List inventory SKUs with perpetual quantities, weighted-average unit costs, and reorder levels.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "search": { "type": "string" },
                    "active_only": { "type": "boolean" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "inventory_valuation_get",
            description: "Get the organization's real-time inventory valuation summary, total units, total valuation, and low-stock counts.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop()
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "inventory_item_create",
            description: "Create a new tracked inventory SKU linked to asset Inventory and COGS GL accounts.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "sku", "name"],
                "properties": {
                    "organization_id": org_prop(),
                    "sku": { "type": "string" },
                    "name": { "type": "string" },
                    "description": { "type": "string" },
                    "unit_of_measure": { "type": "string" },
                    "valuation_method": { "type": "string", "enum": ["weighted_average"] },
                    "sale_price": { "type": "string" },
                    "reorder_point": { "type": "string" },
                    "inventory_account_id": { "type": "string", "format": "uuid" },
                    "cogs_account_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "inventory_movement_list",
            description: "List perpetual stock movements and their linked general ledger journal entry IDs.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "item_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "inventory_movement_record",
            description: "Record an inventory purchase receipt, sale issue, opening balance, or stock adjustment with atomic double-entry GL posting.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "item_id", "movement_type", "movement_date", "quantity"],
                "properties": {
                    "organization_id": org_prop(),
                    "item_id": { "type": "string", "format": "uuid" },
                    "movement_type": {
                        "type": "string",
                        "enum": ["purchase_receipt", "sale_issue", "adjustment_in", "adjustment_out", "opening_balance"]
                    },
                    "movement_date": { "type": "string", "format": "date" },
                    "quantity": { "type": "string" },
                    "unit_cost": { "type": "string" },
                    "reference": { "type": "string" },
                    "notes": { "type": "string" },
                    "offset_account_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
    ]
}

#[derive(Deserialize)]
struct ListItemsArgs {
    organization_id: Uuid,
    search: Option<String>,
    active_only: Option<bool>,
}

#[derive(Deserialize)]
struct OrgOnlyArgs {
    organization_id: Uuid,
}

#[derive(Deserialize)]
struct CreateItemArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreateInventoryItemRequest,
}

#[derive(Deserialize)]
struct ListMovementsArgs {
    organization_id: Uuid,
    item_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct RecordMovementArgs {
    organization_id: Uuid,
    item_id: Uuid,
    #[serde(flatten)]
    payload: RecordStockMovementRequest,
}

pub async fn call_inventory_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match name {
        "inventory_item_list" => Some(
            async {
                let args: ListItemsArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let items = InventoryService::list_items(
                    pool,
                    ctx,
                    args.organization_id,
                    InventoryFilter {
                        search: args.search,
                        active_only: args.active_only,
                    },
                )
                .await?;
                Ok(json!({ "items": items }))
            }
            .await,
        ),
        "inventory_valuation_get" => Some(
            async {
                let args: OrgOnlyArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let val = InventoryService::get_valuation(pool, ctx, args.organization_id).await?;
                Ok(json!(val))
            }
            .await,
        ),
        "inventory_item_create" => Some(
            async {
                let args: CreateItemArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let item =
                    InventoryService::create_item(pool, ctx, args.organization_id, args.payload)
                        .await?;
                Ok(json!(item))
            }
            .await,
        ),
        "inventory_movement_list" => Some(
            async {
                let args: ListMovementsArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let movements =
                    InventoryService::list_movements(pool, ctx, args.organization_id, args.item_id)
                        .await?;
                Ok(json!({ "movements": movements }))
            }
            .await,
        ),
        "inventory_movement_record" => Some(
            async {
                let args: RecordMovementArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let movement = InventoryService::record_movement(
                    pool,
                    ctx,
                    args.organization_id,
                    args.item_id,
                    args.payload,
                )
                .await?;
                Ok(json!(movement))
            }
            .await,
        ),
        _ => None,
    }
}
