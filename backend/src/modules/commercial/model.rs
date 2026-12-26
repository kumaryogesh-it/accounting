use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

// =============================================================================
// Sales Quotes / Estimates
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Quote {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub quote_number: String,
    pub reference_number: Option<String>,
    pub issue_date: NaiveDate,
    pub expiry_date: NaiveDate,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub subtotal: Decimal,
    pub tax_total: Decimal,
    pub total_amount: Decimal,
    pub functional_total: Decimal,
    pub status: String,
    pub notes: String,
    pub converted_invoice_id: Option<Uuid>,
    pub created_by: Uuid,
    pub sent_at: Option<DateTime<Utc>>,
    pub accepted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct QuoteLine {
    pub id: Uuid,
    pub quote_id: Uuid,
    pub line_number: i32,
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub tax_rate: Decimal,
    pub tax_code_id: Option<Uuid>,
    pub line_subtotal: Decimal,
    pub tax_amount: Decimal,
    pub line_total: Decimal,
    pub revenue_account_id: Uuid,
    pub inventory_item_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct QuoteDetail {
    pub quote: Quote,
    pub lines: Vec<QuoteLine>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct QuoteLineInput {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    #[serde(default)]
    pub tax_rate: Decimal,
    pub tax_code_id: Option<Uuid>,
    pub revenue_account_id: Uuid,
    pub inventory_item_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateQuoteRequest {
    pub customer_id: Uuid,
    pub reference_number: Option<String>,
    pub issue_date: NaiveDate,
    pub expiry_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub notes: Option<String>,
    pub lines: Vec<QuoteLineInput>,
}

#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct QuoteFilter {
    pub status: Option<String>,
    pub customer_id: Option<Uuid>,
}

// =============================================================================
// Purchase Orders
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct PurchaseOrder {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub po_number: String,
    pub reference_number: Option<String>,
    pub issue_date: NaiveDate,
    pub expected_date: NaiveDate,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub subtotal: Decimal,
    pub tax_total: Decimal,
    pub total_amount: Decimal,
    pub functional_total: Decimal,
    pub status: String,
    pub notes: String,
    pub converted_bill_id: Option<Uuid>,
    pub created_by: Uuid,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct PurchaseOrderLine {
    pub id: Uuid,
    pub purchase_order_id: Uuid,
    pub line_number: i32,
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub tax_rate: Decimal,
    pub tax_code_id: Option<Uuid>,
    pub line_subtotal: Decimal,
    pub tax_amount: Decimal,
    pub line_total: Decimal,
    pub expense_account_id: Uuid,
    pub inventory_item_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PurchaseOrderDetail {
    pub purchase_order: PurchaseOrder,
    pub lines: Vec<PurchaseOrderLine>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PurchaseOrderLineInput {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    #[serde(default)]
    pub tax_rate: Decimal,
    pub tax_code_id: Option<Uuid>,
    pub expense_account_id: Uuid,
    pub inventory_item_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreatePurchaseOrderRequest {
    pub supplier_id: Uuid,
    pub reference_number: Option<String>,
    pub issue_date: NaiveDate,
    pub expected_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub notes: Option<String>,
    pub lines: Vec<PurchaseOrderLineInput>,
}

#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct PurchaseOrderFilter {
    pub status: Option<String>,
    pub supplier_id: Option<Uuid>,
}

// =============================================================================
// Credit Notes (Sales Credit Notes & Vendor Credits)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct CreditNote {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub credit_type: String,
    pub credit_note_number: String,
    pub customer_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
    pub party_name: String,
    pub invoice_id: Option<Uuid>,
    pub bill_id: Option<Uuid>,
    pub reference_number: Option<String>,
    pub issue_date: NaiveDate,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub subtotal: Decimal,
    pub tax_total: Decimal,
    pub total_amount: Decimal,
    pub amount_applied: Decimal,
    pub functional_total: Decimal,
    pub status: String,
    pub reason: String,
    pub control_account_id: Option<Uuid>,
    pub journal_entry_id: Option<Uuid>,
    pub created_by: Uuid,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct CreditNoteLine {
    pub id: Uuid,
    pub credit_note_id: Uuid,
    pub line_number: i32,
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub tax_rate: Decimal,
    pub tax_code_id: Option<Uuid>,
    pub line_subtotal: Decimal,
    pub tax_amount: Decimal,
    pub line_total: Decimal,
    pub account_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct CreditNoteApplication {
    pub id: Uuid,
    pub credit_note_id: Uuid,
    pub target_type: String,
    pub target_id: Uuid,
    pub applied_amount: Decimal,
    pub applied_date: NaiveDate,
    pub applied_by: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CreditNoteDetail {
    pub credit_note: CreditNote,
    pub lines: Vec<CreditNoteLine>,
    pub applications: Vec<CreditNoteApplication>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreditNoteLineInput {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    #[serde(default)]
    pub tax_rate: Decimal,
    pub tax_code_id: Option<Uuid>,
    pub account_id: Uuid,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateCreditNoteRequest {
    pub credit_type: String,
    pub customer_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
    pub invoice_id: Option<Uuid>,
    pub bill_id: Option<Uuid>,
    pub reference_number: Option<String>,
    pub issue_date: NaiveDate,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub reason: Option<String>,
    pub control_account_id: Option<Uuid>,
    pub lines: Vec<CreditNoteLineInput>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ApplyCreditNoteRequest {
    pub target_id: Uuid,
    pub amount: Decimal,
    pub applied_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct CreditNoteFilter {
    pub credit_type: Option<String>,
    pub status: Option<String>,
    pub customer_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
}

// =============================================================================
// Debit Notes (Vendor/Purchase Debit Notes & Sales Debit Notes)
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct DebitNote {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub debit_type: String,
    pub debit_note_number: String,
    pub customer_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
    pub party_name: String,
    pub invoice_id: Option<Uuid>,
    pub bill_id: Option<Uuid>,
    pub reference_number: Option<String>,
    pub issue_date: NaiveDate,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub subtotal: Decimal,
    pub tax_total: Decimal,
    pub total_amount: Decimal,
    pub amount_applied: Decimal,
    pub functional_total: Decimal,
    pub status: String,
    pub reason: String,
    pub control_account_id: Option<Uuid>,
    pub journal_entry_id: Option<Uuid>,
    pub created_by: Uuid,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct DebitNoteLine {
    pub id: Uuid,
    pub debit_note_id: Uuid,
    pub line_number: i32,
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub tax_rate: Decimal,
    pub tax_code_id: Option<Uuid>,
    pub line_subtotal: Decimal,
    pub tax_amount: Decimal,
    pub line_total: Decimal,
    pub account_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct DebitNoteApplication {
    pub id: Uuid,
    pub debit_note_id: Uuid,
    pub target_type: String,
    pub target_id: Uuid,
    pub applied_amount: Decimal,
    pub applied_date: NaiveDate,
    pub applied_by: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DebitNoteDetail {
    pub debit_note: DebitNote,
    pub lines: Vec<DebitNoteLine>,
    pub applications: Vec<DebitNoteApplication>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct DebitNoteLineInput {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    #[serde(default)]
    pub tax_rate: Decimal,
    pub tax_code_id: Option<Uuid>,
    pub account_id: Uuid,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateDebitNoteRequest {
    pub debit_type: String,
    pub customer_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
    pub invoice_id: Option<Uuid>,
    pub bill_id: Option<Uuid>,
    pub reference_number: Option<String>,
    pub issue_date: NaiveDate,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub reason: Option<String>,
    pub control_account_id: Option<Uuid>,
    pub lines: Vec<DebitNoteLineInput>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ApplyDebitNoteRequest {
    pub target_id: Uuid,
    pub amount: Decimal,
    pub applied_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct DebitNoteFilter {
    pub debit_type: Option<String>,
    pub status: Option<String>,
    pub customer_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
}
