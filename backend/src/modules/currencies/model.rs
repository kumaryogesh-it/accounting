use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct ExchangeRate {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Option<Uuid>,
    pub from_currency: String,
    pub to_currency: String,
    #[schema(value_type = String)]
    pub rate: Decimal,
    pub effective_date: NaiveDate,
    pub rate_type: String,
    pub source: String,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct ExchangeRateFilter {
    pub from_currency: Option<String>,
    pub to_currency: Option<String>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct RateLookupQuery {
    pub from_currency: String,
    pub to_currency: String,
    pub as_of_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ResolvedExchangeRate {
    pub from_currency: String,
    pub to_currency: String,
    #[schema(value_type = String)]
    pub rate: Decimal,
    pub effective_date: NaiveDate,
    pub source: String,
    pub is_inverse: bool,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct SetExchangeRateRequest {
    #[validate(length(equal = 3))]
    pub from_currency: String,
    #[validate(length(equal = 3))]
    pub to_currency: String,
    #[schema(value_type = String)]
    pub rate: Decimal,
    pub effective_date: NaiveDate,
    pub rate_type: Option<String>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct ConvertCurrencyRequest {
    #[schema(value_type = String)]
    pub amount: Decimal,
    #[validate(length(equal = 3))]
    pub from_currency: String,
    #[validate(length(equal = 3))]
    pub to_currency: String,
    pub as_of_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ConvertCurrencyResponse {
    #[schema(value_type = String)]
    pub original_amount: Decimal,
    pub from_currency: String,
    #[schema(value_type = String)]
    pub converted_amount: Decimal,
    pub to_currency: String,
    #[schema(value_type = String)]
    pub rate_used: Decimal,
    pub effective_date: NaiveDate,
    pub source: String,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct RevalueCurrencyRequest {
    #[validate(length(equal = 3))]
    pub foreign_currency: String,
    pub revaluation_date: NaiveDate,
    #[schema(value_type = Option<String>)]
    pub closing_rate: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct CurrencyRevaluation {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub revaluation_date: NaiveDate,
    pub foreign_currency: String,
    pub functional_currency: String,
    #[schema(value_type = String)]
    pub closing_rate: Decimal,
    #[schema(value_type = String)]
    pub unrealized_gain_loss: Decimal,
    pub journal_entry_id: Option<Uuid>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}
