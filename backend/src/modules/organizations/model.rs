use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct Currency {
    pub code: String,
    pub name: String,
    pub symbol: String,
    pub decimal_places: i16,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct Organization {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub name: String,
    pub code: String,
    pub legal_name: String,
    pub tax_id: Option<String>,
    pub country_code: String,
    pub functional_currency: String,
    pub status: String,
    pub archived_at: Option<DateTime<Utc>>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct OrganizationSettings {
    pub organization_id: Uuid,
    pub tenant_id: Uuid,
    pub default_language: String,
    pub timezone: String,
    pub date_format: String,
    pub number_format: String,
    pub reporting_currency: Option<String>,
    pub decimal_separator: String,
    pub thousands_separator: String,
    pub currency_symbol_position: String,
    pub first_day_of_week: i16,
    pub fiscal_year_start_month: i16,
    pub accounting_basis: String,
    pub accounting_framework: String,
    pub require_journal_approval: bool,
    pub extra_settings: Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OrganizationDetail {
    #[serde(flatten)]
    pub organization: Organization,
    pub settings: OrganizationSettings,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct OrganizationFilter {
    pub status: Option<String>,
    pub search: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Validate, ToSchema)]
pub struct CreateOrganizationRequest {
    #[validate(length(min = 2, max = 255))]
    pub name: String,
    #[validate(length(min = 2, max = 64))]
    pub code: String,
    #[validate(length(min = 2, max = 255))]
    pub legal_name: String,
    pub tax_id: Option<String>,
    #[validate(length(equal = 2))]
    pub country_code: String,
    #[validate(length(equal = 3))]
    pub functional_currency: String,
    pub default_language: Option<String>,
    pub timezone: Option<String>,
    #[validate(range(min = 1, max = 12))]
    pub fiscal_year_start_month: Option<i16>,
    pub accounting_basis: Option<String>,
    pub accounting_framework: Option<String>,
    pub coa_template: Option<String>,
    #[validate(range(min = 2000, max = 2100))]
    pub generate_fiscal_year: Option<i32>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct UpdateOrganizationRequest {
    #[validate(length(min = 2, max = 255))]
    pub name: Option<String>,
    #[validate(length(min = 2, max = 255))]
    pub legal_name: Option<String>,
    pub tax_id: Option<String>,
    #[validate(length(equal = 2))]
    pub country_code: Option<String>,
    #[validate(length(equal = 3))]
    pub functional_currency: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Validate, ToSchema)]
pub struct UpdateOrganizationSettingsRequest {
    #[validate(length(min = 2, max = 16))]
    pub default_language: Option<String>,
    #[validate(length(min = 2, max = 64))]
    pub timezone: Option<String>,
    #[validate(length(min = 2, max = 32))]
    pub date_format: Option<String>,
    #[validate(length(min = 2, max = 32))]
    pub number_format: Option<String>,
    #[validate(length(equal = 3))]
    pub reporting_currency: Option<String>,
    #[validate(length(min = 1, max = 4))]
    pub decimal_separator: Option<String>,
    #[validate(length(min = 0, max = 4))]
    pub thousands_separator: Option<String>,
    pub currency_symbol_position: Option<String>,
    #[validate(range(min = 0, max = 6))]
    pub first_day_of_week: Option<i16>,
    #[validate(range(min = 1, max = 12))]
    pub fiscal_year_start_month: Option<i16>,
    pub accounting_basis: Option<String>,
    pub accounting_framework: Option<String>,
    pub require_journal_approval: Option<bool>,
    pub extra_settings: Option<Value>,
}
