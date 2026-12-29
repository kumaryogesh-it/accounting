use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::common::error::AppError;

/// Canonical supported third-party accounting & ERP platforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationProvider {
    QuickbooksOnline,
    Xero,
    Datev,
    ZohoBooks,
    Sage,
    ExactOnline,
    Freshbooks,
    Wave,
    Dynamics365,
    Odoo,
    SapBusinessOne,
    SapS4Hana,
    Afas,
    Netsuite,
    Myob,
    Freeagent,
    TallyPrime,
}

impl IntegrationProvider {
    /// Parses canonical provider keys and common spellings across 17 global accounting & ERP platforms.
    pub fn parse(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "quickbooks_online" | "quickbooks" | "qbo" | "intuit" => {
                Ok(IntegrationProvider::QuickbooksOnline)
            }
            "xero" => Ok(IntegrationProvider::Xero),
            "datev" | "datav" => Ok(IntegrationProvider::Datev),
            "zoho_books" | "zoho" => Ok(IntegrationProvider::ZohoBooks),
            "sage" | "sage_business_cloud" | "sage_accounting" => Ok(IntegrationProvider::Sage),
            "exact_online" | "exact" => Ok(IntegrationProvider::ExactOnline),
            "freshbooks" | "fresh_books" | "fb" => Ok(IntegrationProvider::Freshbooks),
            "wave" | "waveapps" | "wave_apps" => Ok(IntegrationProvider::Wave),
            "dynamics_365"
            | "dynamics365"
            | "business_central"
            | "d365"
            | "bc"
            | "microsoft_dynamics" => Ok(IntegrationProvider::Dynamics365),
            "odoo" | "odoo_erp" | "odoo_accounting" => Ok(IntegrationProvider::Odoo),
            "sap_business_one" | "sap_b1" | "sap" => Ok(IntegrationProvider::SapBusinessOne),
            "sap_s4hana" | "sap_s4" | "s4hana" | "sap_cloud" => Ok(IntegrationProvider::SapS4Hana),
            "afas" | "afas_profit" | "profit" => Ok(IntegrationProvider::Afas),
            "netsuite" | "oracle_netsuite" | "netsuite_erp" => Ok(IntegrationProvider::Netsuite),
            "myob" | "myob_business" | "myob_accountright" => Ok(IntegrationProvider::Myob),
            "freeagent" | "free_agent" => Ok(IntegrationProvider::Freeagent),
            "tally_prime" | "tally" | "tally_erp" | "tallyprime" => {
                Ok(IntegrationProvider::TallyPrime)
            }
            _ => Err(AppError::Validation(format!(
                "Unsupported accounting integration provider '{}'. Supported: quickbooks_online, xero, datev, zoho_books, sage, exact_online, freshbooks, wave, dynamics_365, odoo, sap_business_one, sap_s4hana, afas, netsuite, myob, freeagent, tally_prime",
                raw
            ))),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            IntegrationProvider::QuickbooksOnline => "quickbooks_online",
            IntegrationProvider::Xero => "xero",
            IntegrationProvider::Datev => "datev",
            IntegrationProvider::ZohoBooks => "zoho_books",
            IntegrationProvider::Sage => "sage",
            IntegrationProvider::ExactOnline => "exact_online",
            IntegrationProvider::Freshbooks => "freshbooks",
            IntegrationProvider::Wave => "wave",
            IntegrationProvider::Dynamics365 => "dynamics_365",
            IntegrationProvider::Odoo => "odoo",
            IntegrationProvider::SapBusinessOne => "sap_business_one",
            IntegrationProvider::SapS4Hana => "sap_s4hana",
            IntegrationProvider::Afas => "afas",
            IntegrationProvider::Netsuite => "netsuite",
            IntegrationProvider::Myob => "myob",
            IntegrationProvider::Freeagent => "freeagent",
            IntegrationProvider::TallyPrime => "tally_prime",
        }
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ProviderCatalogEntry {
    pub provider: String,
    pub aliases: Vec<String>,
    pub display_name: String,
    pub auth_type: String,
    pub authorize_url: String,
    pub token_url: String,
    pub default_api_base: String,
    pub sandbox_api_base: Option<String>,
    pub default_scopes: Vec<String>,
    pub required_headers: Vec<String>,
    pub supported_entities: Vec<String>,
    pub supports_read: bool,
    pub supports_write: bool,
    pub documentation_notes: String,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct IntegrationRecord {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub provider: String,
    pub display_name: String,
    pub environment: String,
    pub api_base_url: Option<String>,
    pub external_realm_id: Option<String>,
    pub status: String,
    pub ai_read_enabled: bool,
    pub ai_write_enabled: bool,
    pub config: Value,
    pub last_sync_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct IntegrationCredentialSummary {
    pub client_id: Option<String>,
    pub has_client_secret: bool,
    pub has_access_token: bool,
    pub has_refresh_token: bool,
    pub token_type: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub scopes: Value,
    pub extra_headers: Value,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct IntegrationMapping {
    pub id: Uuid,
    pub integration_id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub entity_type: String,
    pub local_entity_id: Uuid,
    pub external_entity_id: String,
    pub external_code: Option<String>,
    pub external_name: Option<String>,
    pub sync_hash: Option<String>,
    pub metadata: Value,
    pub last_synced_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct IntegrationSyncJob {
    pub id: Uuid,
    pub integration_id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub direction: String,
    pub entity_types: Value,
    pub status: String,
    pub records_processed: i32,
    pub records_created: i32,
    pub records_updated: i32,
    pub records_failed: i32,
    pub triggered_by: Option<Uuid>,
    pub source_interface: String,
    pub summary: Value,
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct IntegrationSyncLog {
    pub id: Uuid,
    pub sync_job_id: Option<Uuid>,
    pub integration_id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub level: String,
    pub entity_type: Option<String>,
    pub external_entity_id: Option<String>,
    pub local_entity_id: Option<Uuid>,
    pub message: String,
    pub details: Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct IntegrationDetail {
    pub integration: IntegrationRecord,
    pub credentials: Option<IntegrationCredentialSummary>,
    pub recent_jobs: Vec<IntegrationSyncJob>,
    pub recent_logs: Vec<IntegrationSyncLog>,
    pub mappings_count: i64,
}

// =============================================================================
// Normalized External Accounting Models
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExternalAccount {
    pub external_id: String,
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub currency_code: Option<String>,
    pub active: bool,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExternalParty {
    pub external_id: String,
    pub party_type: String, // "customer" or "supplier"
    pub name: String,
    pub email: Option<String>,
    pub tax_id: Option<String>,
    pub currency_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExternalDocumentLine {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub amount: Decimal,
    pub account_code: Option<String>,
    pub item_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExternalInvoice {
    pub external_id: String,
    pub invoice_number: String,
    pub customer_external_id: String,
    pub customer_name: Option<String>,
    pub issue_date: NaiveDate,
    pub due_date: Option<NaiveDate>,
    pub currency_code: String,
    pub status: String,
    pub total_amount: Decimal,
    pub balance_due: Decimal,
    pub lines: Vec<ExternalDocumentLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExternalBill {
    pub external_id: String,
    pub bill_number: String,
    pub supplier_external_id: String,
    pub supplier_name: Option<String>,
    pub issue_date: NaiveDate,
    pub due_date: Option<NaiveDate>,
    pub currency_code: String,
    pub status: String,
    pub total_amount: Decimal,
    pub balance_due: Decimal,
    pub lines: Vec<ExternalDocumentLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExternalJournalLine {
    pub account_code_or_id: String,
    pub description: String,
    pub debit_amount: Decimal,
    pub credit_amount: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExternalJournal {
    pub external_id: String,
    pub entry_date: NaiveDate,
    pub reference: Option<String>,
    pub narration: String,
    pub currency_code: String,
    pub lines: Vec<ExternalJournalLine>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ConnectionHealth {
    pub provider: String,
    pub connected: bool,
    pub reachable: bool,
    pub status_code: u16,
    pub external_realm_id: Option<String>,
    pub sample_account_count: usize,
    pub message: String,
}

// =============================================================================
// Requests & Responses
// =============================================================================

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ConnectIntegrationRequest {
    pub provider: String,
    pub display_name: Option<String>,
    pub environment: Option<String>, // production | sandbox | custom
    pub api_base_url: Option<String>,
    pub external_realm_id: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub expires_in_seconds: Option<i64>,
    pub scopes: Option<Vec<String>>,
    pub extra_headers: Option<Value>,
    pub config: Option<Value>,
    #[serde(default)]
    pub ai_read_enabled: bool,
    #[serde(default)]
    pub ai_write_enabled: bool,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct AuthorizeUrlRequest {
    pub redirect_uri: String,
    pub scopes: Option<Vec<String>>,
    #[serde(default = "default_pkce")]
    pub use_pkce: bool,
}

fn default_pkce() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AuthorizeUrlResponse {
    pub integration_id: Uuid,
    pub provider: String,
    pub authorize_url: String,
    pub state: String,
    pub pkce_enabled: bool,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct OAuthCallbackRequest {
    pub code: String,
    pub state: Option<String>,
    pub redirect_uri: String,
    pub external_realm_id: Option<String>,
    pub token_url_override: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct UpdateAiPermissionsRequest {
    pub ai_read_enabled: bool,
    pub ai_write_enabled: bool,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct RemoteReadRequest {
    pub entity_type: String, // accounts | customers | suppliers | invoices | bills | journals
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RemoteReadResponse {
    pub integration_id: Uuid,
    pub provider: String,
    pub entity_type: String,
    pub count: usize,
    pub records: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct WriteAccountPayload {
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct WriteInvoicePayload {
    pub customer_external_id: String,
    pub customer_name: Option<String>,
    pub invoice_number: Option<String>,
    pub issue_date: NaiveDate,
    pub due_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub status: Option<String>,
    pub lines: Vec<WriteLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct WriteBillPayload {
    pub supplier_external_id: String,
    pub supplier_name: Option<String>,
    pub bill_number: Option<String>,
    pub issue_date: NaiveDate,
    pub due_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub status: Option<String>,
    pub lines: Vec<WriteLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct WriteLineInput {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub account_code_or_id: Option<String>,
    pub item_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct WriteJournalPayload {
    pub entry_date: NaiveDate,
    pub reference: Option<String>,
    pub narration: String,
    pub currency_code: Option<String>,
    pub lines: Vec<ExternalJournalLine>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct RemoteWriteRequest {
    pub entity_type: String, // account | invoice | bill | journal
    pub local_entity_id: Option<Uuid>,
    pub account: Option<WriteAccountPayload>,
    pub invoice: Option<WriteInvoicePayload>,
    pub bill: Option<WriteBillPayload>,
    pub journal: Option<WriteJournalPayload>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RemoteWriteResponse {
    pub integration_id: Uuid,
    pub provider: String,
    pub entity_type: String,
    pub external_entity_id: String,
    pub local_entity_id: Option<Uuid>,
    pub status: String,
    pub raw_response: Value,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct RunSyncRequest {
    pub direction: String, // import | export | bidirectional
    pub entity_types: Option<Vec<String>>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct UpsertMappingRequest {
    pub entity_type: String,
    pub local_entity_id: Uuid,
    pub external_entity_id: String,
    pub external_code: Option<String>,
    pub external_name: Option<String>,
}
