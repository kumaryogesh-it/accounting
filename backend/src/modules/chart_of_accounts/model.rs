use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct Account {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub normal_balance: String,
    pub currency_code: Option<String>,
    pub tax_classification: Option<String>,
    pub reporting_classification: Option<String>,
    pub description: String,
    #[schema(value_type = String)]
    pub opening_balance: Decimal,
    pub is_active: bool,
    pub is_system: bool,
    pub archived_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AccountBalance {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub normal_balance: String,
    #[schema(value_type = String)]
    pub opening_balance: Decimal,
    #[schema(value_type = String)]
    pub debit_total: Decimal,
    #[schema(value_type = String)]
    pub credit_total: Decimal,
    #[schema(value_type = String)]
    pub net_balance: Decimal,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AccountHierarchyNode {
    #[serde(flatten)]
    pub account: Account,
    #[schema(no_recursion)]
    pub children: Vec<AccountHierarchyNode>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct AccountFilter {
    pub account_type: Option<String>,
    pub is_active: Option<bool>,
    pub search: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct CreateAccountRequest {
    pub parent_id: Option<Uuid>,
    #[validate(length(min = 1, max = 64))]
    pub code: String,
    #[validate(length(min = 2, max = 255))]
    pub name: String,
    pub account_type: String,
    #[validate(length(equal = 3))]
    pub currency_code: Option<String>,
    pub tax_classification: Option<String>,
    pub reporting_classification: Option<String>,
    pub description: Option<String>,
    #[schema(value_type = Option<String>)]
    pub opening_balance: Option<Decimal>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct UpdateAccountRequest {
    pub parent_id: Option<Uuid>,
    #[validate(length(min = 2, max = 255))]
    pub name: Option<String>,
    pub tax_classification: Option<String>,
    pub reporting_classification: Option<String>,
    pub description: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ApplyTemplateRequest {
    pub template: String,
}
