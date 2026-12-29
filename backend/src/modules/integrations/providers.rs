use axum::http::{header, Method};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::str::FromStr;
use std::time::Duration;

use crate::common::{error::AppError, http_client::send_request};
use crate::modules::integrations::{
    connector::{
        url_encode, AccountingConnector, BoxFuture, ExternalWriteResult, OAuthTokenExchangeResult,
        ResolvedCredentials,
    },
    extended_connectors::{
        AfasConnector, Dynamics365Connector, FreeAgentConnector, FreshBooksConnector,
        MyobConnector, NetSuiteConnector, OdooConnector, SapBusinessOneConnector,
        SapS4HanaConnector, TallyPrimeConnector, WaveConnector,
    },
    model::{
        ConnectionHealth, ExternalAccount, ExternalBill, ExternalDocumentLine, ExternalInvoice,
        ExternalJournal, ExternalJournalLine, ExternalParty, IntegrationProvider,
        ProviderCatalogEntry, WriteAccountPayload, WriteBillPayload, WriteInvoicePayload,
        WriteJournalPayload,
    },
};

pub(crate) struct Client;

pub(crate) fn build_http_client() -> Result<Client, AppError> {
    Ok(Client)
}

pub(crate) fn require_bearer(creds: &ResolvedCredentials) -> Result<&str, AppError> {
    creds
        .access_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::Validation(
                "Integration has no active OAuth access token. Connect or authorize first."
                    .to_string(),
            )
        })
}

pub(crate) fn dec_from_val(v: Option<&Value>) -> Decimal {
    match v {
        Some(Value::String(s)) => Decimal::from_str(s.trim()).unwrap_or(Decimal::ZERO),
        Some(Value::Number(n)) => Decimal::from_str(&n.to_string()).unwrap_or(Decimal::ZERO),
        _ => Decimal::ZERO,
    }
}

pub(crate) fn date_from_val(v: Option<&Value>) -> NaiveDate {
    if let Some(s) = v.and_then(|x| x.as_str()) {
        let prefix = s.get(..10).unwrap_or(s);
        if let Ok(d) = NaiveDate::parse_from_str(prefix, "%Y-%m-%d") {
            return d;
        }
    }
    Utc::now().date_naive()
}

pub(crate) fn str_field(obj: &Value, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(val) = obj.get(*k) {
            if let Some(s) = val.as_str() {
                if !s.trim().is_empty() {
                    return Some(s.trim().to_string());
                }
            } else if let Some(n) = val.as_i64() {
                return Some(n.to_string());
            }
        }
    }
    None
}

pub(crate) async fn send_json_with_retry(
    _client: &Client,
    method: Method,
    url: &str,
    auth_header: &str,
    extra_headers: &[(String, String)],
    body: Option<&Value>,
) -> Result<(u16, Value), AppError> {
    let mut attempt = 0u8;
    loop {
        let mut hdrs = vec![
            ("Authorization".to_string(), auth_header.to_string()),
            ("Accept".to_string(), "application/json".to_string()),
        ];
        for (k, v) in extra_headers {
            if !k.trim().is_empty() && !v.trim().is_empty() {
                hdrs.push((k.clone(), v.clone()));
            }
        }
        let raw_body = if let Some(b) = body {
            hdrs.push(("Content-Type".to_string(), "application/json".to_string()));
            Some(
                serde_json::to_vec(b)
                    .map_err(|e| AppError::Internal(format!("Serialize JSON failed: {}", e)))?,
            )
        } else {
            None
        };

        let resp =
            send_request(method.clone(), url, hdrs, raw_body, Duration::from_secs(30)).await?;

        if (resp.status == 429 || resp.status >= 500) && attempt < 2 {
            attempt += 1;
            let retry_secs = resp
                .headers
                .get(header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(1)
                .min(3);
            tokio::time::sleep(Duration::from_secs(retry_secs)).await;
            continue;
        }

        let text = String::from_utf8_lossy(&resp.body);
        let parsed: Value = serde_json::from_str(&text)
            .unwrap_or_else(|_| json!({ "raw_body": text.chars().take(500).collect::<String>() }));

        if resp.status >= 400 {
            return Err(AppError::Validation(format!(
                "External accounting API returned HTTP {}: {}",
                resp.status, parsed
            )));
        }

        return Ok((resp.status, parsed));
    }
}

fn encode_form(params: &[(&str, String)]) -> Vec<u8> {
    params
        .iter()
        .map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
        .into_bytes()
}

/// Exchanges an OAuth2 authorization code for access/refresh tokens at the provider's token URL.
pub async fn exchange_oauth_code(
    token_url: &str,
    client_id: &str,
    client_secret: Option<&str>,
    code: &str,
    redirect_uri: &str,
    code_verifier: Option<&str>,
) -> Result<OAuthTokenExchangeResult, AppError> {
    let mut params = vec![
        ("grant_type", "authorization_code".to_string()),
        ("code", code.to_string()),
        ("redirect_uri", redirect_uri.to_string()),
        ("client_id", client_id.to_string()),
    ];
    if let Some(secret) = client_secret.filter(|s| !s.trim().is_empty()) {
        params.push(("client_secret", secret.to_string()));
    }
    if let Some(verifier) = code_verifier.filter(|s| !s.trim().is_empty()) {
        params.push(("code_verifier", verifier.to_string()));
    }

    let resp = send_request(
        Method::POST,
        token_url,
        vec![
            ("Accept".into(), "application/json".into()),
            (
                "Content-Type".into(),
                "application/x-www-form-urlencoded".into(),
            ),
        ],
        Some(encode_form(&params)),
        Duration::from_secs(30),
    )
    .await?;

    let payload: Value = serde_json::from_slice(&resp.body)
        .map_err(|e| AppError::Validation(format!("Invalid OAuth token JSON: {}", e)))?;

    if resp.status >= 400 {
        return Err(AppError::Validation(format!(
            "OAuth token exchange rejected (HTTP {}): {}",
            resp.status, payload
        )));
    }

    let access_token = str_field(&payload, &["access_token"])
        .ok_or_else(|| AppError::Validation("OAuth response missing access_token".into()))?;

    Ok(OAuthTokenExchangeResult {
        access_token,
        refresh_token: str_field(&payload, &["refresh_token"]),
        expires_in: payload.get("expires_in").and_then(|v| v.as_i64()),
        token_type: str_field(&payload, &["token_type"]),
    })
}

/// Refreshes an expired OAuth2 access token using a stored refresh token.
pub async fn refresh_oauth_token(
    token_url: &str,
    client_id: &str,
    client_secret: Option<&str>,
    refresh_token: &str,
) -> Result<OAuthTokenExchangeResult, AppError> {
    let mut params = vec![
        ("grant_type", "refresh_token".to_string()),
        ("refresh_token", refresh_token.to_string()),
        ("client_id", client_id.to_string()),
    ];
    if let Some(secret) = client_secret.filter(|s| !s.trim().is_empty()) {
        params.push(("client_secret", secret.to_string()));
    }

    let resp = send_request(
        Method::POST,
        token_url,
        vec![
            ("Accept".into(), "application/json".into()),
            (
                "Content-Type".into(),
                "application/x-www-form-urlencoded".into(),
            ),
        ],
        Some(encode_form(&params)),
        Duration::from_secs(30),
    )
    .await?;

    let payload: Value = serde_json::from_slice(&resp.body)
        .map_err(|e| AppError::Validation(format!("Invalid OAuth refresh JSON: {}", e)))?;

    if resp.status >= 400 {
        return Err(AppError::Validation(format!(
            "OAuth token refresh rejected (HTTP {}): {}",
            resp.status, payload
        )));
    }

    let access_token = str_field(&payload, &["access_token"])
        .ok_or_else(|| AppError::Validation("OAuth refresh missing access_token".into()))?;

    Ok(OAuthTokenExchangeResult {
        access_token,
        refresh_token: str_field(&payload, &["refresh_token"]),
        expires_in: payload.get("expires_in").and_then(|v| v.as_i64()),
        token_type: str_field(&payload, &["token_type"]),
    })
}

pub fn provider_catalog() -> Vec<ProviderCatalogEntry> {
    vec![
        QuickBooksOnlineConnector.metadata(),
        XeroConnector.metadata(),
        DatevConnector.metadata(),
        ZohoBooksConnector.metadata(),
        SageConnector.metadata(),
        ExactOnlineConnector.metadata(),
        FreshBooksConnector.metadata(),
        WaveConnector.metadata(),
        Dynamics365Connector.metadata(),
        OdooConnector.metadata(),
        SapBusinessOneConnector.metadata(),
        SapS4HanaConnector.metadata(),
        AfasConnector.metadata(),
        NetSuiteConnector.metadata(),
        MyobConnector.metadata(),
        FreeAgentConnector.metadata(),
        TallyPrimeConnector.metadata(),
    ]
}

pub fn connector_for(provider: IntegrationProvider) -> Box<dyn AccountingConnector> {
    match provider {
        IntegrationProvider::QuickbooksOnline => Box::new(QuickBooksOnlineConnector),
        IntegrationProvider::Xero => Box::new(XeroConnector),
        IntegrationProvider::Datev => Box::new(DatevConnector),
        IntegrationProvider::ZohoBooks => Box::new(ZohoBooksConnector),
        IntegrationProvider::Sage => Box::new(SageConnector),
        IntegrationProvider::ExactOnline => Box::new(ExactOnlineConnector),
        IntegrationProvider::Freshbooks => Box::new(FreshBooksConnector),
        IntegrationProvider::Wave => Box::new(WaveConnector),
        IntegrationProvider::Dynamics365 => Box::new(Dynamics365Connector),
        IntegrationProvider::Odoo => Box::new(OdooConnector),
        IntegrationProvider::SapBusinessOne => Box::new(SapBusinessOneConnector),
        IntegrationProvider::SapS4Hana => Box::new(SapS4HanaConnector),
        IntegrationProvider::Afas => Box::new(AfasConnector),
        IntegrationProvider::Netsuite => Box::new(NetSuiteConnector),
        IntegrationProvider::Myob => Box::new(MyobConnector),
        IntegrationProvider::Freeagent => Box::new(FreeAgentConnector),
        IntegrationProvider::TallyPrime => Box::new(TallyPrimeConnector),
    }
}

pub(crate) fn validate_write_journal(payload: &WriteJournalPayload) -> Result<(), AppError> {
    if payload.lines.len() < 2 {
        return Err(AppError::Validation(
            "External journal entry requires at least two lines".into(),
        ));
    }
    let total_debit: Decimal = payload.lines.iter().map(|l| l.debit_amount).sum();
    let total_credit: Decimal = payload.lines.iter().map(|l| l.credit_amount).sum();
    if total_debit <= Decimal::ZERO || total_debit != total_credit {
        return Err(AppError::Validation(format!(
            "External journal entry does not balance: debits {} != credits {}",
            total_debit, total_credit
        )));
    }
    Ok(())
}

// =============================================================================
// 1. QuickBooks Online (Intuit API v3)
// =============================================================================

pub struct QuickBooksOnlineConnector;

impl QuickBooksOnlineConnector {
    fn company_base(&self, creds: &ResolvedCredentials) -> Result<String, AppError> {
        let base = self.resolved_api_base(creds)?;
        let realm = creds
            .external_realm_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AppError::Validation(
                    "QuickBooks Online requires external_realm_id (realmId)".into(),
                )
            })?;
        Ok(format!("{}/v3/company/{}", base, realm))
    }

    async fn qbo_query(
        &self,
        creds: &ResolvedCredentials,
        entity: &str,
        limit: usize,
    ) -> Result<Vec<Value>, AppError> {
        let client = build_http_client()?;
        let token = require_bearer(creds)?;
        let base = self.company_base(creds)?;
        let sql = format!(
            "SELECT * FROM {} STARTPOSITION 1 MAXRESULTS {}",
            entity, limit
        );
        let url = format!("{}/query?query={}&minorversion=73", base, url_encode(&sql));
        let (_, json_val) = send_json_with_retry(
            &client,
            Method::GET,
            &url,
            &format!("Bearer {}", token),
            &[],
            None,
        )
        .await?;

        Ok(json_val
            .get("QueryResponse")
            .and_then(|qr| qr.get(entity))
            .and_then(|arr| arr.as_array())
            .cloned()
            .unwrap_or_default())
    }
}

impl AccountingConnector for QuickBooksOnlineConnector {
    fn metadata(&self) -> ProviderCatalogEntry {
        ProviderCatalogEntry {
            provider: "quickbooks_online".into(),
            aliases: vec!["quickbooks".into(), "qbo".into(), "intuit".into()],
            display_name: "QuickBooks Online".into(),
            auth_type: "oauth2".into(),
            authorize_url: "https://appcenter.intuit.com/connect/oauth2".into(),
            token_url: "https://oauth.platform.intuit.com/oauth2/v1/tokens/bearer".into(),
            default_api_base: "https://quickbooks.api.intuit.com".into(),
            sandbox_api_base: Some("https://sandbox-quickbooks.api.intuit.com".into()),
            default_scopes: vec!["com.intuit.quickbooks.accounting".into()],
            required_headers: vec![],
            supported_entities: vec![
                "accounts".into(),
                "customers".into(),
                "suppliers".into(),
                "invoices".into(),
                "bills".into(),
                "journals".into(),
            ],
            supports_read: true,
            supports_write: true,
            documentation_notes:
                "Intuit QBO REST API v3 (`/v3/company/{realmId}/...`). Requires `external_realm_id` (Intuit Company/Realm ID)."
                    .into(),
        }
    }

    fn test_connection<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
    ) -> BoxFuture<'a, Result<ConnectionHealth, AppError>> {
        Box::pin(async move {
            let accounts = self.list_accounts(creds, 5).await?;
            Ok(ConnectionHealth {
                provider: "quickbooks_online".into(),
                connected: true,
                reachable: true,
                status_code: 200,
                external_realm_id: creds.external_realm_id.clone(),
                sample_account_count: accounts.len(),
                message: format!(
                    "Connected to QuickBooks Online realm {:?}; {} sample accounts accessible.",
                    creds.external_realm_id,
                    accounts.len()
                ),
            })
        })
    }

    fn list_accounts<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalAccount>, AppError>> {
        Box::pin(async move {
            let items = self.qbo_query(creds, "Account", limit).await?;
            Ok(items
                .into_iter()
                .map(|v| ExternalAccount {
                    external_id: str_field(&v, &["Id"]).unwrap_or_default(),
                    code: str_field(&v, &["AcctNum", "Id"]).unwrap_or_default(),
                    name: str_field(&v, &["Name", "FullyQualifiedName"])
                        .unwrap_or_else(|| "Account".into()),
                    account_type: str_field(&v, &["AccountType"])
                        .unwrap_or_else(|| "asset".into())
                        .to_ascii_lowercase(),
                    currency_code: v.get("CurrencyRef").and_then(|c| str_field(c, &["value"])),
                    active: v.get("Active").and_then(|b| b.as_bool()).unwrap_or(true),
                    description: str_field(&v, &["Description"]),
                })
                .collect())
        })
    }

    fn list_customers<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalParty>, AppError>> {
        Box::pin(async move {
            let items = self.qbo_query(creds, "Customer", limit).await?;
            Ok(items
                .into_iter()
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["Id"]).unwrap_or_default(),
                    party_type: "customer".into(),
                    name: str_field(&v, &["DisplayName", "CompanyName", "Name"])
                        .unwrap_or_else(|| "Customer".into()),
                    email: v
                        .get("PrimaryEmailAddr")
                        .and_then(|e| str_field(e, &["Address"])),
                    tax_id: str_field(&v, &["ResaleNum"]),
                    currency_code: v.get("CurrencyRef").and_then(|c| str_field(c, &["value"])),
                })
                .collect())
        })
    }

    fn list_suppliers<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalParty>, AppError>> {
        Box::pin(async move {
            let items = self.qbo_query(creds, "Vendor", limit).await?;
            Ok(items
                .into_iter()
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["Id"]).unwrap_or_default(),
                    party_type: "supplier".into(),
                    name: str_field(&v, &["DisplayName", "CompanyName", "Name"])
                        .unwrap_or_else(|| "Vendor".into()),
                    email: v
                        .get("PrimaryEmailAddr")
                        .and_then(|e| str_field(e, &["Address"])),
                    tax_id: str_field(&v, &["TaxIdentifier"]),
                    currency_code: v.get("CurrencyRef").and_then(|c| str_field(c, &["value"])),
                })
                .collect())
        })
    }

    fn list_invoices<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalInvoice>, AppError>> {
        Box::pin(async move {
            let items = self.qbo_query(creds, "Invoice", limit).await?;
            Ok(items
                .into_iter()
                .map(|v| {
                    let lines = v
                        .get("Line")
                        .and_then(|l| l.as_array())
                        .into_iter()
                        .flatten()
                        .filter_map(|line| {
                            let detail = line.get("SalesItemLineDetail")?;
                            let amt = dec_from_val(line.get("Amount"));
                            let qty = dec_from_val(detail.get("Qty")).max(Decimal::ONE);
                            let unit = dec_from_val(detail.get("UnitPrice"));
                            Some(ExternalDocumentLine {
                                description: str_field(line, &["Description"])
                                    .unwrap_or_else(|| "Line item".into()),
                                quantity: qty,
                                unit_price: if unit > Decimal::ZERO { unit } else { amt },
                                amount: amt,
                                account_code: None,
                                item_id: detail
                                    .get("ItemRef")
                                    .and_then(|r| str_field(r, &["value"])),
                            })
                        })
                        .collect();
                    ExternalInvoice {
                        external_id: str_field(&v, &["Id"]).unwrap_or_default(),
                        invoice_number: str_field(&v, &["DocNumber", "Id"]).unwrap_or_default(),
                        customer_external_id: v
                            .get("CustomerRef")
                            .and_then(|c| str_field(c, &["value"]))
                            .unwrap_or_default(),
                        customer_name: v.get("CustomerRef").and_then(|c| str_field(c, &["name"])),
                        issue_date: date_from_val(v.get("TxnDate")),
                        due_date: v.get("DueDate").map(|d| date_from_val(Some(d))),
                        currency_code: v
                            .get("CurrencyRef")
                            .and_then(|c| str_field(c, &["value"]))
                            .unwrap_or_else(|| "USD".into()),
                        status: if dec_from_val(v.get("Balance")) == Decimal::ZERO {
                            "paid".into()
                        } else {
                            "open".into()
                        },
                        total_amount: dec_from_val(v.get("TotalAmt")),
                        balance_due: dec_from_val(v.get("Balance")),
                        lines,
                    }
                })
                .collect())
        })
    }

    fn list_bills<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalBill>, AppError>> {
        Box::pin(async move {
            let items = self.qbo_query(creds, "Bill", limit).await?;
            Ok(items
                .into_iter()
                .map(|v| {
                    let lines = v
                        .get("Line")
                        .and_then(|l| l.as_array())
                        .into_iter()
                        .flatten()
                        .filter_map(|line| {
                            let detail = line.get("AccountBasedExpenseLineDetail")?;
                            let amt = dec_from_val(line.get("Amount"));
                            Some(ExternalDocumentLine {
                                description: str_field(line, &["Description"])
                                    .unwrap_or_else(|| "Expense".into()),
                                quantity: Decimal::ONE,
                                unit_price: amt,
                                amount: amt,
                                account_code: detail
                                    .get("AccountRef")
                                    .and_then(|r| str_field(r, &["value"])),
                                item_id: None,
                            })
                        })
                        .collect();
                    ExternalBill {
                        external_id: str_field(&v, &["Id"]).unwrap_or_default(),
                        bill_number: str_field(&v, &["DocNumber", "Id"]).unwrap_or_default(),
                        supplier_external_id: v
                            .get("VendorRef")
                            .and_then(|c| str_field(c, &["value"]))
                            .unwrap_or_default(),
                        supplier_name: v.get("VendorRef").and_then(|c| str_field(c, &["name"])),
                        issue_date: date_from_val(v.get("TxnDate")),
                        due_date: v.get("DueDate").map(|d| date_from_val(Some(d))),
                        currency_code: v
                            .get("CurrencyRef")
                            .and_then(|c| str_field(c, &["value"]))
                            .unwrap_or_else(|| "USD".into()),
                        status: if dec_from_val(v.get("Balance")) == Decimal::ZERO {
                            "paid".into()
                        } else {
                            "open".into()
                        },
                        total_amount: dec_from_val(v.get("TotalAmt")),
                        balance_due: dec_from_val(v.get("Balance")),
                        lines,
                    }
                })
                .collect())
        })
    }

    fn list_journals<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalJournal>, AppError>> {
        Box::pin(async move {
            let items = self.qbo_query(creds, "JournalEntry", limit).await?;
            Ok(items
                .into_iter()
                .map(|v| {
                    let lines = v
                        .get("Line")
                        .and_then(|l| l.as_array())
                        .into_iter()
                        .flatten()
                        .filter_map(|line| {
                            let detail = line.get("JournalEntryLineDetail")?;
                            let posting = str_field(detail, &["PostingType"])
                                .unwrap_or_else(|| "Debit".into());
                            let amt = dec_from_val(line.get("Amount"));
                            let is_credit = posting.eq_ignore_ascii_case("credit");
                            Some(ExternalJournalLine {
                                account_code_or_id: detail
                                    .get("AccountRef")
                                    .and_then(|a| str_field(a, &["value"]))
                                    .unwrap_or_default(),
                                description: str_field(line, &["Description"]).unwrap_or_default(),
                                debit_amount: if is_credit { Decimal::ZERO } else { amt },
                                credit_amount: if is_credit { amt } else { Decimal::ZERO },
                            })
                        })
                        .collect();
                    ExternalJournal {
                        external_id: str_field(&v, &["Id"]).unwrap_or_default(),
                        entry_date: date_from_val(v.get("TxnDate")),
                        reference: str_field(&v, &["DocNumber"]),
                        narration: str_field(&v, &["PrivateNote"])
                            .unwrap_or_else(|| "QBO Journal".into()),
                        currency_code: v
                            .get("CurrencyRef")
                            .and_then(|c| str_field(c, &["value"]))
                            .unwrap_or_else(|| "USD".into()),
                        lines,
                    }
                })
                .collect())
        })
    }

    fn create_account<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteAccountPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/account?minorversion=73", self.company_base(creds)?);
            let qbo_type = match payload.account_type.to_ascii_lowercase().as_str() {
                "asset" => "Other Current Asset",
                "liability" => "Other Current Liability",
                "equity" => "Equity",
                "revenue" | "other_income" => "Income",
                "cogs" => "Cost of Goods Sold",
                _ => "Expense",
            };
            let body = json!({
                "Name": payload.name,
                "AcctNum": payload.code,
                "AccountType": qbo_type,
                "Description": payload.description,
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &[],
                Some(&body),
            )
            .await?;
            let ext_id = resp
                .get("Account")
                .and_then(|a| str_field(a, &["Id"]))
                .or_else(|| str_field(&resp, &["Id"]))
                .unwrap_or_else(|| payload.code.clone());
            Ok(ExternalWriteResult {
                external_id: ext_id,
                status: "created".into(),
                raw: resp,
            })
        })
    }

    fn create_invoice<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteInvoicePayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/invoice?minorversion=73", self.company_base(creds)?);
            let qbo_lines: Vec<Value> = payload
                .lines
                .iter()
                .map(|l| {
                    let amt = l.quantity * l.unit_price;
                    json!({
                        "Amount": amt,
                        "Description": l.description,
                        "DetailType": "SalesItemLineDetail",
                        "SalesItemLineDetail": {
                            "Qty": l.quantity,
                            "UnitPrice": l.unit_price,
                            "ItemRef": { "value": l.item_id.clone().unwrap_or_else(|| "1".into()) }
                        }
                    })
                })
                .collect();
            let body = json!({
                "DocNumber": payload.invoice_number,
                "TxnDate": payload.issue_date.to_string(),
                "DueDate": payload.due_date.map(|d| d.to_string()),
                "CustomerRef": { "value": payload.customer_external_id },
                "CurrencyRef": payload.currency_code.as_ref().map(|c| json!({ "value": c })),
                "Line": qbo_lines
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &[],
                Some(&body),
            )
            .await?;
            let ext_id = resp
                .get("Invoice")
                .and_then(|i| str_field(i, &["Id"]))
                .or_else(|| str_field(&resp, &["Id"]))
                .unwrap_or_default();
            Ok(ExternalWriteResult {
                external_id: ext_id,
                status: "created".into(),
                raw: resp,
            })
        })
    }

    fn create_bill<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteBillPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/bill?minorversion=73", self.company_base(creds)?);
            let qbo_lines: Vec<Value> = payload
                .lines
                .iter()
                .map(|l| {
                    let amt = l.quantity * l.unit_price;
                    json!({
                        "Amount": amt,
                        "Description": l.description,
                        "DetailType": "AccountBasedExpenseLineDetail",
                        "AccountBasedExpenseLineDetail": {
                            "AccountRef": { "value": l.account_code_or_id.clone().unwrap_or_else(|| "1".into()) }
                        }
                    })
                })
                .collect();
            let body = json!({
                "DocNumber": payload.bill_number,
                "TxnDate": payload.issue_date.to_string(),
                "DueDate": payload.due_date.map(|d| d.to_string()),
                "VendorRef": { "value": payload.supplier_external_id },
                "CurrencyRef": payload.currency_code.as_ref().map(|c| json!({ "value": c })),
                "Line": qbo_lines
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &[],
                Some(&body),
            )
            .await?;
            let ext_id = resp
                .get("Bill")
                .and_then(|b| str_field(b, &["Id"]))
                .or_else(|| str_field(&resp, &["Id"]))
                .unwrap_or_default();
            Ok(ExternalWriteResult {
                external_id: ext_id,
                status: "created".into(),
                raw: resp,
            })
        })
    }

    fn create_journal<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteJournalPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            validate_write_journal(payload)?;
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/journalentry?minorversion=73", self.company_base(creds)?);
            let lines: Vec<Value> = payload
                .lines
                .iter()
                .map(|l| {
                    let (posting, amount) = if l.debit_amount > Decimal::ZERO {
                        ("Debit", l.debit_amount)
                    } else {
                        ("Credit", l.credit_amount)
                    };
                    json!({
                        "Amount": amount,
                        "Description": l.description,
                        "DetailType": "JournalEntryLineDetail",
                        "JournalEntryLineDetail": {
                            "PostingType": posting,
                            "AccountRef": { "value": l.account_code_or_id }
                        }
                    })
                })
                .collect();
            let body = json!({
                "TxnDate": payload.entry_date.to_string(),
                "DocNumber": payload.reference,
                "PrivateNote": payload.narration,
                "Line": lines
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &[],
                Some(&body),
            )
            .await?;
            let ext_id = resp
                .get("JournalEntry")
                .and_then(|j| str_field(j, &["Id"]))
                .or_else(|| str_field(&resp, &["Id"]))
                .unwrap_or_default();
            Ok(ExternalWriteResult {
                external_id: ext_id,
                status: "posted".into(),
                raw: resp,
            })
        })
    }
}

// =============================================================================
// 2. Xero Accounting API v2.0
// =============================================================================

pub struct XeroConnector;

impl XeroConnector {
    fn headers(&self, creds: &ResolvedCredentials) -> Result<Vec<(String, String)>, AppError> {
        let tenant = creds
            .external_realm_id
            .as_deref()
            .or_else(|| {
                creds
                    .extra_headers
                    .get("Xero-Tenant-Id")
                    .map(String::as_str)
            })
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AppError::Validation("Xero requires external_realm_id (Xero-Tenant-Id)".into())
            })?;
        Ok(vec![("Xero-Tenant-Id".into(), tenant.to_string())])
    }
}

impl AccountingConnector for XeroConnector {
    fn metadata(&self) -> ProviderCatalogEntry {
        ProviderCatalogEntry {
            provider: "xero".into(),
            aliases: vec!["xero".into()],
            display_name: "Xero Accounting".into(),
            auth_type: "oauth2".into(),
            authorize_url: "https://login.xero.com/identity/connect/authorize".into(),
            token_url: "https://identity.xero.com/connect/token".into(),
            default_api_base: "https://api.xero.com/api.xro/2.0".into(),
            sandbox_api_base: None,
            default_scopes: vec![
                "offline_access".into(),
                "accounting.settings".into(),
                "accounting.transactions".into(),
                "accounting.contacts".into(),
                "accounting.journals.read".into(),
            ],
            required_headers: vec!["Xero-Tenant-Id".into()],
            supported_entities: vec![
                "accounts".into(),
                "customers".into(),
                "suppliers".into(),
                "invoices".into(),
                "bills".into(),
                "journals".into(),
            ],
            supports_read: true,
            supports_write: true,
            documentation_notes:
                "Xero Accounting API v2.0 (`https://api.xero.com/api.xro/2.0/`). Sends required `Xero-Tenant-Id` header and supports `ACCREC` invoices, `ACCPAY` bills, and `ManualJournals`."
                    .into(),
        }
    }

    fn test_connection<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
    ) -> BoxFuture<'a, Result<ConnectionHealth, AppError>> {
        Box::pin(async move {
            let accounts = self.list_accounts(creds, 5).await?;
            Ok(ConnectionHealth {
                provider: "xero".into(),
                connected: true,
                reachable: true,
                status_code: 200,
                external_realm_id: creds.external_realm_id.clone(),
                sample_account_count: accounts.len(),
                message: format!(
                    "Connected to Xero tenant {:?}; {} sample accounts accessible.",
                    creds.external_realm_id,
                    accounts.len()
                ),
            })
        })
    }

    fn list_accounts<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalAccount>, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/Accounts", self.resolved_api_base(creds)?);
            let hdrs = self.headers(creds)?;
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                None,
            )
            .await?;

            let arr = resp
                .get("Accounts")
                .and_then(|a| a.as_array())
                .cloned()
                .unwrap_or_default();
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| ExternalAccount {
                    external_id: str_field(&v, &["AccountID"]).unwrap_or_default(),
                    code: str_field(&v, &["Code", "AccountID"]).unwrap_or_default(),
                    name: str_field(&v, &["Name"]).unwrap_or_else(|| "Xero Account".into()),
                    account_type: str_field(&v, &["Class", "Type"])
                        .unwrap_or_else(|| "asset".into())
                        .to_ascii_lowercase(),
                    currency_code: str_field(&v, &["CurrencyCode"]),
                    active: str_field(&v, &["Status"]).as_deref() != Some("ARCHIVED"),
                    description: str_field(&v, &["Description"]),
                })
                .collect())
        })
    }

    fn list_customers<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalParty>, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!(
                "{}/Contacts?where=IsCustomer==true",
                self.resolved_api_base(creds)?
            );
            let hdrs = self.headers(creds)?;
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                None,
            )
            .await?;
            let arr = resp
                .get("Contacts")
                .and_then(|a| a.as_array())
                .cloned()
                .unwrap_or_default();
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["ContactID"]).unwrap_or_default(),
                    party_type: "customer".into(),
                    name: str_field(&v, &["Name"]).unwrap_or_else(|| "Contact".into()),
                    email: str_field(&v, &["EmailAddress"]),
                    tax_id: str_field(&v, &["TaxNumber"]),
                    currency_code: str_field(&v, &["DefaultCurrency"]),
                })
                .collect())
        })
    }

    fn list_suppliers<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalParty>, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!(
                "{}/Contacts?where=IsSupplier==true",
                self.resolved_api_base(creds)?
            );
            let hdrs = self.headers(creds)?;
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                None,
            )
            .await?;
            let arr = resp
                .get("Contacts")
                .and_then(|a| a.as_array())
                .cloned()
                .unwrap_or_default();
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["ContactID"]).unwrap_or_default(),
                    party_type: "supplier".into(),
                    name: str_field(&v, &["Name"]).unwrap_or_else(|| "Supplier".into()),
                    email: str_field(&v, &["EmailAddress"]),
                    tax_id: str_field(&v, &["TaxNumber"]),
                    currency_code: str_field(&v, &["DefaultCurrency"]),
                })
                .collect())
        })
    }

    fn list_invoices<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalInvoice>, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!(
                "{}/Invoices?where=Type==%22ACCREC%22",
                self.resolved_api_base(creds)?
            );
            let hdrs = self.headers(creds)?;
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                None,
            )
            .await?;
            let arr = resp
                .get("Invoices")
                .and_then(|a| a.as_array())
                .cloned()
                .unwrap_or_default();
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| {
                    let lines = v
                        .get("LineItems")
                        .and_then(|l| l.as_array())
                        .into_iter()
                        .flatten()
                        .map(|l| {
                            let qty = dec_from_val(l.get("Quantity")).max(Decimal::ONE);
                            let unit = dec_from_val(l.get("UnitAmount"));
                            let amt = dec_from_val(l.get("LineAmount"));
                            ExternalDocumentLine {
                                description: str_field(l, &["Description"]).unwrap_or_default(),
                                quantity: qty,
                                unit_price: unit,
                                amount: if amt > Decimal::ZERO { amt } else { qty * unit },
                                account_code: str_field(l, &["AccountCode"]),
                                item_id: str_field(l, &["ItemCode"]),
                            }
                        })
                        .collect();
                    ExternalInvoice {
                        external_id: str_field(&v, &["InvoiceID"]).unwrap_or_default(),
                        invoice_number: str_field(&v, &["InvoiceNumber", "InvoiceID"])
                            .unwrap_or_default(),
                        customer_external_id: v
                            .get("Contact")
                            .and_then(|c| str_field(c, &["ContactID"]))
                            .unwrap_or_default(),
                        customer_name: v.get("Contact").and_then(|c| str_field(c, &["Name"])),
                        issue_date: date_from_val(v.get("DateString").or_else(|| v.get("Date"))),
                        due_date: v
                            .get("DueDateString")
                            .or_else(|| v.get("DueDate"))
                            .map(|d| date_from_val(Some(d))),
                        currency_code: str_field(&v, &["CurrencyCode"])
                            .unwrap_or_else(|| "USD".into()),
                        status: str_field(&v, &["Status"]).unwrap_or_else(|| "OPEN".into()),
                        total_amount: dec_from_val(v.get("Total")),
                        balance_due: dec_from_val(v.get("AmountDue")),
                        lines,
                    }
                })
                .collect())
        })
    }

    fn list_bills<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalBill>, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!(
                "{}/Invoices?where=Type==%22ACCPAY%22",
                self.resolved_api_base(creds)?
            );
            let hdrs = self.headers(creds)?;
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                None,
            )
            .await?;
            let arr = resp
                .get("Invoices")
                .and_then(|a| a.as_array())
                .cloned()
                .unwrap_or_default();
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| {
                    let lines = v
                        .get("LineItems")
                        .and_then(|l| l.as_array())
                        .into_iter()
                        .flatten()
                        .map(|l| {
                            let qty = dec_from_val(l.get("Quantity")).max(Decimal::ONE);
                            let unit = dec_from_val(l.get("UnitAmount"));
                            let amt = dec_from_val(l.get("LineAmount"));
                            ExternalDocumentLine {
                                description: str_field(l, &["Description"]).unwrap_or_default(),
                                quantity: qty,
                                unit_price: unit,
                                amount: if amt > Decimal::ZERO { amt } else { qty * unit },
                                account_code: str_field(l, &["AccountCode"]),
                                item_id: str_field(l, &["ItemCode"]),
                            }
                        })
                        .collect();
                    ExternalBill {
                        external_id: str_field(&v, &["InvoiceID"]).unwrap_or_default(),
                        bill_number: str_field(&v, &["InvoiceNumber", "InvoiceID"])
                            .unwrap_or_default(),
                        supplier_external_id: v
                            .get("Contact")
                            .and_then(|c| str_field(c, &["ContactID"]))
                            .unwrap_or_default(),
                        supplier_name: v.get("Contact").and_then(|c| str_field(c, &["Name"])),
                        issue_date: date_from_val(v.get("DateString").or_else(|| v.get("Date"))),
                        due_date: v
                            .get("DueDateString")
                            .or_else(|| v.get("DueDate"))
                            .map(|d| date_from_val(Some(d))),
                        currency_code: str_field(&v, &["CurrencyCode"])
                            .unwrap_or_else(|| "USD".into()),
                        status: str_field(&v, &["Status"]).unwrap_or_else(|| "OPEN".into()),
                        total_amount: dec_from_val(v.get("Total")),
                        balance_due: dec_from_val(v.get("AmountDue")),
                        lines,
                    }
                })
                .collect())
        })
    }

    fn list_journals<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalJournal>, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/ManualJournals", self.resolved_api_base(creds)?);
            let hdrs = self.headers(creds)?;
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                None,
            )
            .await?;
            let arr = resp
                .get("ManualJournals")
                .or_else(|| resp.get("Journals"))
                .and_then(|a| a.as_array())
                .cloned()
                .unwrap_or_default();
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| {
                    let lines = v
                        .get("JournalLines")
                        .and_then(|l| l.as_array())
                        .into_iter()
                        .flatten()
                        .map(|l| {
                            let line_amt = dec_from_val(l.get("LineAmount"));
                            ExternalJournalLine {
                                account_code_or_id: str_field(l, &["AccountCode", "AccountID"])
                                    .unwrap_or_default(),
                                description: str_field(l, &["Description"]).unwrap_or_default(),
                                debit_amount: if line_amt > Decimal::ZERO {
                                    line_amt
                                } else {
                                    Decimal::ZERO
                                },
                                credit_amount: if line_amt < Decimal::ZERO {
                                    -line_amt
                                } else {
                                    Decimal::ZERO
                                },
                            }
                        })
                        .collect();
                    ExternalJournal {
                        external_id: str_field(&v, &["ManualJournalID", "JournalID"])
                            .unwrap_or_default(),
                        entry_date: date_from_val(v.get("Date")),
                        reference: str_field(&v, &["JournalNumber"]),
                        narration: str_field(&v, &["Narration"])
                            .unwrap_or_else(|| "Xero Manual Journal".into()),
                        currency_code: str_field(&v, &["CurrencyCode"])
                            .unwrap_or_else(|| "USD".into()),
                        lines,
                    }
                })
                .collect())
        })
    }

    fn create_account<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteAccountPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/Accounts", self.resolved_api_base(creds)?);
            let hdrs = self.headers(creds)?;
            let xero_type = match payload.account_type.to_ascii_lowercase().as_str() {
                "asset" => "CURRENT",
                "liability" => "CURRLIAB",
                "equity" => "EQUITY",
                "revenue" | "other_income" => "REVENUE",
                "cogs" => "DIRECTCOSTS",
                _ => "EXPENSE",
            };
            let body = json!({
                "Code": payload.code,
                "Name": payload.name,
                "Type": xero_type,
                "Description": payload.description
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                Some(&body),
            )
            .await?;
            let ext_id = resp
                .get("Accounts")
                .and_then(|a| a.as_array())
                .and_then(|arr| arr.first())
                .and_then(|a| str_field(a, &["AccountID"]))
                .unwrap_or_else(|| payload.code.clone());
            Ok(ExternalWriteResult {
                external_id: ext_id,
                status: "created".into(),
                raw: resp,
            })
        })
    }

    fn create_invoice<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteInvoicePayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/Invoices", self.resolved_api_base(creds)?);
            let hdrs = self.headers(creds)?;
            let line_items: Vec<Value> = payload
                .lines
                .iter()
                .map(|l| {
                    json!({
                        "Description": l.description,
                        "Quantity": l.quantity,
                        "UnitAmount": l.unit_price,
                        "AccountCode": l.account_code_or_id.clone().unwrap_or_else(|| "200".into())
                    })
                })
                .collect();
            let body = json!({
                "Invoices": [{
                    "Type": "ACCREC",
                    "Contact": { "ContactID": payload.customer_external_id },
                    "InvoiceNumber": payload.invoice_number,
                    "Date": payload.issue_date.to_string(),
                    "DueDate": payload.due_date.map(|d| d.to_string()),
                    "CurrencyCode": payload.currency_code,
                    "Status": payload.status.clone().unwrap_or_else(|| "AUTHORISED".into()),
                    "LineItems": line_items
                }]
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                Some(&body),
            )
            .await?;
            let ext_id = resp
                .get("Invoices")
                .and_then(|a| a.as_array())
                .and_then(|arr| arr.first())
                .and_then(|i| str_field(i, &["InvoiceID"]))
                .unwrap_or_default();
            Ok(ExternalWriteResult {
                external_id: ext_id,
                status: "authorised".into(),
                raw: resp,
            })
        })
    }

    fn create_bill<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteBillPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/Invoices", self.resolved_api_base(creds)?);
            let hdrs = self.headers(creds)?;
            let line_items: Vec<Value> = payload
                .lines
                .iter()
                .map(|l| {
                    json!({
                        "Description": l.description,
                        "Quantity": l.quantity,
                        "UnitAmount": l.unit_price,
                        "AccountCode": l.account_code_or_id.clone().unwrap_or_else(|| "400".into())
                    })
                })
                .collect();
            let body = json!({
                "Invoices": [{
                    "Type": "ACCPAY",
                    "Contact": { "ContactID": payload.supplier_external_id },
                    "InvoiceNumber": payload.bill_number,
                    "Date": payload.issue_date.to_string(),
                    "DueDate": payload.due_date.map(|d| d.to_string()),
                    "CurrencyCode": payload.currency_code,
                    "Status": payload.status.clone().unwrap_or_else(|| "AUTHORISED".into()),
                    "LineItems": line_items
                }]
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                Some(&body),
            )
            .await?;
            let ext_id = resp
                .get("Invoices")
                .and_then(|a| a.as_array())
                .and_then(|arr| arr.first())
                .and_then(|i| str_field(i, &["InvoiceID"]))
                .unwrap_or_default();
            Ok(ExternalWriteResult {
                external_id: ext_id,
                status: "authorised".into(),
                raw: resp,
            })
        })
    }

    fn create_journal<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteJournalPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            validate_write_journal(payload)?;
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/ManualJournals", self.resolved_api_base(creds)?);
            let hdrs = self.headers(creds)?;
            let lines: Vec<Value> = payload
                .lines
                .iter()
                .map(|l| {
                    let net = l.debit_amount - l.credit_amount;
                    json!({
                        "LineAmount": net,
                        "AccountCode": l.account_code_or_id,
                        "Description": l.description,
                        "IsTaxed": false
                    })
                })
                .collect();
            let body = json!({
                "ManualJournals": [{
                    "Date": payload.entry_date.to_string(),
                    "Narration": payload.narration,
                    "Status": "POSTED",
                    "JournalLines": lines
                }]
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                Some(&body),
            )
            .await?;
            let ext_id = resp
                .get("ManualJournals")
                .and_then(|a| a.as_array())
                .and_then(|arr| arr.first())
                .and_then(|j| str_field(j, &["ManualJournalID"]))
                .unwrap_or_default();
            Ok(ExternalWriteResult {
                external_id: ext_id,
                status: "posted".into(),
                raw: resp,
            })
        })
    }
}

// =============================================================================
// 3. DATEV Accounting / Data Exchange & Documents API (alias: datav)
// =============================================================================

pub struct DatevConnector;

impl DatevConnector {
    fn headers(&self, creds: &ResolvedCredentials) -> Vec<(String, String)> {
        let mut h = Vec::new();
        if let Some(cid) = creds
            .client_id
            .as_deref()
            .or_else(|| {
                creds
                    .extra_headers
                    .get("X-DATEV-Client-Id")
                    .map(String::as_str)
            })
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            h.push(("X-DATEV-Client-Id".into(), cid.to_string()));
        }
        h
    }

    fn client_path(&self, creds: &ResolvedCredentials) -> Result<String, AppError> {
        let base = self.resolved_api_base(creds)?;
        let client_id = creds
            .external_realm_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AppError::Validation(
                    "DATEV requires external_realm_id (DATEV Consultant/Client ID)".into(),
                )
            })?;
        Ok(format!("{}/clients/{}", base, client_id))
    }
}

impl AccountingConnector for DatevConnector {
    fn metadata(&self) -> ProviderCatalogEntry {
        ProviderCatalogEntry {
            provider: "datev".into(),
            aliases: vec!["datav".into(), "datev".into()],
            display_name: "DATEV Accounting (Rechnungswesen / Dokumente)".into(),
            auth_type: "oauth2_pkce".into(),
            authorize_url: "https://login.datev.de/openid/authorize".into(),
            token_url: "https://api.datev.de/token".into(),
            default_api_base: "https://api.datev.de/accounting/v2".into(),
            sandbox_api_base: Some("https://api.datev.de/accounting-sandbox/v2".into()),
            default_scopes: vec![
                "openid".into(),
                "accounting:clients:read".into(),
                "accounting:documents".into(),
                "datev:accounting:exchange".into(),
            ],
            required_headers: vec!["X-DATEV-Client-Id".into()],
            supported_entities: vec![
                "accounts".into(),
                "customers".into(),
                "suppliers".into(),
                "invoices".into(),
                "bills".into(),
                "journals".into(),
            ],
            supports_read: true,
            supports_write: true,
            documentation_notes:
                "Validated against DATEV Developer Portal (developer.datev.de). Uses OAuth 2.0 + PKCE (`login.datev.de`), sends mandatory `X-DATEV-Client-Id` header, and interacts with `/clients/{client_id}/...`."
                    .into(),
        }
    }

    fn test_connection<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
    ) -> BoxFuture<'a, Result<ConnectionHealth, AppError>> {
        Box::pin(async move {
            let accounts = self.list_accounts(creds, 5).await?;
            Ok(ConnectionHealth {
                provider: "datev".into(),
                connected: true,
                reachable: true,
                status_code: 200,
                external_realm_id: creds.external_realm_id.clone(),
                sample_account_count: accounts.len(),
                message: format!(
                    "Connected to DATEV client {:?}; {} sample SKR accounts accessible.",
                    creds.external_realm_id,
                    accounts.len()
                ),
            })
        })
    }

    fn list_accounts<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalAccount>, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/accounts", self.client_path(creds)?);
            let hdrs = self.headers(creds);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                None,
            )
            .await?;
            let arr = resp
                .as_array()
                .cloned()
                .or_else(|| resp.get("items").and_then(|i| i.as_array()).cloned())
                .unwrap_or_default();
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| ExternalAccount {
                    external_id: str_field(&v, &["id", "account_number"]).unwrap_or_default(),
                    code: str_field(&v, &["account_number", "code", "id"]).unwrap_or_default(),
                    name: str_field(&v, &["caption", "name"]).unwrap_or_else(|| "Konto".into()),
                    account_type: str_field(&v, &["account_type", "type"])
                        .unwrap_or_else(|| "asset".into())
                        .to_ascii_lowercase(),
                    currency_code: str_field(&v, &["currency_code"]).or_else(|| Some("EUR".into())),
                    active: true,
                    description: str_field(&v, &["description"]),
                })
                .collect())
        })
    }

    fn list_customers<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalParty>, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/customers", self.client_path(creds)?);
            let hdrs = self.headers(creds);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                None,
            )
            .await?;
            let arr = resp
                .as_array()
                .cloned()
                .or_else(|| resp.get("items").and_then(|i| i.as_array()).cloned())
                .unwrap_or_default();
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["id", "account_number"]).unwrap_or_default(),
                    party_type: "customer".into(),
                    name: str_field(&v, &["name", "company_name"])
                        .unwrap_or_else(|| "Debitor".into()),
                    email: str_field(&v, &["email"]),
                    tax_id: str_field(&v, &["vat_id", "tax_id"]),
                    currency_code: Some("EUR".into()),
                })
                .collect())
        })
    }

    fn list_suppliers<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalParty>, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/vendors", self.client_path(creds)?);
            let hdrs = self.headers(creds);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                None,
            )
            .await?;
            let arr = resp
                .as_array()
                .cloned()
                .or_else(|| resp.get("items").and_then(|i| i.as_array()).cloned())
                .unwrap_or_default();
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["id", "account_number"]).unwrap_or_default(),
                    party_type: "supplier".into(),
                    name: str_field(&v, &["name", "company_name"])
                        .unwrap_or_else(|| "Kreditor".into()),
                    email: str_field(&v, &["email"]),
                    tax_id: str_field(&v, &["vat_id", "tax_id"]),
                    currency_code: Some("EUR".into()),
                })
                .collect())
        })
    }

    fn list_invoices<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalInvoice>, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!(
                "{}/documents?type=outgoing_invoice",
                self.client_path(creds)?
            );
            let hdrs = self.headers(creds);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                None,
            )
            .await?;
            let arr = resp
                .as_array()
                .cloned()
                .or_else(|| resp.get("items").and_then(|i| i.as_array()).cloned())
                .unwrap_or_default();
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| ExternalInvoice {
                    external_id: str_field(&v, &["id"]).unwrap_or_default(),
                    invoice_number: str_field(&v, &["document_number", "id"]).unwrap_or_default(),
                    customer_external_id: str_field(&v, &["customer_id"]).unwrap_or_default(),
                    customer_name: str_field(&v, &["customer_name"]),
                    issue_date: date_from_val(v.get("document_date")),
                    due_date: v.get("due_date").map(|d| date_from_val(Some(d))),
                    currency_code: str_field(&v, &["currency_code"])
                        .unwrap_or_else(|| "EUR".into()),
                    status: str_field(&v, &["status"]).unwrap_or_else(|| "open".into()),
                    total_amount: dec_from_val(v.get("gross_amount")),
                    balance_due: dec_from_val(v.get("open_amount")),
                    lines: vec![],
                })
                .collect())
        })
    }

    fn list_bills<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalBill>, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!(
                "{}/documents?type=incoming_invoice",
                self.client_path(creds)?
            );
            let hdrs = self.headers(creds);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                None,
            )
            .await?;
            let arr = resp
                .as_array()
                .cloned()
                .or_else(|| resp.get("items").and_then(|i| i.as_array()).cloned())
                .unwrap_or_default();
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| ExternalBill {
                    external_id: str_field(&v, &["id"]).unwrap_or_default(),
                    bill_number: str_field(&v, &["document_number", "id"]).unwrap_or_default(),
                    supplier_external_id: str_field(&v, &["vendor_id"]).unwrap_or_default(),
                    supplier_name: str_field(&v, &["vendor_name"]),
                    issue_date: date_from_val(v.get("document_date")),
                    due_date: v.get("due_date").map(|d| date_from_val(Some(d))),
                    currency_code: str_field(&v, &["currency_code"])
                        .unwrap_or_else(|| "EUR".into()),
                    status: str_field(&v, &["status"]).unwrap_or_else(|| "open".into()),
                    total_amount: dec_from_val(v.get("gross_amount")),
                    balance_due: dec_from_val(v.get("open_amount")),
                    lines: vec![],
                })
                .collect())
        })
    }

    fn list_journals<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalJournal>, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/accounting-postings", self.client_path(creds)?);
            let hdrs = self.headers(creds);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                None,
            )
            .await?;
            let arr = resp
                .as_array()
                .cloned()
                .or_else(|| resp.get("items").and_then(|i| i.as_array()).cloned())
                .unwrap_or_default();
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| {
                    let amt = dec_from_val(v.get("amount"));
                    let debit_acc = str_field(&v, &["debit_account"]).unwrap_or_default();
                    let credit_acc = str_field(&v, &["credit_account"]).unwrap_or_default();
                    let text = str_field(&v, &["posting_text"]).unwrap_or_default();
                    ExternalJournal {
                        external_id: str_field(&v, &["id"]).unwrap_or_default(),
                        entry_date: date_from_val(v.get("booking_date")),
                        reference: str_field(&v, &["document_reference"]),
                        narration: text.clone(),
                        currency_code: str_field(&v, &["currency_code"])
                            .unwrap_or_else(|| "EUR".into()),
                        lines: vec![
                            ExternalJournalLine {
                                account_code_or_id: debit_acc,
                                description: text.clone(),
                                debit_amount: amt,
                                credit_amount: Decimal::ZERO,
                            },
                            ExternalJournalLine {
                                account_code_or_id: credit_acc,
                                description: text,
                                debit_amount: Decimal::ZERO,
                                credit_amount: amt,
                            },
                        ],
                    }
                })
                .collect())
        })
    }

    fn create_account<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteAccountPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/accounts", self.client_path(creds)?);
            let hdrs = self.headers(creds);
            let body = json!({
                "account_number": payload.code,
                "caption": payload.name,
                "account_type": payload.account_type,
                "description": payload.description
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id", "account_number"])
                    .unwrap_or_else(|| payload.code.clone()),
                status: "created".into(),
                raw: resp,
            })
        })
    }

    fn create_invoice<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteInvoicePayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/documents", self.client_path(creds)?);
            let hdrs = self.headers(creds);
            let total: Decimal = payload
                .lines
                .iter()
                .map(|l| l.quantity * l.unit_price)
                .sum();
            let body = json!({
                "type": "outgoing_invoice",
                "customer_id": payload.customer_external_id,
                "document_number": payload.invoice_number,
                "document_date": payload.issue_date.to_string(),
                "due_date": payload.due_date.map(|d| d.to_string()),
                "currency_code": payload.currency_code.clone().unwrap_or_else(|| "EUR".into()),
                "gross_amount": total
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id"]).unwrap_or_default(),
                status: "created".into(),
                raw: resp,
            })
        })
    }

    fn create_bill<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteBillPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/documents", self.client_path(creds)?);
            let hdrs = self.headers(creds);
            let total: Decimal = payload
                .lines
                .iter()
                .map(|l| l.quantity * l.unit_price)
                .sum();
            let body = json!({
                "type": "incoming_invoice",
                "vendor_id": payload.supplier_external_id,
                "document_number": payload.bill_number,
                "document_date": payload.issue_date.to_string(),
                "due_date": payload.due_date.map(|d| d.to_string()),
                "currency_code": payload.currency_code.clone().unwrap_or_else(|| "EUR".into()),
                "gross_amount": total
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id"]).unwrap_or_default(),
                status: "created".into(),
                raw: resp,
            })
        })
    }

    fn create_journal<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteJournalPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            validate_write_journal(payload)?;
            let client = build_http_client()?;
            let token = require_bearer(creds)?;
            let url = format!("{}/accounting-postings", self.client_path(creds)?);
            let hdrs = self.headers(creds);
            let body = json!({
                "booking_date": payload.entry_date.to_string(),
                "document_reference": payload.reference,
                "posting_text": payload.narration,
                "currency_code": payload.currency_code.clone().unwrap_or_else(|| "EUR".into()),
                "lines": payload.lines
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &hdrs,
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id"]).unwrap_or_default(),
                status: "posted".into(),
                raw: resp,
            })
        })
    }
}

// =============================================================================
// 4. Zoho Books, Sage Business Cloud, Exact Online REST Adapters
// =============================================================================

macro_rules! impl_standard_rest_connector {
    (
        $name:ident,
        provider_id: $pid:expr,
        aliases: [$($alias:expr),*],
        display: $dname:expr,
        auth_url: $aurl:expr,
        tok_url: $turl:expr,
        api_base: $base:expr,
        scopes: [$($sc:expr),*],
        notes: $notes:expr,
        accounts_path: $acc_p:expr,
        customers_path: $cust_p:expr,
        suppliers_path: $sup_p:expr,
        invoices_path: $inv_p:expr,
        bills_path: $bill_p:expr,
        journals_path: $je_p:expr
    ) => {
        pub struct $name;

        impl AccountingConnector for $name {
            fn metadata(&self) -> ProviderCatalogEntry {
                ProviderCatalogEntry {
                    provider: $pid.into(),
                    aliases: vec![$($alias.into()),*],
                    display_name: $dname.into(),
                    auth_type: "oauth2".into(),
                    authorize_url: $aurl.into(),
                    token_url: $turl.into(),
                    default_api_base: $base.into(),
                    sandbox_api_base: None,
                    default_scopes: vec![$($sc.into()),*],
                    required_headers: vec![],
                    supported_entities: vec![
                        "accounts".into(),
                        "customers".into(),
                        "suppliers".into(),
                        "invoices".into(),
                        "bills".into(),
                        "journals".into(),
                    ],
                    supports_read: true,
                    supports_write: true,
                    documentation_notes: $notes.into(),
                }
            }

            fn test_connection<'a>(
                &'a self,
                creds: &'a ResolvedCredentials,
            ) -> BoxFuture<'a, Result<ConnectionHealth, AppError>> {
                Box::pin(async move {
                    let accounts = self.list_accounts(creds, 5).await?;
                    Ok(ConnectionHealth {
                        provider: $pid.into(),
                        connected: true,
                        reachable: true,
                        status_code: 200,
                        external_realm_id: creds.external_realm_id.clone(),
                        sample_account_count: accounts.len(),
                        message: format!("Connected to {}; {} sample accounts accessible.", $dname, accounts.len()),
                    })
                })
            }

            fn list_accounts<'a>(
                &'a self,
                creds: &'a ResolvedCredentials,
                limit: usize,
            ) -> BoxFuture<'a, Result<Vec<ExternalAccount>, AppError>> {
                Box::pin(async move {
                    let client = build_http_client()?;
                    let token = require_bearer(creds)?;
                    let url = format!("{}{}", self.resolved_api_base(creds)?, $acc_p);
                    let (_, resp) = send_json_with_retry(&client, Method::GET, &url, &format!("Bearer {}", token), &[], None).await?;
                    let arr = extract_array(&resp, &["chartofaccounts", "accounts", "ledger_accounts", "$items", "d"]);
                    Ok(arr.into_iter().take(limit).map(|v| ExternalAccount {
                        external_id: str_field(&v, &["account_id", "id", "ID"]).unwrap_or_default(),
                        code: str_field(&v, &["account_code", "code", "Code"]).unwrap_or_default(),
                        name: str_field(&v, &["account_name", "name", "Name", "Description"]).unwrap_or_else(|| "Account".into()),
                        account_type: str_field(&v, &["account_type", "type", "Type"]).unwrap_or_else(|| "asset".into()).to_ascii_lowercase(),
                        currency_code: str_field(&v, &["currency_code"]),
                        active: true,
                        description: str_field(&v, &["description"]),
                    }).collect())
                })
            }

            fn list_customers<'a>(
                &'a self,
                creds: &'a ResolvedCredentials,
                limit: usize,
            ) -> BoxFuture<'a, Result<Vec<ExternalParty>, AppError>> {
                Box::pin(async move {
                    let client = build_http_client()?;
                    let token = require_bearer(creds)?;
                    let url = format!("{}{}", self.resolved_api_base(creds)?, $cust_p);
                    let (_, resp) = send_json_with_retry(&client, Method::GET, &url, &format!("Bearer {}", token), &[], None).await?;
                    let arr = extract_array(&resp, &["contacts", "customers", "$items", "d"]);
                    Ok(arr.into_iter().take(limit).map(|v| ExternalParty {
                        external_id: str_field(&v, &["contact_id", "id", "ID"]).unwrap_or_default(),
                        party_type: "customer".into(),
                        name: str_field(&v, &["contact_name", "name", "Name"]).unwrap_or_else(|| "Customer".into()),
                        email: str_field(&v, &["email", "Email"]),
                        tax_id: str_field(&v, &["tax_id", "vat_number"]),
                        currency_code: str_field(&v, &["currency_code"]),
                    }).collect())
                })
            }

            fn list_suppliers<'a>(
                &'a self,
                creds: &'a ResolvedCredentials,
                limit: usize,
            ) -> BoxFuture<'a, Result<Vec<ExternalParty>, AppError>> {
                Box::pin(async move {
                    let client = build_http_client()?;
                    let token = require_bearer(creds)?;
                    let url = format!("{}{}", self.resolved_api_base(creds)?, $sup_p);
                    let (_, resp) = send_json_with_retry(&client, Method::GET, &url, &format!("Bearer {}", token), &[], None).await?;
                    let arr = extract_array(&resp, &["contacts", "suppliers", "$items", "d"]);
                    Ok(arr.into_iter().take(limit).map(|v| ExternalParty {
                        external_id: str_field(&v, &["contact_id", "id", "ID"]).unwrap_or_default(),
                        party_type: "supplier".into(),
                        name: str_field(&v, &["contact_name", "name", "Name"]).unwrap_or_else(|| "Supplier".into()),
                        email: str_field(&v, &["email", "Email"]),
                        tax_id: str_field(&v, &["tax_id", "vat_number"]),
                        currency_code: str_field(&v, &["currency_code"]),
                    }).collect())
                })
            }

            fn list_invoices<'a>(
                &'a self,
                creds: &'a ResolvedCredentials,
                limit: usize,
            ) -> BoxFuture<'a, Result<Vec<ExternalInvoice>, AppError>> {
                Box::pin(async move {
                    let client = build_http_client()?;
                    let token = require_bearer(creds)?;
                    let url = format!("{}{}", self.resolved_api_base(creds)?, $inv_p);
                    let (_, resp) = send_json_with_retry(&client, Method::GET, &url, &format!("Bearer {}", token), &[], None).await?;
                    let arr = extract_array(&resp, &["invoices", "sales_invoices", "$items", "d"]);
                    Ok(arr.into_iter().take(limit).map(|v| ExternalInvoice {
                        external_id: str_field(&v, &["invoice_id", "id", "InvoiceID"]).unwrap_or_default(),
                        invoice_number: str_field(&v, &["invoice_number", "number", "InvoiceNumber"]).unwrap_or_default(),
                        customer_external_id: str_field(&v, &["customer_id", "contact_id"]).unwrap_or_default(),
                        customer_name: str_field(&v, &["customer_name", "contact_name"]),
                        issue_date: date_from_val(v.get("date").or_else(|| v.get("issue_date"))),
                        due_date: v.get("due_date").map(|d| date_from_val(Some(d))),
                        currency_code: str_field(&v, &["currency_code"]).unwrap_or_else(|| "USD".into()),
                        status: str_field(&v, &["status"]).unwrap_or_else(|| "open".into()),
                        total_amount: dec_from_val(v.get("total").or_else(|| v.get("total_amount"))),
                        balance_due: dec_from_val(v.get("balance").or_else(|| v.get("outstanding_amount"))),
                        lines: vec![],
                    }).collect())
                })
            }

            fn list_bills<'a>(
                &'a self,
                creds: &'a ResolvedCredentials,
                limit: usize,
            ) -> BoxFuture<'a, Result<Vec<ExternalBill>, AppError>> {
                Box::pin(async move {
                    let client = build_http_client()?;
                    let token = require_bearer(creds)?;
                    let url = format!("{}{}", self.resolved_api_base(creds)?, $bill_p);
                    let (_, resp) = send_json_with_retry(&client, Method::GET, &url, &format!("Bearer {}", token), &[], None).await?;
                    let arr = extract_array(&resp, &["bills", "purchase_invoices", "$items", "d"]);
                    Ok(arr.into_iter().take(limit).map(|v| ExternalBill {
                        external_id: str_field(&v, &["bill_id", "id", "EntryID"]).unwrap_or_default(),
                        bill_number: str_field(&v, &["bill_number", "number", "EntryNumber"]).unwrap_or_default(),
                        supplier_external_id: str_field(&v, &["vendor_id", "contact_id"]).unwrap_or_default(),
                        supplier_name: str_field(&v, &["vendor_name", "contact_name"]),
                        issue_date: date_from_val(v.get("date").or_else(|| v.get("issue_date"))),
                        due_date: v.get("due_date").map(|d| date_from_val(Some(d))),
                        currency_code: str_field(&v, &["currency_code"]).unwrap_or_else(|| "USD".into()),
                        status: str_field(&v, &["status"]).unwrap_or_else(|| "open".into()),
                        total_amount: dec_from_val(v.get("total").or_else(|| v.get("total_amount"))),
                        balance_due: dec_from_val(v.get("balance").or_else(|| v.get("outstanding_amount"))),
                        lines: vec![],
                    }).collect())
                })
            }

            fn list_journals<'a>(
                &'a self,
                creds: &'a ResolvedCredentials,
                limit: usize,
            ) -> BoxFuture<'a, Result<Vec<ExternalJournal>, AppError>> {
                Box::pin(async move {
                    let client = build_http_client()?;
                    let token = require_bearer(creds)?;
                    let url = format!("{}{}", self.resolved_api_base(creds)?, $je_p);
                    let (_, resp) = send_json_with_retry(&client, Method::GET, &url, &format!("Bearer {}", token), &[], None).await?;
                    let arr = extract_array(&resp, &["journals", "$items", "d"]);
                    Ok(arr.into_iter().take(limit).map(|v| ExternalJournal {
                        external_id: str_field(&v, &["journal_id", "id"]).unwrap_or_default(),
                        entry_date: date_from_val(v.get("journal_date").or_else(|| v.get("date"))),
                        reference: str_field(&v, &["reference_number", "reference"]),
                        narration: str_field(&v, &["notes", "description"]).unwrap_or_default(),
                        currency_code: str_field(&v, &["currency_code"]).unwrap_or_else(|| "USD".into()),
                        lines: vec![],
                    }).collect())
                })
            }

            fn create_account<'a>(
                &'a self,
                creds: &'a ResolvedCredentials,
                payload: &'a WriteAccountPayload,
            ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
                Box::pin(async move {
                    let client = build_http_client()?;
                    let token = require_bearer(creds)?;
                    let url = format!("{}{}", self.resolved_api_base(creds)?, $acc_p);
                    let body = json!({
                        "account_code": payload.code,
                        "account_name": payload.name,
                        "account_type": payload.account_type,
                        "description": payload.description
                    });
                    let (_, resp) = send_json_with_retry(&client, Method::POST, &url, &format!("Bearer {}", token), &[], Some(&body)).await?;
                    Ok(ExternalWriteResult {
                        external_id: str_field(&resp, &["account_id", "id"]).unwrap_or_else(|| payload.code.clone()),
                        status: "created".into(),
                        raw: resp,
                    })
                })
            }

            fn create_invoice<'a>(
                &'a self,
                creds: &'a ResolvedCredentials,
                payload: &'a WriteInvoicePayload,
            ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
                Box::pin(async move {
                    let client = build_http_client()?;
                    let token = require_bearer(creds)?;
                    let url = format!("{}{}", self.resolved_api_base(creds)?, $inv_p);
                    let (_, resp) = send_json_with_retry(&client, Method::POST, &url, &format!("Bearer {}", token), &[], Some(&json!(payload))).await?;
                    Ok(ExternalWriteResult {
                        external_id: str_field(&resp, &["invoice_id", "id"]).unwrap_or_default(),
                        status: "created".into(),
                        raw: resp,
                    })
                })
            }

            fn create_bill<'a>(
                &'a self,
                creds: &'a ResolvedCredentials,
                payload: &'a WriteBillPayload,
            ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
                Box::pin(async move {
                    let client = build_http_client()?;
                    let token = require_bearer(creds)?;
                    let url = format!("{}{}", self.resolved_api_base(creds)?, $bill_p);
                    let (_, resp) = send_json_with_retry(&client, Method::POST, &url, &format!("Bearer {}", token), &[], Some(&json!(payload))).await?;
                    Ok(ExternalWriteResult {
                        external_id: str_field(&resp, &["bill_id", "id"]).unwrap_or_default(),
                        status: "created".into(),
                        raw: resp,
                    })
                })
            }

            fn create_journal<'a>(
                &'a self,
                creds: &'a ResolvedCredentials,
                payload: &'a WriteJournalPayload,
            ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
                Box::pin(async move {
                    validate_write_journal(payload)?;
                    let client = build_http_client()?;
                    let token = require_bearer(creds)?;
                    let url = format!("{}{}", self.resolved_api_base(creds)?, $je_p);
                    let (_, resp) = send_json_with_retry(&client, Method::POST, &url, &format!("Bearer {}", token), &[], Some(&json!(payload))).await?;
                    Ok(ExternalWriteResult {
                        external_id: str_field(&resp, &["journal_id", "id"]).unwrap_or_default(),
                        status: "posted".into(),
                        raw: resp,
                    })
                })
            }
        }
    };
}

pub(crate) fn extract_array(v: &Value, keys: &[&str]) -> Vec<Value> {
    if let Some(arr) = v.as_array() {
        return arr.clone();
    }
    // Unwrap SAP OData v2 wrapper `{ "d": { "results": [...] } }` or `{ "d": [...] }`
    if let Some(d) = v.get("d") {
        if let Some(arr) = d.get("results").and_then(|x| x.as_array()) {
            return arr.clone();
        }
        if let Some(arr) = d.as_array() {
            return arr.clone();
        }
    }
    for k in keys {
        if let Some(arr) = v.get(*k).and_then(|x| x.as_array()) {
            return arr.clone();
        }
    }
    Vec::new()
}

impl_standard_rest_connector!(
    ZohoBooksConnector,
    provider_id: "zoho_books",
    aliases: ["zoho", "zoho_books"],
    display: "Zoho Books",
    auth_url: "https://accounts.zoho.com/oauth/v2/auth",
    tok_url: "https://accounts.zoho.com/oauth/v2/token",
    api_base: "https://www.zohoapis.com/books/v3",
    scopes: ["ZohoBooks.fullaccess.all"],
    notes: "Zoho Books REST API v3 (`/chartofaccounts`, `/contacts`, `/invoices`, `/bills`, `/journals`). Regional DC domains supported via `api_base_url`.",
    accounts_path: "/chartofaccounts",
    customers_path: "/contacts?contact_type=customer",
    suppliers_path: "/contacts?contact_type=vendor",
    invoices_path: "/invoices",
    bills_path: "/bills",
    journals_path: "/journals"
);

impl_standard_rest_connector!(
    SageConnector,
    provider_id: "sage",
    aliases: ["sage", "sage_business_cloud"],
    display: "Sage Business Cloud Accounting",
    auth_url: "https://www.sageone.com/oauth2/auth/central",
    tok_url: "https://oauth.accounting.sage.com/token",
    api_base: "https://api.accounting.sage.com/v3.1",
    scopes: ["full_access"],
    notes: "Sage Business Cloud Accounting REST API v3.1 (`/ledger_accounts`, `/contacts`, `/sales_invoices`, `/purchase_invoices`, `/journals`).",
    accounts_path: "/ledger_accounts",
    customers_path: "/contacts?contact_type_id=CUSTOMER",
    suppliers_path: "/contacts?contact_type_id=VENDOR",
    invoices_path: "/sales_invoices",
    bills_path: "/purchase_invoices",
    journals_path: "/journals"
);

impl_standard_rest_connector!(
    ExactOnlineConnector,
    provider_id: "exact_online",
    aliases: ["exact", "exact_online"],
    display: "Exact Online",
    auth_url: "https://start.exactonline.nl/api/oauth2/auth",
    tok_url: "https://start.exactonline.nl/api/oauth2/token",
    api_base: "https://start.exactonline.nl/api/v1",
    scopes: ["financial"],
    notes: "Exact Online REST API v1 (`/financial/GLAccounts`, `/crm/Accounts`, `/salesinvoice/SalesInvoices`, `/purchaseentry/PurchaseEntries`).",
    accounts_path: "/financial/GLAccounts",
    customers_path: "/crm/Accounts?filter=Status eq 'C'",
    suppliers_path: "/crm/Accounts?filter=IsSupplier eq true",
    invoices_path: "/salesinvoice/SalesInvoices",
    bills_path: "/purchaseentry/PurchaseEntries",
    journals_path: "/financialtransaction/TransactionLines"
);
