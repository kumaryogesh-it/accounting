use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct Customer {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub code: String,
    pub name: String,
    pub legal_name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub tax_id: Option<String>,
    pub billing_address: String,
    pub currency_code: Option<String>,
    pub payment_terms_days: i32,
    pub receivable_account_id: Option<Uuid>,
    pub notes: String,
    pub is_active: bool,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct CreateCustomerRequest {
    #[validate(length(min = 1, max = 64))]
    pub code: String,
    #[validate(length(min = 1, max = 255))]
    pub name: String,
    pub legal_name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub tax_id: Option<String>,
    pub billing_address: Option<String>,
    pub currency_code: Option<String>,
    #[validate(range(min = 0, max = 365))]
    pub payment_terms_days: Option<i32>,
    pub receivable_account_id: Option<Uuid>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct UpdateCustomerRequest {
    #[validate(length(min = 1, max = 255))]
    pub name: Option<String>,
    pub legal_name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub tax_id: Option<String>,
    pub billing_address: Option<String>,
    pub currency_code: Option<String>,
    #[validate(range(min = 0, max = 365))]
    pub payment_terms_days: Option<i32>,
    pub receivable_account_id: Option<Uuid>,
    pub notes: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct PartyFilter {
    pub search: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct Invoice {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub invoice_number: String,
    pub reference_number: Option<String>,
    pub issue_date: NaiveDate,
    pub due_date: NaiveDate,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub subtotal: Decimal,
    pub tax_total: Decimal,
    pub total_amount: Decimal,
    pub amount_paid: Decimal,
    pub functional_total: Decimal,
    pub status: String,
    pub notes: String,
    pub receivable_account_id: Option<Uuid>,
    pub journal_entry_id: Option<Uuid>,
    pub created_by: Option<Uuid>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub sent_at: Option<DateTime<Utc>>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct InvoiceLine {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub invoice_id: Uuid,
    pub line_number: i32,
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub tax_rate: Decimal,
    pub tax_amount: Decimal,
    pub line_subtotal: Decimal,
    pub line_total: Decimal,
    pub revenue_account_id: Uuid,
    pub tax_code_id: Option<Uuid>,
    pub inventory_item_id: Option<Uuid>,
    pub revenue_account_code: String,
    pub revenue_account_name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct PaymentRecord {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub payment_number: String,
    pub payment_type: String,
    pub invoice_id: Option<Uuid>,
    pub bill_id: Option<Uuid>,
    pub payment_date: NaiveDate,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub amount: Decimal,
    pub functional_amount: Decimal,
    pub payment_method: String,
    pub reference: Option<String>,
    pub notes: String,
    pub cash_account_id: Uuid,
    pub journal_entry_id: Uuid,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct InvoiceDetail {
    #[serde(flatten)]
    pub invoice: Invoice,
    pub lines: Vec<InvoiceLine>,
    pub payments: Vec<PaymentRecord>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct InvoiceLineInput {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    #[serde(default)]
    pub tax_rate: Decimal,
    #[serde(default)]
    pub tax_code_id: Option<Uuid>,
    #[serde(default)]
    pub inventory_item_id: Option<Uuid>,
    pub revenue_account_id: Uuid,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct CreateInvoiceRequest {
    pub customer_id: Uuid,
    pub issue_date: NaiveDate,
    pub due_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub reference_number: Option<String>,
    pub notes: Option<String>,
    pub receivable_account_id: Option<Uuid>,
    pub lines: Vec<InvoiceLineInput>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct UpdateInvoiceRequest {
    pub customer_id: Option<Uuid>,
    pub issue_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub reference_number: Option<String>,
    pub notes: Option<String>,
    pub receivable_account_id: Option<Uuid>,
    pub lines: Option<Vec<InvoiceLineInput>>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct RecordInvoicePaymentRequest {
    pub payment_date: NaiveDate,
    pub amount: Decimal,
    pub cash_account_id: Option<Uuid>,
    pub exchange_rate: Option<Decimal>,
    pub payment_method: Option<String>,
    pub reference: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct InvoiceFilter {
    pub status: Option<String>,
    pub customer_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, Default, ToSchema)]
pub struct CancelDocumentRequest {
    pub reason: Option<String>,
}
