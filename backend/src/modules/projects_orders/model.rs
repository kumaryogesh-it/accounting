use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

// =============================================================================
// Projects & Time Tracking
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Project {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub code: String,
    pub name: String,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub billing_method: String,
    pub hourly_rate: Decimal,
    pub budget_hours: Decimal,
    pub budget_amount: Decimal,
    pub currency_code: String,
    pub tag_value_id: Option<Uuid>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct TimeEntry {
    pub id: Uuid,
    pub project_id: Uuid,
    pub task_name: String,
    pub staff_name: String,
    pub work_date: NaiveDate,
    pub hours: Decimal,
    pub hourly_rate: Decimal,
    pub billable: bool,
    pub billing_status: String,
    pub billed_invoice_id: Option<Uuid>,
    pub notes: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ProjectProfitabilitySummary {
    pub project: Project,
    pub total_hours_logged: Decimal,
    pub unbilled_hours: Decimal,
    pub billed_hours: Decimal,
    pub unbilled_amount: Decimal,
    pub billed_amount: Decimal,
    pub budget_hours_remaining: Decimal,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateProjectRequest {
    pub code: String,
    pub name: String,
    pub customer_id: Uuid,
    pub billing_method: Option<String>,
    pub hourly_rate: Option<Decimal>,
    pub budget_hours: Option<Decimal>,
    pub budget_amount: Option<Decimal>,
    pub currency_code: Option<String>,
    pub tag_value_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct LogTimeEntryRequest {
    pub task_name: String,
    pub staff_name: String,
    pub work_date: NaiveDate,
    pub hours: Decimal,
    pub hourly_rate: Option<Decimal>,
    pub billable: Option<bool>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default, ToSchema)]
pub struct BillTimeEntriesRequest {
    pub issue_date: Option<NaiveDate>,
    pub revenue_account_id: Option<Uuid>,
}

// =============================================================================
// Sales Orders
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct SalesOrder {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub so_number: String,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub quote_id: Option<Uuid>,
    pub reference_number: Option<String>,
    pub order_date: NaiveDate,
    pub expected_shipment_date: Option<NaiveDate>,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub subtotal: Decimal,
    pub tax_total: Decimal,
    pub total_amount: Decimal,
    pub status: String,
    pub converted_invoice_id: Option<Uuid>,
    pub notes: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct SalesOrderLine {
    pub id: Uuid,
    pub sales_order_id: Uuid,
    pub line_number: i32,
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub tax_rate: Decimal,
    pub line_subtotal: Decimal,
    pub tax_amount: Decimal,
    pub line_total: Decimal,
    pub revenue_account_id: Uuid,
    pub inventory_item_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SalesOrderDetail {
    pub sales_order: SalesOrder,
    pub lines: Vec<SalesOrderLine>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct SalesOrderLineInput {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    #[serde(default)]
    pub tax_rate: Decimal,
    pub revenue_account_id: Uuid,
    pub inventory_item_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateSalesOrderRequest {
    pub customer_id: Uuid,
    pub quote_id: Option<Uuid>,
    pub reference_number: Option<String>,
    pub order_date: NaiveDate,
    pub expected_shipment_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub notes: Option<String>,
    pub lines: Vec<SalesOrderLineInput>,
}

// =============================================================================
// Delivery Challans
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct DeliveryChallan {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub challan_number: String,
    pub challan_type: String,
    pub customer_id: Option<Uuid>,
    pub customer_name: Option<String>,
    pub sales_order_id: Option<Uuid>,
    pub challan_date: NaiveDate,
    pub transporter_name: String,
    pub vehicle_number: String,
    pub eway_bill_number: Option<String>,
    pub status: String,
    pub converted_invoice_id: Option<Uuid>,
    pub notes: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct DeliveryChallanLine {
    pub id: Uuid,
    pub challan_id: Uuid,
    pub line_number: i32,
    pub description: String,
    pub quantity: Decimal,
    pub unit_rate: Decimal,
    pub inventory_item_id: Option<Uuid>,
    pub revenue_account_id: Uuid,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DeliveryChallanDetail {
    pub challan: DeliveryChallan,
    pub lines: Vec<DeliveryChallanLine>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct DeliveryChallanLineInput {
    pub description: String,
    pub quantity: Decimal,
    pub unit_rate: Decimal,
    pub inventory_item_id: Option<Uuid>,
    pub revenue_account_id: Uuid,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateDeliveryChallanRequest {
    pub challan_type: Option<String>,
    pub customer_id: Option<Uuid>,
    pub sales_order_id: Option<Uuid>,
    pub challan_date: NaiveDate,
    pub transporter_name: Option<String>,
    pub vehicle_number: Option<String>,
    pub eway_bill_number: Option<String>,
    pub notes: Option<String>,
    pub lines: Vec<DeliveryChallanLineInput>,
}

// =============================================================================
// Retainer Invoices (Customer Advances / Deposits)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct RetainerInvoice {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub retainer_number: String,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub project_id: Option<Uuid>,
    pub issue_date: NaiveDate,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub amount: Decimal,
    pub amount_collected: Decimal,
    pub amount_applied: Decimal,
    pub status: String,
    pub deposit_account_id: Option<Uuid>,
    pub collection_journal_id: Option<Uuid>,
    pub notes: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateRetainerRequest {
    pub customer_id: Uuid,
    pub project_id: Option<Uuid>,
    pub issue_date: NaiveDate,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub amount: Decimal,
    pub deposit_account_id: Option<Uuid>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CollectRetainerRequest {
    pub payment_date: NaiveDate,
    pub amount: Decimal,
    pub cash_account_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ApplyRetainerRequest {
    pub invoice_id: Uuid,
    pub amount: Decimal,
    pub applied_date: Option<NaiveDate>,
}
