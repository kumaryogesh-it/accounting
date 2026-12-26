use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct InventoryItem {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub sku: String,
    pub name: String,
    pub description: String,
    pub unit_of_measure: String,
    pub valuation_method: String,
    #[schema(value_type = String)]
    pub quantity_on_hand: Decimal,
    #[schema(value_type = String)]
    pub unit_cost: Decimal,
    #[schema(value_type = String)]
    pub total_value: Decimal,
    #[schema(value_type = String)]
    pub sale_price: Decimal,
    #[schema(value_type = String)]
    pub reorder_point: Decimal,
    pub inventory_account_id: Option<Uuid>,
    pub cogs_account_id: Option<Uuid>,
    pub is_active: bool,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct InventoryMovement {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub item_id: Uuid,
    pub movement_number: String,
    pub movement_type: String,
    pub movement_date: NaiveDate,
    #[schema(value_type = String)]
    pub quantity: Decimal,
    #[schema(value_type = String)]
    pub unit_cost: Decimal,
    #[schema(value_type = String)]
    pub total_cost: Decimal,
    #[schema(value_type = String)]
    pub quantity_after: Decimal,
    #[schema(value_type = String)]
    pub avg_cost_after: Decimal,
    pub reference: Option<String>,
    pub notes: String,
    pub offset_account_id: Option<Uuid>,
    pub journal_entry_id: Option<Uuid>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct InventoryValuationSummary {
    pub organization_id: Uuid,
    pub currency_code: String,
    pub total_skus: usize,
    #[schema(value_type = String)]
    pub total_units: Decimal,
    #[schema(value_type = String)]
    pub total_valuation: Decimal,
    pub low_stock_count: usize,
    pub items: Vec<InventoryItem>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct InventoryFilter {
    pub search: Option<String>,
    pub active_only: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateInventoryItemRequest {
    pub sku: String,
    pub name: String,
    pub description: Option<String>,
    pub unit_of_measure: Option<String>,
    pub valuation_method: Option<String>,
    #[schema(value_type = Option<String>)]
    pub sale_price: Option<Decimal>,
    #[schema(value_type = Option<String>)]
    pub reorder_point: Option<Decimal>,
    pub inventory_account_id: Option<Uuid>,
    pub cogs_account_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct RecordStockMovementRequest {
    pub movement_type: String, // purchase_receipt | sale_issue | adjustment_in | adjustment_out | opening_balance
    pub movement_date: NaiveDate,
    #[schema(value_type = String)]
    pub quantity: Decimal,
    #[schema(value_type = Option<String>)]
    pub unit_cost: Option<Decimal>,
    pub reference: Option<String>,
    pub notes: Option<String>,
    pub offset_account_id: Option<Uuid>,
}
