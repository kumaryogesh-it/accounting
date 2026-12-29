use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TaxComponentSpec {
    pub code: String,
    pub name: String,
    #[schema(value_type = String)]
    pub rate: Decimal,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CountryTaxRegimeInfo {
    pub country_code: String,
    pub country_name: String,
    pub regime: String,
    pub tax_authority: String,
    pub statutory_id_label: String,
    pub return_form_name: String,
    pub compliance_disclaimer: String,
    pub default_codes: Vec<CountryDefaultTaxSpec>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CountryDefaultTaxSpec {
    pub code: String,
    pub name: String,
    pub tax_type: String,
    pub applies_to: String,
    pub is_reverse_charge: bool,
    #[schema(value_type = String)]
    pub rate: Decimal,
    pub hsn_sac_category: String,
    pub description: String,
    pub components: Vec<TaxComponentSpec>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OrganizationTaxProfile {
    pub organization_id: Uuid,
    pub organization_name: String,
    pub country_code: String,
    pub tax_id: Option<String>,
    pub currency_code: String,
    pub regime_info: CountryTaxRegimeInfo,
    pub active_tax_codes: usize,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct TaxCode {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub code: String,
    pub name: String,
    pub tax_type: String,
    pub country_code: String,
    pub applies_to: String,
    pub is_reverse_charge: bool,
    pub is_compound: bool,
    pub hsn_sac_category: String,
    pub description: String,
    pub output_account_id: Option<Uuid>,
    pub input_account_id: Option<Uuid>,
    pub is_active: bool,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct TaxRateVersion {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub tax_id: Uuid,
    #[schema(value_type = String)]
    pub rate: Decimal,
    pub components: Value,
    pub effective_from: NaiveDate,
    pub effective_to: Option<NaiveDate>,
    pub notes: String,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TaxCodeWithRate {
    #[serde(flatten)]
    pub tax: TaxCode,
    #[schema(value_type = Option<String>)]
    pub current_rate: Option<Decimal>,
    pub current_components: Option<Value>,
    pub current_effective_from: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TaxCodeDetail {
    #[serde(flatten)]
    pub tax: TaxCode,
    pub rates: Vec<TaxRateVersion>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateTaxCodeRequest {
    pub code: String,
    pub name: String,
    pub tax_type: String, // gst | vat | sales_tax | withholding | zero_rated | exempt
    pub country_code: Option<String>,
    pub applies_to: Option<String>, // sales | purchases | both
    pub is_reverse_charge: Option<bool>,
    pub is_compound: Option<bool>,
    pub hsn_sac_category: Option<String>,
    pub description: Option<String>,
    pub output_account_id: Option<Uuid>,
    pub input_account_id: Option<Uuid>,
    #[schema(value_type = String)]
    pub rate: Decimal,
    pub effective_from: Option<NaiveDate>,
    pub components: Option<Vec<TaxComponentSpec>>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct AddTaxRateVersionRequest {
    #[schema(value_type = String)]
    pub rate: Decimal,
    pub effective_from: NaiveDate,
    pub components: Option<Vec<TaxComponentSpec>>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct BootstrapCountryTaxesRequest {
    pub country_code: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CalculateTaxRequest {
    pub tax_code_id: Option<Uuid>,
    pub tax_code: Option<String>,
    #[schema(value_type = String)]
    pub amount: Decimal,
    pub transaction_date: Option<NaiveDate>,
    pub is_tax_inclusive: Option<bool>,
    /// For GST jurisdictions (e.g., IN): "intra_state" splits into CGST+SGST, "inter_state" uses IGST.
    pub supply_scope: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CalculatedTaxComponent {
    pub code: String,
    pub name: String,
    #[schema(value_type = String)]
    pub rate: Decimal,
    #[schema(value_type = String)]
    pub amount: Decimal,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CalculateTaxResponse {
    pub tax_id: Uuid,
    pub tax_code: String,
    pub tax_name: String,
    pub country_code: String,
    pub effective_from: NaiveDate,
    #[schema(value_type = String)]
    pub rate: Decimal,
    #[schema(value_type = String)]
    pub net_amount: Decimal,
    #[schema(value_type = String)]
    pub tax_amount: Decimal,
    #[schema(value_type = String)]
    pub gross_amount: Decimal,
    pub is_reverse_charge: bool,
    pub components: Vec<CalculatedTaxComponent>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TaxReturnBox {
    pub box_code: String,
    pub label: String,
    #[schema(value_type = String)]
    pub amount: Decimal,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct TaxReturn {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub return_number: String,
    pub country_code: String,
    pub regime: String,
    pub form_name: String,
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    pub currency_code: String,
    pub status: String,
    #[schema(value_type = String)]
    pub taxable_sales_total: Decimal,
    #[schema(value_type = String)]
    pub output_tax_total: Decimal,
    #[schema(value_type = String)]
    pub taxable_purchases_total: Decimal,
    #[schema(value_type = String)]
    pub input_tax_total: Decimal,
    #[schema(value_type = String)]
    pub reverse_charge_tax_total: Decimal,
    #[schema(value_type = String)]
    pub net_tax_payable: Decimal,
    pub return_boxes: Value,
    pub tax_account_id: Option<Uuid>,
    pub cash_account_id: Option<Uuid>,
    pub settlement_journal_entry_id: Option<Uuid>,
    pub notes: String,
    pub created_by: Option<Uuid>,
    pub filed_by: Option<Uuid>,
    pub filed_at: Option<DateTime<Utc>>,
    pub paid_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct GenerateTaxReturnRequest {
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct SettleTaxReturnRequest {
    pub settlement_date: Option<NaiveDate>,
    pub tax_account_id: Option<Uuid>,
    pub cash_account_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TaxSummary {
    #[schema(value_type = String)]
    pub output_tax_total: Decimal,
    #[schema(value_type = String)]
    pub input_tax_total: Decimal,
    #[schema(value_type = String)]
    pub net_tax_payable: Decimal,
    pub active_codes_count: i64,
    pub filed_returns_count: i64,
}
