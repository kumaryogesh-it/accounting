use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

use crate::modules::accounts_receivable::model::PaymentRecord;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct Supplier {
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
    pub payable_account_id: Option<Uuid>,
    pub default_expense_account_id: Option<Uuid>,
    pub notes: String,
    pub is_active: bool,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct CreateSupplierRequest {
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
    pub payable_account_id: Option<Uuid>,
    pub default_expense_account_id: Option<Uuid>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct UpdateSupplierRequest {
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
    pub payable_account_id: Option<Uuid>,
    pub default_expense_account_id: Option<Uuid>,
    pub notes: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct Bill {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub supplier_id: Uuid,
    pub supplier_name: String,
    pub bill_number: String,
    pub supplier_invoice_number: Option<String>,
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
    pub payable_account_id: Option<Uuid>,
    pub journal_entry_id: Option<Uuid>,
    pub created_by: Option<Uuid>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct BillLine {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub bill_id: Uuid,
    pub line_number: i32,
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub tax_rate: Decimal,
    pub tax_amount: Decimal,
    pub line_subtotal: Decimal,
    pub line_total: Decimal,
    pub expense_account_id: Uuid,
    pub tax_code_id: Option<Uuid>,
    pub inventory_item_id: Option<Uuid>,
    pub expense_account_code: String,
    pub expense_account_name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BillDetail {
    #[serde(flatten)]
    pub bill: Bill,
    pub lines: Vec<BillLine>,
    pub payments: Vec<PaymentRecord>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct BillLineInput {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    #[serde(default)]
    pub tax_rate: Decimal,
    #[serde(default)]
    pub tax_code_id: Option<Uuid>,
    #[serde(default)]
    pub inventory_item_id: Option<Uuid>,
    pub expense_account_id: Uuid,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct CreateBillRequest {
    pub supplier_id: Uuid,
    pub supplier_invoice_number: Option<String>,
    pub issue_date: NaiveDate,
    pub due_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub notes: Option<String>,
    pub payable_account_id: Option<Uuid>,
    pub lines: Vec<BillLineInput>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct UpdateBillRequest {
    pub supplier_id: Option<Uuid>,
    pub supplier_invoice_number: Option<String>,
    pub issue_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub notes: Option<String>,
    pub payable_account_id: Option<Uuid>,
    pub lines: Option<Vec<BillLineInput>>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct PayBillRequest {
    pub payment_date: NaiveDate,
    pub amount: Decimal,
    pub cash_account_id: Option<Uuid>,
    pub exchange_rate: Option<Decimal>,
    pub payment_method: Option<String>,
    pub reference: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct BillFilter {
    pub status: Option<String>,
    pub supplier_id: Option<Uuid>,
}
