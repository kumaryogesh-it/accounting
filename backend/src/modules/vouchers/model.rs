use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct PaymentVoucher {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub payment_number: String,
    pub payment_type: String,
    pub invoice_id: Option<Uuid>,
    pub invoice_number: Option<String>,
    pub bill_id: Option<Uuid>,
    pub bill_number: Option<String>,
    pub customer_id: Option<Uuid>,
    pub customer_name: Option<String>,
    pub supplier_id: Option<Uuid>,
    pub supplier_name: Option<String>,
    pub payment_date: NaiveDate,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub amount: Decimal,
    pub functional_amount: Decimal,
    pub payment_method: String,
    pub reference: Option<String>,
    pub notes: String,
    pub cash_account_id: Uuid,
    pub cash_account_code: String,
    pub cash_account_name: String,
    pub offset_account_id: Option<Uuid>,
    pub offset_account_code: Option<String>,
    pub offset_account_name: Option<String>,
    pub journal_entry_id: Uuid,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct CreatePaymentVoucherRequest {
    pub payment_type: String,
    pub payment_date: NaiveDate,
    pub amount: Decimal,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub cash_account_id: Option<Uuid>,
    pub invoice_id: Option<Uuid>,
    pub bill_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
    pub offset_account_id: Option<Uuid>,
    pub payment_method: Option<String>,
    pub reference: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct PaymentVoucherFilter {
    pub payment_type: Option<String>,
    pub customer_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
}
