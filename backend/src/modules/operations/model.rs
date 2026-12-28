use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

// =============================================================================
// Price Lists
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct PriceList {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub currency_code: Option<String>,
    pub pricing_mode: String,
    pub markup_percent: Decimal,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct PriceListItem {
    pub id: Uuid,
    pub price_list_id: Uuid,
    pub inventory_item_id: Uuid,
    pub sku: String,
    pub item_name: String,
    pub custom_rate: Decimal,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PriceListDetail {
    pub price_list: PriceList,
    pub items: Vec<PriceListItem>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreatePriceListRequest {
    pub name: String,
    pub currency_code: Option<String>,
    pub pricing_mode: Option<String>,
    pub markup_percent: Option<Decimal>,
    #[serde(default)]
    pub items: Vec<PriceListItemInput>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PriceListItemInput {
    pub inventory_item_id: Uuid,
    pub custom_rate: Decimal,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ResolvedItemPrice {
    pub price_list_id: Uuid,
    pub inventory_item_id: Uuid,
    pub base_sale_price: Decimal,
    pub effective_rate: Decimal,
}

// =============================================================================
// Inventory Adjustments
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct InventoryAdjustment {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub adjustment_number: String,
    pub adjustment_date: NaiveDate,
    pub reason: String,
    pub notes: String,
    pub adjustment_account_id: Uuid,
    pub total_value_impact: Decimal,
    pub status: String,
    pub journal_entry_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct InventoryAdjustmentLine {
    pub id: Uuid,
    pub adjustment_id: Uuid,
    pub inventory_item_id: Uuid,
    pub sku: String,
    pub item_name: String,
    pub quantity_delta: Decimal,
    pub unit_cost: Decimal,
    pub value_impact: Decimal,
    pub movement_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct InventoryAdjustmentDetail {
    pub adjustment: InventoryAdjustment,
    pub lines: Vec<InventoryAdjustmentLine>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct AdjustmentLineInput {
    pub inventory_item_id: Uuid,
    pub quantity_delta: Decimal,
    pub unit_cost: Option<Decimal>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateInventoryAdjustmentRequest {
    pub adjustment_date: NaiveDate,
    pub reason: String,
    pub notes: Option<String>,
    pub adjustment_account_id: Option<Uuid>,
    pub lines: Vec<AdjustmentLineInput>,
}

// =============================================================================
// Employee Expense Claims & Billable Expenses
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ExpenseClaim {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub claim_number: String,
    pub employee_name: String,
    pub expense_date: NaiveDate,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub subtotal: Decimal,
    pub tax_total: Decimal,
    pub total_amount: Decimal,
    pub functional_total: Decimal,
    pub is_billable: bool,
    pub customer_id: Option<Uuid>,
    pub customer_name: Option<String>,
    pub markup_percent: Decimal,
    pub billed_invoice_id: Option<Uuid>,
    pub paid_through_account_id: Option<Uuid>,
    pub status: String,
    pub notes: String,
    pub journal_entry_id: Option<Uuid>,
    pub reimbursement_journal_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct ExpenseClaimLine {
    pub id: Uuid,
    pub claim_id: Uuid,
    pub line_number: i32,
    pub description: String,
    pub category: String,
    pub amount: Decimal,
    pub tax_amount: Decimal,
    pub expense_account_id: Uuid,
    pub tag_value_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ExpenseClaimDetail {
    pub claim: ExpenseClaim,
    pub lines: Vec<ExpenseClaimLine>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ExpenseClaimLineInput {
    pub description: String,
    pub category: Option<String>,
    pub amount: Decimal,
    #[serde(default)]
    pub tax_amount: Decimal,
    pub expense_account_id: Uuid,
    pub tag_value_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateExpenseClaimRequest {
    pub employee_name: String,
    pub expense_date: NaiveDate,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    #[serde(default)]
    pub is_billable: bool,
    pub customer_id: Option<Uuid>,
    pub markup_percent: Option<Decimal>,
    pub paid_through_account_id: Option<Uuid>,
    pub notes: Option<String>,
    pub lines: Vec<ExpenseClaimLineInput>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ReimburseExpenseRequest {
    pub payment_date: NaiveDate,
    pub cash_account_id: Option<Uuid>,
}
