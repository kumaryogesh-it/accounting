use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

use crate::common::error::AppError;
use crate::modules::integrations::model::{
    ConnectionHealth, ExternalAccount, ExternalBill, ExternalInvoice, ExternalJournal,
    ExternalParty, IntegrationProvider, ProviderCatalogEntry, WriteAccountPayload,
    WriteBillPayload, WriteInvoicePayload, WriteJournalPayload,
};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone)]
pub struct ResolvedCredentials {
    pub provider: IntegrationProvider,
    pub environment: String,
    pub api_base_url: Option<String>,
    pub external_realm_id: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub extra_headers: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct OAuthTokenExchangeResult {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: Option<i64>,
    pub token_type: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ExternalWriteResult {
    pub external_id: String,
    pub status: String,
    pub raw: Value,
}

/// Unified async trait implemented by every third-party accounting platform connector.
pub trait AccountingConnector: Send + Sync {
    fn metadata(&self) -> ProviderCatalogEntry;

    fn resolved_api_base(&self, creds: &ResolvedCredentials) -> Result<String, AppError> {
        if let Some(custom) = creds
            .api_base_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Ok(custom.trim_end_matches('/').to_string());
        }
        let meta = self.metadata();
        if creds.environment == "sandbox" {
            if let Some(sb) = meta.sandbox_api_base {
                return Ok(sb.trim_end_matches('/').to_string());
            }
        }
        Ok(meta.default_api_base.trim_end_matches('/').to_string())
    }

    fn test_connection<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
    ) -> BoxFuture<'a, Result<ConnectionHealth, AppError>>;

    fn list_accounts<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalAccount>, AppError>>;

    fn list_customers<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalParty>, AppError>>;

    fn list_suppliers<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalParty>, AppError>>;

    fn list_invoices<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalInvoice>, AppError>>;

    fn list_bills<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalBill>, AppError>>;

    fn list_journals<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalJournal>, AppError>>;

    fn create_account<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteAccountPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>>;

    fn create_invoice<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteInvoicePayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>>;

    fn create_bill<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteBillPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>>;

    fn create_journal<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteJournalPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>>;
}

pub fn url_encode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            other => {
                out.push('%');
                out.push_str(&format!("{:02X}", other));
            }
        }
    }
    out
}
