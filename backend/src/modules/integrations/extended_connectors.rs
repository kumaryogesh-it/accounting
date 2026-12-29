use axum::http::Method;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::time::Duration;

use crate::common::{error::AppError, http_client::send_request};
use crate::modules::integrations::{
    connector::{AccountingConnector, BoxFuture, ExternalWriteResult, ResolvedCredentials},
    model::{
        ConnectionHealth, ExternalAccount, ExternalBill, ExternalDocumentLine, ExternalInvoice,
        ExternalJournal, ExternalJournalLine, ExternalParty, ProviderCatalogEntry,
        WriteAccountPayload, WriteBillPayload, WriteInvoicePayload, WriteJournalPayload,
    },
    providers::{
        build_http_client, date_from_val, dec_from_val, extract_array, require_bearer,
        send_json_with_retry, str_field, validate_write_journal,
    },
};

fn build_realm_prefix(creds: &ResolvedCredentials, prefix_tmpl: &str) -> String {
    match creds
        .external_realm_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(realm) => prefix_tmpl.replace("{realm}", realm),
        None => String::new(),
    }
}

fn rest_headers(creds: &ResolvedCredentials) -> Vec<(String, String)> {
    creds
        .extra_headers
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

fn afas_auth_header(token: &str) -> String {
    if token.starts_with("AfasToken ") || token.starts_with("Bearer ") {
        token.to_string()
    } else if token.contains('.') || token.starts_with("oauth_") {
        format!("Bearer {}", token)
    } else {
        format!("AfasToken {}", token)
    }
}

fn parse_external_lines(v: &Value, keys: &[&str]) -> Vec<ExternalDocumentLine> {
    extract_array(v, keys)
        .into_iter()
        .map(|l| {
            let qty = {
                let d = dec_from_val(l.get("quantity").or_else(|| l.get("qty")));
                if d == Decimal::ZERO {
                    Decimal::ONE
                } else {
                    d
                }
            };
            let amount = dec_from_val(
                l.get("amount")
                    .or_else(|| l.get("total"))
                    .or_else(|| l.get("lineAmount")),
            );
            let unit_price = {
                let p = dec_from_val(l.get("unit_price").or_else(|| l.get("unitPrice")));
                if p == Decimal::ZERO && amount != Decimal::ZERO {
                    (amount / qty).round_dp(4)
                } else {
                    p
                }
            };
            ExternalDocumentLine {
                description: str_field(&l, &["description", "name", "itemDescription"])
                    .unwrap_or_else(|| "Imported item".into()),
                quantity: qty,
                unit_price,
                amount: if amount == Decimal::ZERO {
                    qty * unit_price
                } else {
                    amount
                },
                account_code: str_field(
                    &l,
                    &["account_code", "accountCode", "account_id", "accountId"],
                ),
                item_id: str_field(&l, &["item_id", "itemId"]),
            }
        })
        .collect()
}

// =============================================================================
// 7. FreshBooks Accounting REST Connector
// =============================================================================

pub struct FreshBooksConnector;

impl FreshBooksConnector {
    fn base_account(&self, creds: &ResolvedCredentials) -> Result<String, AppError> {
        let base = self.resolved_api_base(creds)?;
        let realm = build_realm_prefix(creds, "/accounting/account/{realm}");
        Ok(format!("{}{}", base, realm))
    }
}

impl AccountingConnector for FreshBooksConnector {
    fn metadata(&self) -> ProviderCatalogEntry {
        ProviderCatalogEntry {
            provider: "freshbooks".into(),
            aliases: vec!["fresh_books".into(), "fb".into()],
            display_name: "FreshBooks".into(),
            auth_type: "oauth2".into(),
            authorize_url: "https://auth.freshbooks.com/oauth/authorize".into(),
            token_url: "https://api.freshbooks.com/auth/oauth/token".into(),
            default_api_base: "https://api.freshbooks.com".into(),
            sandbox_api_base: None,
            default_scopes: vec![
                "user:profile:read".into(),
                "user:clients:read".into(),
                "user:clients:write".into(),
                "user:invoices:read".into(),
                "user:invoices:write".into(),
                "user:bills:read".into(),
                "user:expenses:read".into(),
            ],
            required_headers: vec![],
            supported_entities: vec![
                "accounts",
                "customers",
                "suppliers",
                "invoices",
                "bills",
                "journals",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            supports_read: true,
            supports_write: true,
            documentation_notes: "FreshBooks Accounting API (`/accounting/account/{accountId}/users/clients`, `/invoices/invoices`, `/bills/bills`, `/expenses/categories`).".into(),
        }
    }

    fn test_connection<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
    ) -> BoxFuture<'a, Result<ConnectionHealth, AppError>> {
        Box::pin(async move {
            let accounts = self.list_accounts(creds, 5).await?;
            Ok(ConnectionHealth {
                provider: "freshbooks".into(),
                connected: true,
                reachable: true,
                status_code: 200,
                external_realm_id: creds.external_realm_id.clone(),
                sample_account_count: accounts.len(),
                message: format!(
                    "Connected to FreshBooks; {} account(s) / categories accessible.",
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
            let url = format!("{}/expenses/categories", self.base_account(creds)?);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                None,
            )
            .await?;
            let root = resp
                .get("response")
                .and_then(|r| r.get("result"))
                .unwrap_or(&resp);
            let arr = extract_array(root, &["categories", "accounts"]);
            Ok(arr
                .into_iter()
                .take(limit)
                .map(|v| ExternalAccount {
                    external_id: str_field(&v, &["id", "categoryid"]).unwrap_or_default(),
                    code: str_field(&v, &["code", "categoryid", "id"]).unwrap_or_default(),
                    name: str_field(&v, &["category", "name"])
                        .unwrap_or_else(|| "Expense Category".into()),
                    account_type: str_field(&v, &["account_type", "type"])
                        .unwrap_or_else(|| "expense".into()),
                    currency_code: str_field(&v, &["currency_code"]),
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
            let url = format!("{}/users/clients", self.base_account(creds)?);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                None,
            )
            .await?;
            let root = resp
                .get("response")
                .and_then(|r| r.get("result"))
                .unwrap_or(&resp);
            Ok(extract_array(root, &["clients", "customers"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["id", "userid"]).unwrap_or_default(),
                    party_type: "customer".into(),
                    name: str_field(&v, &["organization", "fname", "name"])
                        .unwrap_or_else(|| "Client".into()),
                    email: str_field(&v, &["email"]),
                    tax_id: str_field(&v, &["vat_number", "tax_id"]),
                    currency_code: str_field(&v, &["currency_code"]),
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
            let url = format!("{}/bill_vendors/bill_vendors", self.base_account(creds)?);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                None,
            )
            .await?;
            let root = resp
                .get("response")
                .and_then(|r| r.get("result"))
                .unwrap_or(&resp);
            Ok(extract_array(root, &["bill_vendors", "vendors"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["vendorid", "id"]).unwrap_or_default(),
                    party_type: "supplier".into(),
                    name: str_field(&v, &["vendor_name", "name"])
                        .unwrap_or_else(|| "Vendor".into()),
                    email: str_field(&v, &["email", "primary_contact_email"]),
                    tax_id: str_field(&v, &["tax_id"]),
                    currency_code: str_field(&v, &["currency_code"]),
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
            let url = format!("{}/invoices/invoices", self.base_account(creds)?);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                None,
            )
            .await?;
            let root = resp
                .get("response")
                .and_then(|r| r.get("result"))
                .unwrap_or(&resp);
            Ok(extract_array(root, &["invoices"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalInvoice {
                    external_id: str_field(&v, &["id", "invoiceid"]).unwrap_or_default(),
                    invoice_number: str_field(&v, &["invoice_number"]).unwrap_or_default(),
                    customer_external_id: str_field(&v, &["customerid", "customer_id"])
                        .unwrap_or_default(),
                    customer_name: str_field(&v, &["current_organization", "organization"]),
                    issue_date: date_from_val(v.get("create_date").or_else(|| v.get("issue_date"))),
                    due_date: v.get("due_date").map(|d| date_from_val(Some(d))),
                    currency_code: str_field(&v, &["currency_code"])
                        .unwrap_or_else(|| "USD".into()),
                    status: str_field(&v, &["v3_status", "status"])
                        .unwrap_or_else(|| "open".into()),
                    total_amount: dec_from_val(
                        v.get("amount")
                            .and_then(|a| a.get("amount"))
                            .or_else(|| v.get("total")),
                    ),
                    balance_due: dec_from_val(
                        v.get("outstanding")
                            .and_then(|a| a.get("amount"))
                            .or_else(|| v.get("balance")),
                    ),
                    lines: parse_external_lines(&v, &["lines"]),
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
            let url = format!("{}/bills/bills", self.base_account(creds)?);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                None,
            )
            .await?;
            let root = resp
                .get("response")
                .and_then(|r| r.get("result"))
                .unwrap_or(&resp);
            Ok(extract_array(root, &["bills"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalBill {
                    external_id: str_field(&v, &["id"]).unwrap_or_default(),
                    bill_number: str_field(&v, &["bill_number"]).unwrap_or_default(),
                    supplier_external_id: str_field(&v, &["vendorid", "vendor_id"])
                        .unwrap_or_default(),
                    supplier_name: v.get("vendor").and_then(|x| str_field(x, &["vendor_name"])),
                    issue_date: date_from_val(v.get("issue_date")),
                    due_date: v.get("due_date").map(|d| date_from_val(Some(d))),
                    currency_code: str_field(&v, &["currency_code"])
                        .unwrap_or_else(|| "USD".into()),
                    status: str_field(&v, &["status"]).unwrap_or_else(|| "open".into()),
                    total_amount: dec_from_val(v.get("total_amount").and_then(|a| a.get("amount"))),
                    balance_due: dec_from_val(v.get("outstanding").and_then(|a| a.get("amount"))),
                    lines: parse_external_lines(&v, &["lines"]),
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
            let url = format!(
                "{}/journal_entries/journal_entries",
                self.base_account(creds)?
            );
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                None,
            )
            .await?;
            let root = resp
                .get("response")
                .and_then(|r| r.get("result"))
                .unwrap_or(&resp);
            Ok(extract_array(root, &["journal_entries", "journals"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalJournal {
                    external_id: str_field(&v, &["id"]).unwrap_or_default(),
                    entry_date: date_from_val(v.get("user_entered_date").or_else(|| v.get("date"))),
                    reference: str_field(&v, &["name"]),
                    narration: str_field(&v, &["description"]).unwrap_or_default(),
                    currency_code: str_field(&v, &["currency_code"])
                        .unwrap_or_else(|| "USD".into()),
                    lines: vec![],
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
            let url = format!("{}/expenses/categories", self.base_account(creds)?);
            let body = json!({ "category": { "category": payload.name } });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id", "categoryid"])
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
            let url = format!("{}/invoices/invoices", self.base_account(creds)?);
            let body = json!({ "invoice": payload });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id", "invoiceid"]).unwrap_or_default(),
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
            let url = format!("{}/bills/bills", self.base_account(creds)?);
            let body = json!({ "bill": payload });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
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
            let url = format!(
                "{}/journal_entries/journal_entries",
                self.base_account(creds)?
            );
            let body = json!({ "journal_entry": payload });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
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
// 8. Wave Accounting GraphQL Connector
// =============================================================================

pub struct WaveConnector;

impl WaveConnector {
    async fn gql(
        &self,
        creds: &ResolvedCredentials,
        query: &str,
        variables: Value,
    ) -> Result<Value, AppError> {
        let client = build_http_client()?;
        let token = require_bearer(creds)?;
        let url = self.resolved_api_base(creds)?;
        let (_, resp) = send_json_with_retry(
            &client,
            Method::POST,
            &url,
            &format!("Bearer {}", token),
            &rest_headers(creds),
            Some(&json!({ "query": query, "variables": variables })),
        )
        .await?;
        if let Some(errs) = resp.get("errors").and_then(|e| e.as_array()) {
            if !errs.is_empty() {
                return Err(AppError::Validation(format!(
                    "Wave GraphQL returned errors: {}",
                    resp["errors"]
                )));
            }
        }
        Ok(resp.get("data").cloned().unwrap_or(resp))
    }

    fn business_id(creds: &ResolvedCredentials) -> Value {
        json!({ "businessId": creds.external_realm_id.clone().unwrap_or_default() })
    }
}

impl AccountingConnector for WaveConnector {
    fn metadata(&self) -> ProviderCatalogEntry {
        ProviderCatalogEntry {
            provider: "wave".into(),
            aliases: vec!["waveapps".into(), "wave_apps".into()],
            display_name: "Wave Accounting (GraphQL)".into(),
            auth_type: "oauth2".into(),
            authorize_url: "https://api.waveapps.com/oauth2/authorize/".into(),
            token_url: "https://api.waveapps.com/oauth2/token/".into(),
            default_api_base: "https://gql.waveapps.com/graphql/public".into(),
            sandbox_api_base: None,
            default_scopes: vec![
                "account:read".into(),
                "account:write".into(),
                "business:read".into(),
                "customer:read".into(),
                "customer:write".into(),
                "invoice:read".into(),
                "invoice:write".into(),
                "vendor:read".into(),
            ],
            required_headers: vec![],
            supported_entities: vec![
                "accounts",
                "customers",
                "suppliers",
                "invoices",
                "bills",
                "journals",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            supports_read: true,
            supports_write: true,
            documentation_notes: "Wave Financial Public GraphQL API (`POST https://gql.waveapps.com/graphql/public`). Set Business ID in External Realm ID.".into(),
        }
    }

    fn test_connection<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
    ) -> BoxFuture<'a, Result<ConnectionHealth, AppError>> {
        Box::pin(async move {
            let accounts = self.list_accounts(creds, 5).await?;
            Ok(ConnectionHealth {
                provider: "wave".into(),
                connected: true,
                reachable: true,
                status_code: 200,
                external_realm_id: creds.external_realm_id.clone(),
                sample_account_count: accounts.len(),
                message: format!(
                    "Connected to Wave GraphQL API; {} sample account(s) retrieved.",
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
            let q = "query($businessId: ID!) { business(id: $businessId) { accounts(page: 1, pageSize: 50) { edges { node { id displayId name currency { code } type { name } isArchived } } } } }";
            let data = self.gql(creds, q, Self::business_id(creds)).await?;
            let edges = data
                .pointer("/business/accounts/edges")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            Ok(edges
                .into_iter()
                .take(limit)
                .map(|e| {
                    let n = e.get("node").unwrap_or(&e);
                    ExternalAccount {
                        external_id: str_field(n, &["id"]).unwrap_or_default(),
                        code: str_field(n, &["displayId", "id"]).unwrap_or_default(),
                        name: str_field(n, &["name"]).unwrap_or_else(|| "Account".into()),
                        account_type: n
                            .pointer("/type/name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("asset")
                            .to_ascii_lowercase(),
                        currency_code: n
                            .pointer("/currency/code")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                        active: !n
                            .get("isArchived")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false),
                        description: None,
                    }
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
            let q = "query($businessId: ID!) { business(id: $businessId) { customers(page: 1, pageSize: 50) { edges { node { id name email currency { code } } } } } }";
            let data = self.gql(creds, q, Self::business_id(creds)).await?;
            let edges = data
                .pointer("/business/customers/edges")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            Ok(edges
                .into_iter()
                .take(limit)
                .map(|e| {
                    let n = e.get("node").unwrap_or(&e);
                    ExternalParty {
                        external_id: str_field(n, &["id"]).unwrap_or_default(),
                        party_type: "customer".into(),
                        name: str_field(n, &["name"]).unwrap_or_else(|| "Customer".into()),
                        email: str_field(n, &["email"]),
                        tax_id: None,
                        currency_code: n
                            .pointer("/currency/code")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                    }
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
            let q = "query($businessId: ID!) { business(id: $businessId) { vendors(page: 1, pageSize: 50) { edges { node { id name email currency { code } } } } } }";
            let data = self.gql(creds, q, Self::business_id(creds)).await?;
            let edges = data
                .pointer("/business/vendors/edges")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            Ok(edges
                .into_iter()
                .take(limit)
                .map(|e| {
                    let n = e.get("node").unwrap_or(&e);
                    ExternalParty {
                        external_id: str_field(n, &["id"]).unwrap_or_default(),
                        party_type: "supplier".into(),
                        name: str_field(n, &["name"]).unwrap_or_else(|| "Vendor".into()),
                        email: str_field(n, &["email"]),
                        tax_id: None,
                        currency_code: n
                            .pointer("/currency/code")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                    }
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
            let q = "query($businessId: ID!) { business(id: $businessId) { invoices(page: 1, pageSize: 50) { edges { node { id invoiceNumber status invoiceDate dueDate customer { id name } amountDue { value currency { code } } total { value currency { code } } } } } } }";
            let data = self.gql(creds, q, Self::business_id(creds)).await?;
            let edges = data
                .pointer("/business/invoices/edges")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            Ok(edges
                .into_iter()
                .take(limit)
                .map(|e| {
                    let n = e.get("node").unwrap_or(&e);
                    ExternalInvoice {
                        external_id: str_field(n, &["id"]).unwrap_or_default(),
                        invoice_number: str_field(n, &["invoiceNumber"]).unwrap_or_default(),
                        customer_external_id: n
                            .pointer("/customer/id")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string(),
                        customer_name: n
                            .pointer("/customer/name")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                        issue_date: date_from_val(n.get("invoiceDate")),
                        due_date: n.get("dueDate").map(|d| date_from_val(Some(d))),
                        currency_code: n
                            .pointer("/total/currency/code")
                            .and_then(|v| v.as_str())
                            .unwrap_or("USD")
                            .to_string(),
                        status: str_field(n, &["status"]).unwrap_or_else(|| "SAVED".into()),
                        total_amount: dec_from_val(n.pointer("/total/value")),
                        balance_due: dec_from_val(n.pointer("/amountDue/value")),
                        lines: vec![],
                    }
                })
                .collect())
        })
    }

    fn list_bills<'a>(
        &'a self,
        _creds: &'a ResolvedCredentials,
        _limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalBill>, AppError>> {
        Box::pin(async move { Ok(vec![]) })
    }

    fn list_journals<'a>(
        &'a self,
        _creds: &'a ResolvedCredentials,
        _limit: usize,
    ) -> BoxFuture<'a, Result<Vec<ExternalJournal>, AppError>> {
        Box::pin(async move { Ok(vec![]) })
    }

    fn create_account<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteAccountPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            let m = "mutation($input: AccountCreateInput!) { accountCreate(input: $input) { didSucceed account { id name } } }";
            let vars = json!({
                "input": {
                    "businessId": creds.external_realm_id.clone().unwrap_or_default(),
                    "name": payload.name,
                    "displayId": payload.code,
                    "subtype": "EXPENSES"
                }
            });
            let data = self.gql(creds, m, vars).await?;
            let id = data
                .pointer("/accountCreate/account/id")
                .and_then(|v| v.as_str())
                .unwrap_or(&payload.code)
                .to_string();
            Ok(ExternalWriteResult {
                external_id: id,
                status: "created".into(),
                raw: data,
            })
        })
    }

    fn create_invoice<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteInvoicePayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            let m = "mutation($input: InvoiceCreateInput!) { invoiceCreate(input: $input) { didSucceed invoice { id invoiceNumber } } }";
            let vars = json!({
                "input": {
                    "businessId": creds.external_realm_id.clone().unwrap_or_default(),
                    "customerId": payload.customer_external_id,
                    "invoiceDate": payload.issue_date.to_string(),
                    "items": payload.lines.iter().map(|l| json!({
                        "description": l.description,
                        "quantity": l.quantity,
                        "unitPrice": l.unit_price
                    })).collect::<Vec<_>>()
                }
            });
            let data = self.gql(creds, m, vars).await?;
            let id = data
                .pointer("/invoiceCreate/invoice/id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            Ok(ExternalWriteResult {
                external_id: id,
                status: "created".into(),
                raw: data,
            })
        })
    }

    fn create_bill<'a>(
        &'a self,
        _creds: &'a ResolvedCredentials,
        _payload: &'a WriteBillPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            Err(AppError::Validation(
                "Wave Public GraphQL API creates expenses via moneySend transactions rather than AP bills".into(),
            ))
        })
    }

    fn create_journal<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
        payload: &'a WriteJournalPayload,
    ) -> BoxFuture<'a, Result<ExternalWriteResult, AppError>> {
        Box::pin(async move {
            validate_write_journal(payload)?;
            let m = "mutation($input: MoneyTransactionCreateInput!) { moneyTransactionCreate(input: $input) { didSucceed } }";
            let vars = json!({
                "input": {
                    "businessId": creds.external_realm_id.clone().unwrap_or_default(),
                    "externalId": payload.reference,
                    "date": payload.entry_date.to_string(),
                    "description": payload.narration
                }
            });
            let data = self.gql(creds, m, vars).await?;
            Ok(ExternalWriteResult {
                external_id: payload
                    .reference
                    .clone()
                    .unwrap_or_else(|| "wave-tx-created".into()),
                status: "posted".into(),
                raw: data,
            })
        })
    }
}

// =============================================================================
// 9. Microsoft Dynamics 365 Business Central (OData v2.0)
// =============================================================================

pub struct Dynamics365Connector;

impl Dynamics365Connector {
    fn company_url(&self, creds: &ResolvedCredentials, resource: &str) -> Result<String, AppError> {
        let base = self.resolved_api_base(creds)?;
        let company = creds
            .external_realm_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        Ok(match company {
            Some(c) => format!("{}/companies({})/{}", base, c, resource),
            None => format!("{}/{}", base, resource),
        })
    }
}

impl AccountingConnector for Dynamics365Connector {
    fn metadata(&self) -> ProviderCatalogEntry {
        ProviderCatalogEntry {
            provider: "dynamics_365".into(),
            aliases: vec![
                "dynamics365".into(),
                "business_central".into(),
                "d365".into(),
                "bc".into(),
                "microsoft_dynamics".into(),
            ],
            display_name: "Microsoft Dynamics 365 Business Central".into(),
            auth_type: "oauth2".into(),
            authorize_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize".into(),
            token_url: "https://login.microsoftonline.com/common/oauth2/v2.0/token".into(),
            default_api_base:
                "https://api.businesscentral.dynamics.com/v2.0/production/api/v2.0".into(),
            sandbox_api_base: Some(
                "https://api.businesscentral.dynamics.com/v2.0/sandbox/api/v2.0".into(),
            ),
            default_scopes: vec![
                "https://api.businesscentral.dynamics.com/Financials.ReadWrite.All".into(),
                "offline_access".into(),
            ],
            required_headers: vec![],
            supported_entities: vec![
                "accounts",
                "customers",
                "suppliers",
                "invoices",
                "bills",
                "journals",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            supports_read: true,
            supports_write: true,
            documentation_notes: "Dynamics 365 Business Central API v2.0 OData (`/companies({companyId})/accounts`, `customers`, `vendors`, `salesInvoices`, `purchaseInvoices`, `generalLedgerEntries`).".into(),
        }
    }

    fn test_connection<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
    ) -> BoxFuture<'a, Result<ConnectionHealth, AppError>> {
        Box::pin(async move {
            let accs = self.list_accounts(creds, 5).await?;
            Ok(ConnectionHealth {
                provider: "dynamics_365".into(),
                connected: true,
                reachable: true,
                status_code: 200,
                external_realm_id: creds.external_realm_id.clone(),
                sample_account_count: accs.len(),
                message: format!(
                    "Connected to Microsoft Dynamics 365 Business Central; {} account(s) readable.",
                    accs.len()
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
            let url = format!("{}?$top={}", self.company_url(creds, "accounts")?, limit);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalAccount {
                    external_id: str_field(&v, &["id", "number"]).unwrap_or_default(),
                    code: str_field(&v, &["number", "code"]).unwrap_or_default(),
                    name: str_field(&v, &["displayName", "name"])
                        .unwrap_or_else(|| "GL Account".into()),
                    account_type: str_field(&v, &["category", "accountType"])
                        .unwrap_or_else(|| "asset".into())
                        .to_ascii_lowercase(),
                    currency_code: str_field(&v, &["currencyCode"]),
                    active: !v.get("blocked").and_then(|b| b.as_bool()).unwrap_or(false),
                    description: None,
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
            let url = format!("{}?$top={}", self.company_url(creds, "customers")?, limit);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["id", "number"]).unwrap_or_default(),
                    party_type: "customer".into(),
                    name: str_field(&v, &["displayName", "name"])
                        .unwrap_or_else(|| "Customer".into()),
                    email: str_field(&v, &["email"]),
                    tax_id: str_field(&v, &["taxRegistrationNumber"]),
                    currency_code: str_field(&v, &["currencyCode"]),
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
            let url = format!("{}?$top={}", self.company_url(creds, "vendors")?, limit);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["id", "number"]).unwrap_or_default(),
                    party_type: "supplier".into(),
                    name: str_field(&v, &["displayName", "name"])
                        .unwrap_or_else(|| "Vendor".into()),
                    email: str_field(&v, &["email"]),
                    tax_id: str_field(&v, &["taxRegistrationNumber"]),
                    currency_code: str_field(&v, &["currencyCode"]),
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
                "{}?$top={}",
                self.company_url(creds, "salesInvoices")?,
                limit
            );
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalInvoice {
                    external_id: str_field(&v, &["id"]).unwrap_or_default(),
                    invoice_number: str_field(&v, &["number"]).unwrap_or_default(),
                    customer_external_id: str_field(&v, &["customerId", "customerNumber"])
                        .unwrap_or_default(),
                    customer_name: str_field(&v, &["customerName"]),
                    issue_date: date_from_val(v.get("invoiceDate")),
                    due_date: v.get("dueDate").map(|d| date_from_val(Some(d))),
                    currency_code: str_field(&v, &["currencyCode"]).unwrap_or_else(|| "USD".into()),
                    status: str_field(&v, &["status"]).unwrap_or_else(|| "Open".into()),
                    total_amount: dec_from_val(v.get("totalAmountIncludingTax")),
                    balance_due: dec_from_val(v.get("remainingAmount")),
                    lines: parse_external_lines(&v, &["salesInvoiceLines"]),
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
                "{}?$top={}",
                self.company_url(creds, "purchaseInvoices")?,
                limit
            );
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalBill {
                    external_id: str_field(&v, &["id"]).unwrap_or_default(),
                    bill_number: str_field(&v, &["number", "vendorInvoiceNumber"])
                        .unwrap_or_default(),
                    supplier_external_id: str_field(&v, &["vendorId", "vendorNumber"])
                        .unwrap_or_default(),
                    supplier_name: str_field(&v, &["vendorName"]),
                    issue_date: date_from_val(v.get("invoiceDate")),
                    due_date: v.get("dueDate").map(|d| date_from_val(Some(d))),
                    currency_code: str_field(&v, &["currencyCode"]).unwrap_or_else(|| "USD".into()),
                    status: str_field(&v, &["status"]).unwrap_or_else(|| "Open".into()),
                    total_amount: dec_from_val(v.get("totalAmountIncludingTax")),
                    balance_due: dec_from_val(v.get("remainingAmount")),
                    lines: parse_external_lines(&v, &["purchaseInvoiceLines"]),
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
            let url = format!(
                "{}?$top={}",
                self.company_url(creds, "generalLedgerEntries")?,
                limit
            );
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalJournal {
                    external_id: str_field(&v, &["id", "entryNumber"]).unwrap_or_default(),
                    entry_date: date_from_val(v.get("postingDate")),
                    reference: str_field(&v, &["documentNumber"]),
                    narration: str_field(&v, &["description"]).unwrap_or_default(),
                    currency_code: "USD".into(),
                    lines: vec![ExternalJournalLine {
                        account_code_or_id: str_field(&v, &["accountNumber", "accountId"])
                            .unwrap_or_default(),
                        description: str_field(&v, &["description"]).unwrap_or_default(),
                        debit_amount: dec_from_val(v.get("debitAmount")),
                        credit_amount: dec_from_val(v.get("creditAmount")),
                    }],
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
            let url = self.company_url(creds, "accounts")?;
            let body = json!({
                "number": payload.code,
                "displayName": payload.name,
                "category": payload.account_type
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id", "number"])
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
            let url = self.company_url(creds, "salesInvoices")?;
            let body = json!({
                "customerId": payload.customer_external_id,
                "invoiceDate": payload.issue_date.to_string(),
                "dueDate": payload.due_date.map(|d| d.to_string())
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id", "number"]).unwrap_or_default(),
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
            let url = self.company_url(creds, "purchaseInvoices")?;
            let body = json!({
                "vendorId": payload.supplier_external_id,
                "invoiceDate": payload.issue_date.to_string(),
                "dueDate": payload.due_date.map(|d| d.to_string())
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id", "number"]).unwrap_or_default(),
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
            let url = self.company_url(creds, "journalLines")?;
            let body = json!({
                "postingDate": payload.entry_date.to_string(),
                "documentNumber": payload.reference,
                "description": payload.narration,
                "lines": payload.lines
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &rest_headers(creds),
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
// 10-15: Odoo, SAP Business One, AFAS Profit, NetSuite, MYOB, FreeAgent
// =============================================================================

macro_rules! impl_custom_erp_connector {
    (
        $name:ident,
        provider_id: $pid:expr,
        aliases: [$($alias:expr),*],
        display: $dname:expr,
        auth_type: $atype:expr,
        auth_url: $aurl:expr,
        tok_url: $turl:expr,
        api_base: $base:expr,
        sandbox_base: $sbox:expr,
        scopes: [$($sc:expr),*],
        req_headers: [$($rh:expr),*],
        notes: $notes:expr,
        accounts_path: $acc_p:expr,
        customers_path: $cust_p:expr,
        suppliers_path: $sup_p:expr,
        invoices_path: $inv_p:expr,
        bills_path: $bill_p:expr,
        journals_path: $je_p:expr,
        array_keys: [$($ak:expr),*],
        afas_mode: $afas:expr
    ) => {
        pub struct $name;

        impl $name {
            fn auth_hdr(token: &str) -> String {
                if $afas {
                    afas_auth_header(token)
                } else {
                    format!("Bearer {}", token)
                }
            }
        }

        impl AccountingConnector for $name {
            fn metadata(&self) -> ProviderCatalogEntry {
                ProviderCatalogEntry {
                    provider: $pid.into(),
                    aliases: vec![$($alias.into()),*],
                    display_name: $dname.into(),
                    auth_type: $atype.into(),
                    authorize_url: $aurl.into(),
                    token_url: $turl.into(),
                    default_api_base: $base.into(),
                    sandbox_api_base: $sbox,
                    default_scopes: vec![$($sc.into()),*],
                    required_headers: vec![$($rh.into()),*],
                    supported_entities: vec![
                        "accounts", "customers", "suppliers", "invoices", "bills", "journals"
                    ].into_iter().map(String::from).collect(),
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
                    let accs = self.list_accounts(creds, 5).await?;
                    Ok(ConnectionHealth {
                        provider: $pid.into(),
                        connected: true,
                        reachable: true,
                        status_code: 200,
                        external_realm_id: creds.external_realm_id.clone(),
                        sample_account_count: accs.len(),
                        message: format!("Connected to {}; {} sample account(s) retrieved.", $dname, accs.len()),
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
                    let (_, resp) = send_json_with_retry(&client, Method::GET, &url, &Self::auth_hdr(token), &rest_headers(creds), None).await?;
                    Ok(extract_array(&resp, &[$($ak),*]).into_iter().take(limit).map(|v| ExternalAccount {
                        external_id: str_field(&v, &["id", "Code", "code", "AccountCode", "AcctNum", "UID", "url"]).unwrap_or_default(),
                        code: str_field(&v, &["code", "Code", "DisplayID", "acctNumber", "AccountId", "nominal_code"]).unwrap_or_default(),
                        name: str_field(&v, &["name", "Name", "AccountName", "acctName", "Description", "description"]).unwrap_or_else(|| "Account".into()),
                        account_type: str_field(&v, &["account_type", "AccountType", "Type", "acctType", "classification"]).unwrap_or_else(|| "asset".into()).to_ascii_lowercase(),
                        currency_code: str_field(&v, &["currency_code", "Currency"]),
                        active: true,
                        description: str_field(&v, &["description", "Description"]),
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
                    let (_, resp) = send_json_with_retry(&client, Method::GET, &url, &Self::auth_hdr(token), &rest_headers(creds), None).await?;
                    Ok(extract_array(&resp, &[$($ak),*]).into_iter().take(limit).map(|v| ExternalParty {
                        external_id: str_field(&v, &["id", "CardCode", "UID", "DebtorId", "entityId"]).unwrap_or_default(),
                        party_type: "customer".into(),
                        name: str_field(&v, &["name", "CardName", "Name", "CompanyName", "organisation_name", "DebtorName"]).unwrap_or_else(|| "Customer".into()),
                        email: str_field(&v, &["email", "EmailAddress", "Email"]),
                        tax_id: str_field(&v, &["vat", "FederalTaxID", "tax_id", "ABN"]),
                        currency_code: str_field(&v, &["currency_code", "Currency"]),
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
                    let (_, resp) = send_json_with_retry(&client, Method::GET, &url, &Self::auth_hdr(token), &rest_headers(creds), None).await?;
                    Ok(extract_array(&resp, &[$($ak),*]).into_iter().take(limit).map(|v| ExternalParty {
                        external_id: str_field(&v, &["id", "CardCode", "UID", "CreditorId", "entityId"]).unwrap_or_default(),
                        party_type: "supplier".into(),
                        name: str_field(&v, &["name", "CardName", "Name", "CompanyName", "organisation_name", "CreditorName"]).unwrap_or_else(|| "Supplier".into()),
                        email: str_field(&v, &["email", "EmailAddress", "Email"]),
                        tax_id: str_field(&v, &["vat", "FederalTaxID", "tax_id", "ABN"]),
                        currency_code: str_field(&v, &["currency_code", "Currency"]),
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
                    let (_, resp) = send_json_with_retry(&client, Method::GET, &url, &Self::auth_hdr(token), &rest_headers(creds), None).await?;
                    Ok(extract_array(&resp, &[$($ak),*]).into_iter().take(limit).map(|v| ExternalInvoice {
                        external_id: str_field(&v, &["id", "DocEntry", "UID", "InvoiceId", "tranId"]).unwrap_or_default(),
                        invoice_number: str_field(&v, &["name", "DocNum", "Number", "InvoiceNumber", "reference"]).unwrap_or_default(),
                        customer_external_id: str_field(&v, &["partner_id", "CardCode", "DebtorId", "customer_id", "contact"]).unwrap_or_default(),
                        customer_name: str_field(&v, &["partner_name", "CardName", "CustomerName"]),
                        issue_date: date_from_val(v.get("invoice_date").or_else(|| v.get("DocDate")).or_else(|| v.get("Date")).or_else(|| v.get("dated_on"))),
                        due_date: v.get("due_date").or_else(|| v.get("DocDueDate")).or_else(|| v.get("due_on")).map(|d| date_from_val(Some(d))),
                        currency_code: str_field(&v, &["currency", "DocCurrency", "currency_code"]).unwrap_or_else(|| "USD".into()),
                        status: str_field(&v, &["state", "DocumentStatus", "Status", "status"]).unwrap_or_else(|| "open".into()),
                        total_amount: dec_from_val(v.get("amount_total").or_else(|| v.get("DocTotal")).or_else(|| v.get("TotalAmount")).or_else(|| v.get("total_value"))),
                        balance_due: dec_from_val(v.get("amount_residual").or_else(|| v.get("BalanceDueAmount")).or_else(|| v.get("due_value"))),
                        lines: parse_external_lines(&v, &["lines", "DocumentLines", "Lines", "invoice_items"]),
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
                    let (_, resp) = send_json_with_retry(&client, Method::GET, &url, &Self::auth_hdr(token), &rest_headers(creds), None).await?;
                    Ok(extract_array(&resp, &[$($ak),*]).into_iter().take(limit).map(|v| ExternalBill {
                        external_id: str_field(&v, &["id", "DocEntry", "UID", "BillId"]).unwrap_or_default(),
                        bill_number: str_field(&v, &["name", "DocNum", "Number", "reference"]).unwrap_or_default(),
                        supplier_external_id: str_field(&v, &["partner_id", "CardCode", "CreditorId", "supplier_id", "contact"]).unwrap_or_default(),
                        supplier_name: str_field(&v, &["partner_name", "CardName", "SupplierName"]),
                        issue_date: date_from_val(v.get("invoice_date").or_else(|| v.get("DocDate")).or_else(|| v.get("Date")).or_else(|| v.get("dated_on"))),
                        due_date: v.get("due_date").or_else(|| v.get("DocDueDate")).or_else(|| v.get("due_on")).map(|d| date_from_val(Some(d))),
                        currency_code: str_field(&v, &["currency", "DocCurrency", "currency_code"]).unwrap_or_else(|| "USD".into()),
                        status: str_field(&v, &["state", "DocumentStatus", "Status", "status"]).unwrap_or_else(|| "open".into()),
                        total_amount: dec_from_val(v.get("amount_total").or_else(|| v.get("DocTotal")).or_else(|| v.get("TotalAmount")).or_else(|| v.get("total_value"))),
                        balance_due: dec_from_val(v.get("amount_residual").or_else(|| v.get("BalanceDueAmount")).or_else(|| v.get("due_value"))),
                        lines: parse_external_lines(&v, &["lines", "DocumentLines", "Lines", "bill_items"]),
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
                    let (_, resp) = send_json_with_retry(&client, Method::GET, &url, &Self::auth_hdr(token), &rest_headers(creds), None).await?;
                    Ok(extract_array(&resp, &[$($ak),*]).into_iter().take(limit).map(|v| ExternalJournal {
                        external_id: str_field(&v, &["id", "JdtNum", "UID"]).unwrap_or_default(),
                        entry_date: date_from_val(v.get("date").or_else(|| v.get("ReferenceDate")).or_else(|| v.get("DateOccurred"))),
                        reference: str_field(&v, &["ref", "Reference", "DisplayID"]),
                        narration: str_field(&v, &["narration", "Memo", "description"]).unwrap_or_default(),
                        currency_code: str_field(&v, &["currency_code", "currency"]).unwrap_or_else(|| "USD".into()),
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
                        "code": payload.code,
                        "name": payload.name,
                        "account_type": payload.account_type,
                        "description": payload.description
                    });
                    let (_, resp) = send_json_with_retry(&client, Method::POST, &url, &Self::auth_hdr(token), &rest_headers(creds), Some(&body)).await?;
                    Ok(ExternalWriteResult {
                        external_id: str_field(&resp, &["id", "Code", "UID", "account_id"]).unwrap_or_else(|| payload.code.clone()),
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
                    let (_, resp) = send_json_with_retry(&client, Method::POST, &url, &Self::auth_hdr(token), &rest_headers(creds), Some(&json!(payload))).await?;
                    Ok(ExternalWriteResult {
                        external_id: str_field(&resp, &["id", "DocEntry", "UID", "invoice_id"]).unwrap_or_default(),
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
                    let (_, resp) = send_json_with_retry(&client, Method::POST, &url, &Self::auth_hdr(token), &rest_headers(creds), Some(&json!(payload))).await?;
                    Ok(ExternalWriteResult {
                        external_id: str_field(&resp, &["id", "DocEntry", "UID", "bill_id"]).unwrap_or_default(),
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
                    let (_, resp) = send_json_with_retry(&client, Method::POST, &url, &Self::auth_hdr(token), &rest_headers(creds), Some(&json!(payload))).await?;
                    Ok(ExternalWriteResult {
                        external_id: str_field(&resp, &["id", "JdtNum", "UID"]).unwrap_or_default(),
                        status: "posted".into(),
                        raw: resp,
                    })
                })
            }
        }
    };
}

impl_custom_erp_connector!(
    OdooConnector,
    provider_id: "odoo",
    aliases: ["odoo", "odoo_erp", "odoo_accounting"],
    display: "Odoo Accounting / ERP",
    auth_type: "oauth2",
    auth_url: "https://accounts.odoo.com/oauth2/auth",
    tok_url: "https://accounts.odoo.com/oauth2/token",
    api_base: "https://your-company.odoo.com/api/v1",
    sandbox_base: None,
    scopes: ["accounting.read", "accounting.write"],
    req_headers: ["X-Odoo-Db"],
    notes: "Odoo Accounting REST/API Bridge (`account.account`, `res.partner`, `account.move` for customer invoices, vendor bills & journal entries).",
    accounts_path: "/accounts",
    customers_path: "/customers",
    suppliers_path: "/suppliers",
    invoices_path: "/invoices",
    bills_path: "/bills",
    journals_path: "/journals",
    array_keys: ["records", "results", "data", "items"],
    afas_mode: false
);

fn sap_headers(creds: &ResolvedCredentials, default_header_key: &str) -> Vec<(String, String)> {
    let mut hdrs = rest_headers(creds);
    if !hdrs
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case(default_header_key))
    {
        if let Some(realm) = creds
            .external_realm_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            hdrs.push((default_header_key.to_string(), realm.to_string()));
        }
    }
    hdrs
}

// =============================================================================
// SAP Business One Service Layer (OData v4 /b1s/v2)
// =============================================================================

pub struct SapBusinessOneConnector;

impl SapBusinessOneConnector {
    fn map_b1_account_type(raw: Option<&str>) -> String {
        match raw.unwrap_or("").trim() {
            "at_Revenues" => "revenue".into(),
            "at_Expenses" => "expenses".into(),
            _ => "assets".into(),
        }
    }
}

impl AccountingConnector for SapBusinessOneConnector {
    fn metadata(&self) -> ProviderCatalogEntry {
        ProviderCatalogEntry {
            provider: "sap_business_one".into(),
            aliases: vec!["sap_business_one".into(), "sap_b1".into(), "sap".into()],
            display_name: "SAP Business One Service Layer".into(),
            auth_type: "api_key".into(),
            authorize_url: "https://sap-b1.local:50000/b1s/v2/Login".into(),
            token_url: "https://sap-b1.local:50000/b1s/v2/Login".into(),
            default_api_base: "https://sap-b1.local:50000/b1s/v2".into(),
            sandbox_api_base: None,
            default_scopes: vec!["b1s.full".into()],
            required_headers: vec!["B1S-CompanyDB".into()],
            supported_entities: vec![
                "accounts",
                "customers",
                "suppliers",
                "invoices",
                "bills",
                "journals",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            supports_read: true,
            supports_write: true,
            documentation_notes: "SAP Business One OData v4 Service Layer (`/ChartOfAccounts`, `/BusinessPartners`, `/Invoices`, `/PurchaseInvoices`, `/JournalEntries`). Uses `B1S-CompanyDB` header.".into(),
        }
    }

    fn test_connection<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
    ) -> BoxFuture<'a, Result<ConnectionHealth, AppError>> {
        Box::pin(async move {
            let accs = self.list_accounts(creds, 5).await?;
            Ok(ConnectionHealth {
                provider: "sap_business_one".into(),
                connected: true,
                reachable: true,
                status_code: 200,
                external_realm_id: creds.external_realm_id.clone(),
                sample_account_count: accs.len(),
                message: format!(
                    "Connected to SAP Business One Service Layer; {} account(s) retrieved.",
                    accs.len()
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
            let url = format!("{}/ChartOfAccounts", self.resolved_api_base(creds)?);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "B1S-CompanyDB"),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value", "items"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalAccount {
                    external_id: str_field(&v, &["Code", "code", "id"]).unwrap_or_default(),
                    code: str_field(&v, &["Code", "code", "FormatCode"]).unwrap_or_default(),
                    name: str_field(&v, &["Name", "name", "AccountName"])
                        .unwrap_or_else(|| "SAP Account".into()),
                    account_type: Self::map_b1_account_type(
                        v.get("AccountType")
                            .or_else(|| v.get("account_type"))
                            .and_then(|s| s.as_str()),
                    ),
                    currency_code: str_field(&v, &["AcctCurrency", "currency_code"]),
                    active: true,
                    description: str_field(&v, &["ForeignName", "description"]),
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
                "{}/BusinessPartners?$filter=CardType eq 'cCustomer'",
                self.resolved_api_base(creds)?
            );
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "B1S-CompanyDB"),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value", "items"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["CardCode", "id"]).unwrap_or_default(),
                    party_type: "customer".into(),
                    name: str_field(&v, &["CardName", "name"]).unwrap_or_else(|| "SAP Customer".into()),
                    email: str_field(&v, &["EmailAddress", "email"]),
                    tax_id: str_field(&v, &["FederalTaxID", "tax_id"]),
                    currency_code: str_field(&v, &["Currency", "currency_code"]),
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
                "{}/BusinessPartners?$filter=CardType eq 'cSupplier'",
                self.resolved_api_base(creds)?
            );
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "B1S-CompanyDB"),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value", "items"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["CardCode", "id"]).unwrap_or_default(),
                    party_type: "supplier".into(),
                    name: str_field(&v, &["CardName", "name"]).unwrap_or_else(|| "SAP Vendor".into()),
                    email: str_field(&v, &["EmailAddress", "email"]),
                    tax_id: str_field(&v, &["FederalTaxID", "tax_id"]),
                    currency_code: str_field(&v, &["Currency", "currency_code"]),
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
            let url = format!("{}/Invoices", self.resolved_api_base(creds)?);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "B1S-CompanyDB"),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value", "items"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalInvoice {
                    external_id: str_field(&v, &["DocEntry", "id"]).unwrap_or_default(),
                    invoice_number: str_field(&v, &["DocNum", "NumAtCard", "name"])
                        .unwrap_or_default(),
                    customer_external_id: str_field(&v, &["CardCode", "partner_id"])
                        .unwrap_or_default(),
                    customer_name: str_field(&v, &["CardName", "partner_name"]),
                    issue_date: date_from_val(v.get("DocDate").or_else(|| v.get("invoice_date"))),
                    due_date: v
                        .get("DocDueDate")
                        .or_else(|| v.get("due_date"))
                        .map(|d| date_from_val(Some(d))),
                    currency_code: str_field(&v, &["DocCurrency", "currency"])
                        .unwrap_or_else(|| "USD".into()),
                    status: str_field(&v, &["DocumentStatus", "status"])
                        .unwrap_or_else(|| "open".into()),
                    total_amount: dec_from_val(v.get("DocTotal").or_else(|| v.get("amount_total"))),
                    balance_due: dec_from_val(
                        v.get("DocTotal")
                            .or_else(|| v.get("amount_residual")),
                    ),
                    lines: parse_external_lines(&v, &["DocumentLines", "lines"]),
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
            let url = format!("{}/PurchaseInvoices", self.resolved_api_base(creds)?);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "B1S-CompanyDB"),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value", "items"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalBill {
                    external_id: str_field(&v, &["DocEntry", "id"]).unwrap_or_default(),
                    bill_number: str_field(&v, &["DocNum", "NumAtCard", "name"])
                        .unwrap_or_default(),
                    supplier_external_id: str_field(&v, &["CardCode", "partner_id"])
                        .unwrap_or_default(),
                    supplier_name: str_field(&v, &["CardName", "partner_name"]),
                    issue_date: date_from_val(v.get("DocDate").or_else(|| v.get("invoice_date"))),
                    due_date: v
                        .get("DocDueDate")
                        .or_else(|| v.get("due_date"))
                        .map(|d| date_from_val(Some(d))),
                    currency_code: str_field(&v, &["DocCurrency", "currency"])
                        .unwrap_or_else(|| "USD".into()),
                    status: str_field(&v, &["DocumentStatus", "status"])
                        .unwrap_or_else(|| "open".into()),
                    total_amount: dec_from_val(v.get("DocTotal").or_else(|| v.get("amount_total"))),
                    balance_due: dec_from_val(
                        v.get("DocTotal")
                            .or_else(|| v.get("amount_residual")),
                    ),
                    lines: parse_external_lines(&v, &["DocumentLines", "lines"]),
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
            let url = format!("{}/JournalEntries", self.resolved_api_base(creds)?);
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "B1S-CompanyDB"),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value", "items"])
                .into_iter()
                .take(limit)
                .map(|v| {
                    let lines = extract_array(&v, &["JournalEntryLines", "lines"])
                        .into_iter()
                        .map(|jl| ExternalJournalLine {
                            account_code_or_id: str_field(&jl, &["AccountCode", "account_code", "account_code_or_id"])
                                .unwrap_or_default(),
                            debit_amount: dec_from_val(jl.get("Debit").or_else(|| jl.get("debit"))),
                            credit_amount: dec_from_val(
                                jl.get("Credit").or_else(|| jl.get("credit")),
                            ),
                            description: str_field(&jl, &["LineMemo", "description"])
                                .unwrap_or_default(),
                        })
                        .collect();
                    ExternalJournal {
                        external_id: str_field(&v, &["JdtNum", "Number", "id"]).unwrap_or_default(),
                        entry_date: date_from_val(
                            v.get("ReferenceDate").or_else(|| v.get("date")),
                        ),
                        reference: str_field(&v, &["Reference", "ref"]),
                        narration: str_field(&v, &["Memo", "narration"]).unwrap_or_default(),
                        currency_code: str_field(&v, &["TransactionCode", "currency_code"])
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
            let url = format!("{}/ChartOfAccounts", self.resolved_api_base(creds)?);
            let sap_type = match payload.account_type.to_ascii_lowercase().as_str() {
                "revenue" | "income" | "other_income" => "at_Revenues",
                "expense" | "expenses" | "cost_of_goods_sold" | "other_expenses" => "at_Expenses",
                _ => "at_Other",
            };
            let body = json!({
                "Code": payload.code,
                "Name": payload.name,
                "AccountType": sap_type,
                "ForeignName": payload.description
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "B1S-CompanyDB"),
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["Code", "id"])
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
            let url = format!("{}/Invoices", self.resolved_api_base(creds)?);
            let doc_lines: Vec<Value> = payload
                .lines
                .iter()
                .map(|l| {
                    json!({
                        "ItemDescription": l.description,
                        "Quantity": l.quantity,
                        "UnitPrice": l.unit_price,
                        "AccountCode": l.account_code_or_id
                    })
                })
                .collect();
            let body = json!({
                "CardCode": payload.customer_external_id,
                "NumAtCard": payload.invoice_number,
                "DocDate": payload.issue_date,
                "DocDueDate": payload.due_date,
                "DocCurrency": payload.currency_code,
                "DocumentLines": doc_lines
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "B1S-CompanyDB"),
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["DocEntry", "DocNum", "id"]).unwrap_or_default(),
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
            let url = format!("{}/PurchaseInvoices", self.resolved_api_base(creds)?);
            let doc_lines: Vec<Value> = payload
                .lines
                .iter()
                .map(|l| {
                    json!({
                        "ItemDescription": l.description,
                        "Quantity": l.quantity,
                        "UnitPrice": l.unit_price,
                        "AccountCode": l.account_code_or_id
                    })
                })
                .collect();
            let body = json!({
                "CardCode": payload.supplier_external_id,
                "NumAtCard": payload.bill_number,
                "DocDate": payload.issue_date,
                "DocDueDate": payload.due_date,
                "DocCurrency": payload.currency_code,
                "DocumentLines": doc_lines
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "B1S-CompanyDB"),
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["DocEntry", "DocNum", "id"]).unwrap_or_default(),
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
            let url = format!("{}/JournalEntries", self.resolved_api_base(creds)?);
            let je_lines: Vec<Value> = payload
                .lines
                .iter()
                .map(|l| {
                    json!({
                        "AccountCode": l.account_code_or_id,
                        "Debit": l.debit_amount,
                        "Credit": l.credit_amount,
                        "LineMemo": l.description
                    })
                })
                .collect();
            let body = json!({
                "ReferenceDate": payload.entry_date,
                "Reference": payload.reference,
                "Memo": payload.narration,
                "JournalEntryLines": je_lines
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "B1S-CompanyDB"),
                Some(&body),
            )
            .await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["JdtNum", "Number", "id"]).unwrap_or_default(),
                status: "posted".into(),
                raw: resp,
            })
        })
    }
}

// =============================================================================
// SAP S/4HANA Cloud Finance (OData v2/v4 & BTP XSUAA OAuth 2.0)
// =============================================================================

pub struct SapS4HanaConnector;

impl SapS4HanaConnector {
    fn map_s4_account_type(raw: Option<&str>) -> String {
        match raw.unwrap_or("").trim().to_ascii_uppercase().as_str() {
            "X" | "B" | "C" => "assets".into(),
            "N" => "expenses".into(),
            "P" => "revenue".into(),
            _ => "assets".into(),
        }
    }
}

impl AccountingConnector for SapS4HanaConnector {
    fn metadata(&self) -> ProviderCatalogEntry {
        ProviderCatalogEntry {
            provider: "sap_s4hana".into(),
            aliases: vec!["sap_s4hana".into(), "sap_s4".into(), "s4hana".into(), "sap_cloud".into()],
            display_name: "SAP S/4HANA Cloud Finance".into(),
            auth_type: "oauth2".into(),
            authorize_url: "https://authentication.eu10.hana.ondemand.com/oauth/authorize".into(),
            token_url: "https://your-tenant.authentication.eu10.hana.ondemand.com/oauth/token".into(),
            default_api_base: "https://my-tenant-api.s4hana.cloud.sap/sap/opu/odata/sap".into(),
            sandbox_api_base: Some("https://sandbox.api.sap.com/s4hanacloud/sap/opu/odata/sap".into()),
            default_scopes: vec!["API_GLACCOUNTINCHARTOFACCOUNTS_SRV".into(), "API_BUSINESS_PARTNER".into(), "API_JOURNALENTRY_SRV".into()],
            required_headers: vec!["sap-client".into()],
            supported_entities: vec![
                "accounts",
                "customers",
                "suppliers",
                "invoices",
                "bills",
                "journals",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            supports_read: true,
            supports_write: true,
            documentation_notes: "SAP S/4HANA Cloud OData Finance API (`API_GLACCOUNTINCHARTOFACCOUNTS_SRV`, `API_BUSINESS_PARTNER`, `API_BILLING_DOCUMENT_SRV`, `API_SUPPLIERINVOICE_PROCESS_SRV`, `API_JOURNALENTRY_SRV`). Sends `sap-client` header.".into(),
        }
    }

    fn test_connection<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
    ) -> BoxFuture<'a, Result<ConnectionHealth, AppError>> {
        Box::pin(async move {
            let accs = self.list_accounts(creds, 5).await?;
            Ok(ConnectionHealth {
                provider: "sap_s4hana".into(),
                connected: true,
                reachable: true,
                status_code: 200,
                external_realm_id: creds.external_realm_id.clone(),
                sample_account_count: accs.len(),
                message: format!(
                    "Connected to SAP S/4HANA Cloud OData; {} G/L account(s) accessible.",
                    accs.len()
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
            let url = format!(
                "{}/API_GLACCOUNTINCHARTOFACCOUNTS_SRV/A_GLAccountInChartOfAccounts",
                self.resolved_api_base(creds)?
            );
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "sap-client"),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value", "items"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalAccount {
                    external_id: str_field(&v, &["GLAccount", "id", "Code"]).unwrap_or_default(),
                    code: str_field(&v, &["GLAccount", "code"]).unwrap_or_default(),
                    name: str_field(&v, &["GLAccountName", "GLAccountLongName", "name"])
                        .unwrap_or_else(|| "S/4HANA G/L Account".into()),
                    account_type: Self::map_s4_account_type(
                        v.get("GLAccountType")
                            .or_else(|| v.get("account_type"))
                            .and_then(|s| s.as_str()),
                    ),
                    currency_code: str_field(&v, &["AccountCurrency", "currency_code"]),
                    active: true,
                    description: str_field(&v, &["GLAccountGroup", "description"]),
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
                "{}/API_BUSINESS_PARTNER/A_BusinessPartner?$filter=Customer ne ''",
                self.resolved_api_base(creds)?
            );
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "sap-client"),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value", "items"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["BusinessPartner", "Customer", "id"])
                        .unwrap_or_default(),
                    party_type: "customer".into(),
                    name: str_field(
                        &v,
                        &[
                            "BusinessPartnerFullName",
                            "OrganizationBPName1",
                            "BusinessPartnerName",
                            "name",
                        ],
                    )
                    .unwrap_or_else(|| "SAP Customer".into()),
                    email: str_field(&v, &["EmailAddress", "email"]),
                    tax_id: str_field(&v, &["BPTaxNumber", "tax_id"]),
                    currency_code: str_field(&v, &["Currency", "currency_code"]),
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
                "{}/API_BUSINESS_PARTNER/A_BusinessPartner?$filter=Supplier ne ''",
                self.resolved_api_base(creds)?
            );
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "sap-client"),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value", "items"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["BusinessPartner", "Supplier", "id"])
                        .unwrap_or_default(),
                    party_type: "supplier".into(),
                    name: str_field(
                        &v,
                        &[
                            "BusinessPartnerFullName",
                            "OrganizationBPName1",
                            "BusinessPartnerName",
                            "name",
                        ],
                    )
                    .unwrap_or_else(|| "SAP Supplier".into()),
                    email: str_field(&v, &["EmailAddress", "email"]),
                    tax_id: str_field(&v, &["BPTaxNumber", "tax_id"]),
                    currency_code: str_field(&v, &["Currency", "currency_code"]),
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
                "{}/API_BILLING_DOCUMENT_SRV/A_BillingDocument",
                self.resolved_api_base(creds)?
            );
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "sap-client"),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value", "items"])
                .into_iter()
                .take(limit)
                .map(|v| {
                    let tot = dec_from_val(
                        v.get("TotalNetAmount")
                            .or_else(|| v.get("TotalGrossAmount"))
                            .or_else(|| v.get("amount_total")),
                    );
                    ExternalInvoice {
                        external_id: str_field(&v, &["BillingDocument", "id"]).unwrap_or_default(),
                        invoice_number: str_field(
                            &v,
                            &["BillingDocument", "PurchaseOrderByCustomer"],
                        )
                        .unwrap_or_default(),
                        customer_external_id: str_field(&v, &["SoldToParty", "PayerParty"])
                            .unwrap_or_default(),
                        customer_name: str_field(&v, &["SoldToPartyName", "customer_name"]),
                        issue_date: date_from_val(
                            v.get("BillingDocumentDate").or_else(|| v.get("CreationDate")),
                        ),
                        due_date: v
                            .get("PaymentDueDate")
                            .map(|d| date_from_val(Some(d))),
                        currency_code: str_field(&v, &["TransactionCurrency", "currency_code"])
                            .unwrap_or_else(|| "USD".into()),
                        status: str_field(&v, &["OverallBillingStatus", "status"])
                            .unwrap_or_else(|| "open".into()),
                        total_amount: tot,
                        balance_due: tot,
                        lines: parse_external_lines(&v, &["to_Item", "lines"]),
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
                "{}/API_SUPPLIERINVOICE_PROCESS_SRV/A_SupplierInvoice",
                self.resolved_api_base(creds)?
            );
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "sap-client"),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value", "items"])
                .into_iter()
                .take(limit)
                .map(|v| {
                    let tot = dec_from_val(
                        v.get("InvoiceGrossAmount").or_else(|| v.get("amount_total")),
                    );
                    ExternalBill {
                        external_id: str_field(&v, &["SupplierInvoice", "id"]).unwrap_or_default(),
                        bill_number: str_field(
                            &v,
                            &["SupplierInvoiceIDByInvcgParty", "SupplierInvoice"],
                        )
                        .unwrap_or_default(),
                        supplier_external_id: str_field(&v, &["InvoicingParty", "Supplier"])
                            .unwrap_or_default(),
                        supplier_name: str_field(&v, &["InvoicingPartyName", "supplier_name"]),
                        issue_date: date_from_val(
                            v.get("DocumentDate").or_else(|| v.get("PostingDate")),
                        ),
                        due_date: v
                            .get("NetPaymentDays")
                            .map(|_| date_from_val(v.get("PostingDate"))),
                        currency_code: str_field(&v, &["DocumentCurrency", "currency_code"])
                            .unwrap_or_else(|| "USD".into()),
                        status: str_field(&v, &["SupplierInvoiceStatus", "status"])
                            .unwrap_or_else(|| "open".into()),
                        total_amount: tot,
                        balance_due: tot,
                        lines: parse_external_lines(&v, &["to_SuplrInvcItemPurOrdRef", "lines"]),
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
            let url = format!(
                "{}/API_JOURNALENTRY_SRV/A_JournalEntry",
                self.resolved_api_base(creds)?
            );
            let (_, resp) = send_json_with_retry(
                &client,
                Method::GET,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "sap-client"),
                None,
            )
            .await?;
            Ok(extract_array(&resp, &["value", "items"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalJournal {
                    external_id: str_field(&v, &["AccountingDocument", "id"]).unwrap_or_default(),
                    entry_date: date_from_val(
                        v.get("PostingDate").or_else(|| v.get("DocumentDate")),
                    ),
                    reference: str_field(&v, &["DocumentReferenceID", "AccountingDocument"]),
                    narration: str_field(&v, &["DocumentHeaderText", "narration"])
                        .unwrap_or_default(),
                    currency_code: str_field(&v, &["CompanyCodeCurrency", "currency_code"])
                        .unwrap_or_else(|| "USD".into()),
                    lines: vec![],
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
            let url = format!(
                "{}/API_GLACCOUNTINCHARTOFACCOUNTS_SRV/A_GLAccountInChartOfAccounts",
                self.resolved_api_base(creds)?
            );
            let s4_type = match payload.account_type.to_ascii_lowercase().as_str() {
                "revenue" | "income" | "other_income" => "P",
                "expense" | "expenses" | "cost_of_goods_sold" | "other_expenses" => "N",
                _ => "X",
            };
            let body = json!({
                "GLAccount": payload.code,
                "GLAccountName": payload.name,
                "GLAccountType": s4_type,
                "GLAccountLongName": payload.description
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "sap-client"),
                Some(&body),
            )
            .await?;
            let unwrapped = resp.get("d").unwrap_or(&resp);
            Ok(ExternalWriteResult {
                external_id: str_field(unwrapped, &["GLAccount", "id"])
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
            let url = format!(
                "{}/API_BILLING_DOCUMENT_SRV/A_BillingDocument",
                self.resolved_api_base(creds)?
            );
            let body = json!({
                "SoldToParty": payload.customer_external_id,
                "PurchaseOrderByCustomer": payload.invoice_number,
                "BillingDocumentDate": payload.issue_date,
                "TransactionCurrency": payload.currency_code,
                "to_Item": payload.lines.iter().map(|l| json!({
                    "BillingDocumentItemText": l.description,
                    "BillingQuantity": l.quantity,
                    "NetAmount": l.quantity * l.unit_price
                })).collect::<Vec<_>>()
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "sap-client"),
                Some(&body),
            )
            .await?;
            let unwrapped = resp.get("d").unwrap_or(&resp);
            Ok(ExternalWriteResult {
                external_id: str_field(unwrapped, &["BillingDocument", "id"]).unwrap_or_default(),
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
            let url = format!(
                "{}/API_SUPPLIERINVOICE_PROCESS_SRV/A_SupplierInvoice",
                self.resolved_api_base(creds)?
            );
            let gross: Decimal = payload
                .lines
                .iter()
                .map(|l| l.quantity * l.unit_price)
                .sum();
            let body = json!({
                "InvoicingParty": payload.supplier_external_id,
                "SupplierInvoiceIDByInvcgParty": payload.bill_number,
                "DocumentDate": payload.issue_date,
                "PostingDate": payload.issue_date,
                "DocumentCurrency": payload.currency_code,
                "InvoiceGrossAmount": gross.to_string(),
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "sap-client"),
                Some(&body),
            )
            .await?;
            let unwrapped = resp.get("d").unwrap_or(&resp);
            Ok(ExternalWriteResult {
                external_id: str_field(unwrapped, &["SupplierInvoice", "id"]).unwrap_or_default(),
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
            let url = format!(
                "{}/API_JOURNALENTRY_SRV/A_JournalEntry",
                self.resolved_api_base(creds)?
            );
            let body = json!({
                "PostingDate": payload.entry_date,
                "DocumentDate": payload.entry_date,
                "DocumentReferenceID": payload.reference,
                "DocumentHeaderText": payload.narration,
                "CompanyCodeCurrency": payload.currency_code,
                "Item": payload.lines.iter().map(|l| json!({
                    "GLAccount": l.account_code_or_id,
                    "DebitAmountInCoCodeCrcy": l.debit_amount.to_string(),
                    "CreditAmountInCoCodeCrcy": l.credit_amount.to_string(),
                    "DocumentItemText": l.description
                })).collect::<Vec<_>>()
            });
            let (_, resp) = send_json_with_retry(
                &client,
                Method::POST,
                &url,
                &format!("Bearer {}", token),
                &sap_headers(creds, "sap-client"),
                Some(&body),
            )
            .await?;
            let unwrapped = resp.get("d").unwrap_or(&resp);
            Ok(ExternalWriteResult {
                external_id: str_field(unwrapped, &["AccountingDocument", "id"])
                    .unwrap_or_default(),
                status: "posted".into(),
                raw: resp,
            })
        })
    }
}

impl_custom_erp_connector!(
    AfasConnector,
    provider_id: "afas",
    aliases: ["afas", "afas_profit", "profit"],
    display: "AFAS Profit (Netherlands / Benelux)",
    auth_type: "token",
    auth_url: "https://profit.afas.nl/app/token",
    tok_url: "https://profit.afas.nl/app/token",
    api_base: "https://12345.rest.afas.online/ProfitRestServices",
    sandbox_base: Some("https://12345.restaccept.afas.online/ProfitRestServices".into()),
    scopes: ["connectors.read", "connectors.write"],
    req_headers: [],
    notes: "AFAS Profit GetConnector / UpdateConnector REST API (`/connectors/Profit_Accounts`, `Profit_Debtors`, `Profit_Creditors`, `Profit_SalesInvoices`, `Profit_PurchaseInvoices`).",
    accounts_path: "/connectors/Profit_Accounts",
    customers_path: "/connectors/Profit_Debtors",
    suppliers_path: "/connectors/Profit_Creditors",
    invoices_path: "/connectors/Profit_SalesInvoices",
    bills_path: "/connectors/Profit_PurchaseInvoices",
    journals_path: "/connectors/Profit_Journals",
    array_keys: ["rows", "results", "data"],
    afas_mode: true
);

impl_custom_erp_connector!(
    NetSuiteConnector,
    provider_id: "netsuite",
    aliases: ["netsuite", "oracle_netsuite", "netsuite_erp"],
    display: "Oracle NetSuite SuiteTalk",
    auth_type: "oauth2",
    auth_url: "https://system.netsuite.com/app/login/oauth2/authorize.nl",
    tok_url: "https://accountid.suitetalk.api.netsuite.com/services/rest/auth/oauth2/v1/token",
    api_base: "https://accountid.suitetalk.api.netsuite.com/services/rest/record/v1",
    sandbox_base: None,
    scopes: ["rest_webservices"],
    req_headers: [],
    notes: "Oracle NetSuite SuiteTalk REST Record API v1 (`/account`, `/customer`, `/vendor`, `/invoice`, `/vendorBill`, `/journalEntry`).",
    accounts_path: "/account",
    customers_path: "/customer",
    suppliers_path: "/vendor",
    invoices_path: "/invoice",
    bills_path: "/vendorBill",
    journals_path: "/journalEntry",
    array_keys: ["items", "records"],
    afas_mode: false
);

impl_custom_erp_connector!(
    MyobConnector,
    provider_id: "myob",
    aliases: ["myob", "myob_business", "myob_accountright"],
    display: "MYOB Business / AccountRight",
    auth_type: "oauth2",
    auth_url: "https://secure.myob.com/oauth2/account/authorize",
    tok_url: "https://secure.myob.com/oauth2/v1/authorize",
    api_base: "https://api.myob.com/accountright",
    sandbox_base: None,
    scopes: ["CompanyFile"],
    req_headers: ["x-myobapi-key"],
    notes: "MYOB Business / AccountRight Live REST API v2 (`/GeneralLedger/Account`, `/Contact/Customer`, `/Contact/Supplier`, `/Sale/Invoice`, `/Purchase/Bill`).",
    accounts_path: "/GeneralLedger/Account",
    customers_path: "/Contact/Customer",
    suppliers_path: "/Contact/Supplier",
    invoices_path: "/Sale/Invoice",
    bills_path: "/Purchase/Bill",
    journals_path: "/GeneralLedger/JournalTransaction",
    array_keys: ["Items", "items"],
    afas_mode: false
);

impl_custom_erp_connector!(
    FreeAgentConnector,
    provider_id: "freeagent",
    aliases: ["freeagent", "free_agent"],
    display: "FreeAgent (UK / MTD)",
    auth_type: "oauth2",
    auth_url: "https://api.freeagent.com/v2/approve_app",
    tok_url: "https://api.freeagent.com/v2/token_endpoint",
    api_base: "https://api.freeagent.com/v2",
    sandbox_base: Some("https://api.sandbox.freeagent.com/v2".into()),
    scopes: ["full_access"],
    req_headers: [],
    notes: "FreeAgent UK Accounting API v2 (`/categories`, `/contacts`, `/invoices`, `/bills`, `/journal_sets`). Supports FreeAgent Sandbox.",
    accounts_path: "/categories",
    customers_path: "/contacts?view=clients",
    suppliers_path: "/contacts?view=suppliers",
    invoices_path: "/invoices",
    bills_path: "/bills",
    journals_path: "/journal_sets",
    array_keys: ["categories", "contacts", "invoices", "bills", "journal_sets", "normal_categories"],
    afas_mode: false
);

// =============================================================================
// 16. TallyPrime / Tally ERP XML & JSON Bridge Connector
// =============================================================================

pub struct TallyPrimeConnector;

impl TallyPrimeConnector {
    async fn fetch_tally(
        &self,
        creds: &ResolvedCredentials,
        report_name: &str,
        xml_export_request: &str,
    ) -> Result<Value, AppError> {
        let base = self.resolved_api_base(creds)?;
        let token = creds
            .access_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let mut hdrs = vec![
            (
                "Accept".to_string(),
                "application/json, text/xml".to_string(),
            ),
            ("Content-Type".to_string(), "application/xml".to_string()),
        ];
        if let Some(tok) = token {
            hdrs.push(("Authorization".to_string(), format!("Bearer {}", tok)));
        }
        for (k, v) in rest_headers(creds) {
            hdrs.push((k, v));
        }

        // Support explicit REST/JSON bridge paths (/tally-bridge/{report}) or direct Tally XML HTTP server
        let url = if base.contains("tally-bridge") {
            format!("{}/{}", base, report_name)
        } else {
            base.clone()
        };

        let resp = send_request(
            Method::POST,
            &url,
            hdrs,
            Some(xml_export_request.as_bytes().to_vec()),
            Duration::from_secs(30),
        )
        .await?;

        if resp.status >= 400 {
            let txt = String::from_utf8_lossy(&resp.body);
            return Err(AppError::Validation(format!(
                "TallyPrime HTTP gateway returned HTTP {}: {}",
                resp.status, txt
            )));
        }

        let body_txt = String::from_utf8_lossy(&resp.body);
        if let Ok(json_val) = serde_json::from_str::<Value>(&body_txt) {
            return Ok(json_val);
        }

        // Parse lightweight Tally XML tags (<LEDGER NAME="..."> or <VOUCHER>) into normalized JSON
        Ok(parse_tally_xml_to_json(&body_txt))
    }
}

fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = block.find(&open)? + open.len();
    let end = block[start..].find(&close)? + start;
    Some(block[start..end].trim().to_string())
}

fn parse_tally_xml_to_json(xml: &str) -> Value {
    let mut ledgers = Vec::new();
    let mut rest = xml;
    while let Some(pos) = rest.find("<LEDGER ") {
        let after = &rest[pos..];
        let name = after
            .split("NAME=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .map(ToString::to_string);
        if let Some(end) = after.find("</LEDGER>") {
            let chunk = &after[..end];
            ledgers.push(json!({
                "id": name.clone().unwrap_or_default(),
                "name": name.unwrap_or_else(|| "Tally Ledger".into()),
                "parent": extract_xml_tag(chunk, "PARENT").unwrap_or_default(),
                "gstin": extract_xml_tag(chunk, "PARTYGSTIN"),
                "email": extract_xml_tag(chunk, "EMAIL"),
            }));
            rest = &after[end + 9..];
        } else {
            break;
        }
    }

    let mut vouchers = Vec::new();
    let mut vrest = xml;
    while let Some(pos) = vrest.find("<VOUCHER ") {
        let after = &vrest[pos..];
        if let Some(end) = after.find("</VOUCHER>") {
            let chunk = &after[..end];
            vouchers.push(json!({
                "id": extract_xml_tag(chunk, "GUID").or_else(|| extract_xml_tag(chunk, "VOUCHERNUMBER")).unwrap_or_default(),
                "number": extract_xml_tag(chunk, "VOUCHERNUMBER").unwrap_or_default(),
                "voucher_type": extract_xml_tag(chunk, "VOUCHERTYPENAME").unwrap_or_default(),
                "date": extract_xml_tag(chunk, "DATE").unwrap_or_default(),
                "party": extract_xml_tag(chunk, "PARTYLEDGERNAME").unwrap_or_default(),
                "narration": extract_xml_tag(chunk, "NARRATION").unwrap_or_default(),
                "amount": extract_xml_tag(chunk, "AMOUNT").unwrap_or_else(|| "0".into()),
            }));
            vrest = &after[end + 10..];
        } else {
            break;
        }
    }

    json!({ "ledgers": ledgers, "vouchers": vouchers })
}

impl AccountingConnector for TallyPrimeConnector {
    fn metadata(&self) -> ProviderCatalogEntry {
        ProviderCatalogEntry {
            provider: "tally_prime".into(),
            aliases: vec!["tally".into(), "tally_erp".into(), "tallyprime".into()],
            display_name: "TallyPrime / Tally ERP".into(),
            auth_type: "xml_gateway".into(),
            authorize_url: "http://localhost:9000".into(),
            token_url: "http://localhost:9000".into(),
            default_api_base: "http://localhost:9000".into(),
            sandbox_api_base: None,
            default_scopes: vec!["tally.export".into(), "tally.import".into()],
            required_headers: vec![],
            supported_entities: vec![
                "accounts",
                "customers",
                "suppliers",
                "invoices",
                "bills",
                "journals",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            supports_read: true,
            supports_write: true,
            documentation_notes: "TallyPrime HTTP XML Server (port 9000) & JSON Gateway for Indian & APAC SMB Ledgers, Sundry Debtors/Creditors, and Sales/Purchase/Journal Vouchers.".into(),
        }
    }

    fn test_connection<'a>(
        &'a self,
        creds: &'a ResolvedCredentials,
    ) -> BoxFuture<'a, Result<ConnectionHealth, AppError>> {
        Box::pin(async move {
            let accs = self.list_accounts(creds, 5).await?;
            Ok(ConnectionHealth {
                provider: "tally_prime".into(),
                connected: true,
                reachable: true,
                status_code: 200,
                external_realm_id: creds.external_realm_id.clone(),
                sample_account_count: accs.len(),
                message: format!(
                    "Connected to TallyPrime gateway; {} ledger(s) discovered.",
                    accs.len()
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
            let company = creds.external_realm_id.as_deref().unwrap_or("");
            let xml = format!(
                "<ENVELOPE><HEADER><TALLYREQUEST>Export Data</TALLYREQUEST></HEADER><BODY><EXPORTDATA><REQUESTDESC><REPORTNAME>List of Accounts</REPORTNAME><STATICVARIABLES><SVCURRENTCOMPANY>{}</SVCURRENTCOMPANY></STATICVARIABLES></REQUESTDESC></EXPORTDATA></BODY></ENVELOPE>",
                company
            );
            let resp = self.fetch_tally(creds, "accounts", &xml).await?;
            Ok(extract_array(&resp, &["ledgers", "accounts"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalAccount {
                    external_id: str_field(&v, &["id", "guid", "name"]).unwrap_or_default(),
                    code: str_field(&v, &["code", "alias", "name"]).unwrap_or_default(),
                    name: str_field(&v, &["name"]).unwrap_or_else(|| "Tally Ledger".into()),
                    account_type: str_field(&v, &["account_type", "parent"])
                        .unwrap_or_else(|| "asset".into())
                        .to_ascii_lowercase(),
                    currency_code: Some("INR".into()),
                    active: true,
                    description: str_field(&v, &["parent"]),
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
            let xml = "<ENVELOPE><HEADER><TALLYREQUEST>Export Data</TALLYREQUEST></HEADER><BODY><EXPORTDATA><REQUESTDESC><REPORTNAME>Sundry Debtors</REPORTNAME></REQUESTDESC></EXPORTDATA></BODY></ENVELOPE>";
            let resp = self.fetch_tally(creds, "customers", xml).await?;
            Ok(extract_array(&resp, &["customers", "ledgers"])
                .into_iter()
                .filter(|v| {
                    v.get("parent")
                        .and_then(|p| p.as_str())
                        .map(|p| {
                            p.to_ascii_lowercase().contains("debtor")
                                || resp.get("customers").is_some()
                        })
                        .unwrap_or(true)
                })
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["id", "name"]).unwrap_or_default(),
                    party_type: "customer".into(),
                    name: str_field(&v, &["name"]).unwrap_or_else(|| "Sundry Debtor".into()),
                    email: str_field(&v, &["email"]),
                    tax_id: str_field(&v, &["gstin", "tax_id"]),
                    currency_code: Some("INR".into()),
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
            let xml = "<ENVELOPE><HEADER><TALLYREQUEST>Export Data</TALLYREQUEST></HEADER><BODY><EXPORTDATA><REQUESTDESC><REPORTNAME>Sundry Creditors</REPORTNAME></REQUESTDESC></EXPORTDATA></BODY></ENVELOPE>";
            let resp = self.fetch_tally(creds, "suppliers", xml).await?;
            Ok(extract_array(&resp, &["suppliers", "ledgers"])
                .into_iter()
                .filter(|v| {
                    v.get("parent")
                        .and_then(|p| p.as_str())
                        .map(|p| {
                            p.to_ascii_lowercase().contains("creditor")
                                || resp.get("suppliers").is_some()
                        })
                        .unwrap_or(true)
                })
                .take(limit)
                .map(|v| ExternalParty {
                    external_id: str_field(&v, &["id", "name"]).unwrap_or_default(),
                    party_type: "supplier".into(),
                    name: str_field(&v, &["name"]).unwrap_or_else(|| "Sundry Creditor".into()),
                    email: str_field(&v, &["email"]),
                    tax_id: str_field(&v, &["gstin", "tax_id"]),
                    currency_code: Some("INR".into()),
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
            let xml = "<ENVELOPE><HEADER><TALLYREQUEST>Export Data</TALLYREQUEST></HEADER><BODY><EXPORTDATA><REQUESTDESC><REPORTNAME>Sales Register</REPORTNAME></REQUESTDESC></EXPORTDATA></BODY></ENVELOPE>";
            let resp = self.fetch_tally(creds, "invoices", xml).await?;
            Ok(extract_array(&resp, &["invoices", "vouchers"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalInvoice {
                    external_id: str_field(&v, &["id", "number"]).unwrap_or_default(),
                    invoice_number: str_field(&v, &["invoice_number", "number"])
                        .unwrap_or_default(),
                    customer_external_id: str_field(&v, &["customer_external_id", "party"])
                        .unwrap_or_default(),
                    customer_name: str_field(&v, &["customer_name", "party"]),
                    issue_date: date_from_val(v.get("date").or_else(|| v.get("issue_date"))),
                    due_date: None,
                    currency_code: str_field(&v, &["currency_code"])
                        .unwrap_or_else(|| "INR".into()),
                    status: str_field(&v, &["status"]).unwrap_or_else(|| "posted".into()),
                    total_amount: dec_from_val(v.get("total_amount").or_else(|| v.get("amount")))
                        .abs(),
                    balance_due: dec_from_val(v.get("balance_due").or_else(|| v.get("amount")))
                        .abs(),
                    lines: parse_external_lines(&v, &["lines"]),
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
            let xml = "<ENVELOPE><HEADER><TALLYREQUEST>Export Data</TALLYREQUEST></HEADER><BODY><EXPORTDATA><REQUESTDESC><REPORTNAME>Purchase Register</REPORTNAME></REQUESTDESC></EXPORTDATA></BODY></ENVELOPE>";
            let resp = self.fetch_tally(creds, "bills", xml).await?;
            Ok(extract_array(&resp, &["bills", "vouchers"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalBill {
                    external_id: str_field(&v, &["id", "number"]).unwrap_or_default(),
                    bill_number: str_field(&v, &["bill_number", "number"]).unwrap_or_default(),
                    supplier_external_id: str_field(&v, &["supplier_external_id", "party"])
                        .unwrap_or_default(),
                    supplier_name: str_field(&v, &["supplier_name", "party"]),
                    issue_date: date_from_val(v.get("date").or_else(|| v.get("issue_date"))),
                    due_date: None,
                    currency_code: str_field(&v, &["currency_code"])
                        .unwrap_or_else(|| "INR".into()),
                    status: str_field(&v, &["status"]).unwrap_or_else(|| "posted".into()),
                    total_amount: dec_from_val(v.get("total_amount").or_else(|| v.get("amount")))
                        .abs(),
                    balance_due: dec_from_val(v.get("balance_due").or_else(|| v.get("amount")))
                        .abs(),
                    lines: parse_external_lines(&v, &["lines"]),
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
            let xml = "<ENVELOPE><HEADER><TALLYREQUEST>Export Data</TALLYREQUEST></HEADER><BODY><EXPORTDATA><REQUESTDESC><REPORTNAME>Day Book</REPORTNAME></REQUESTDESC></EXPORTDATA></BODY></ENVELOPE>";
            let resp = self.fetch_tally(creds, "journals", xml).await?;
            Ok(extract_array(&resp, &["journals", "vouchers"])
                .into_iter()
                .take(limit)
                .map(|v| ExternalJournal {
                    external_id: str_field(&v, &["id", "number"]).unwrap_or_default(),
                    entry_date: date_from_val(v.get("date")),
                    reference: str_field(&v, &["number", "reference"]),
                    narration: str_field(&v, &["narration"]).unwrap_or_default(),
                    currency_code: "INR".into(),
                    lines: vec![],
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
            let xml = format!(
                "<ENVELOPE><HEADER><TALLYREQUEST>Import Data</TALLYREQUEST></HEADER><BODY><IMPORTDATA><REQUESTDATA><TALLYMESSAGE><LEDGER NAME=\"{}\" ACTION=\"Create\"><NAME>{}</NAME><PARENT>{}</PARENT></LEDGER></TALLYMESSAGE></REQUESTDATA></IMPORTDATA></BODY></ENVELOPE>",
                payload.name, payload.name, payload.account_type
            );
            let resp = self.fetch_tally(creds, "accounts", &xml).await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id", "external_id"])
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
            let xml = format!(
                "<ENVELOPE><HEADER><TALLYREQUEST>Import Data</TALLYREQUEST></HEADER><BODY><IMPORTDATA><REQUESTDATA><TALLYMESSAGE><VOUCHER VCHTYPE=\"Sales\" ACTION=\"Create\"><DATE>{}</DATE><PARTYLEDGERNAME>{}</PARTYLEDGERNAME></VOUCHER></TALLYMESSAGE></REQUESTDATA></IMPORTDATA></BODY></ENVELOPE>",
                payload.issue_date.format("%Y%m%d"),
                payload.customer_external_id
            );
            let resp = self.fetch_tally(creds, "invoices", &xml).await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id", "external_id"])
                    .unwrap_or_else(|| "tally-sales-voucher".into()),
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
            let xml = format!(
                "<ENVELOPE><HEADER><TALLYREQUEST>Import Data</TALLYREQUEST></HEADER><BODY><IMPORTDATA><REQUESTDATA><TALLYMESSAGE><VOUCHER VCHTYPE=\"Purchase\" ACTION=\"Create\"><DATE>{}</DATE><PARTYLEDGERNAME>{}</PARTYLEDGERNAME></VOUCHER></TALLYMESSAGE></REQUESTDATA></IMPORTDATA></BODY></ENVELOPE>",
                payload.issue_date.format("%Y%m%d"),
                payload.supplier_external_id
            );
            let resp = self.fetch_tally(creds, "bills", &xml).await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id", "external_id"])
                    .unwrap_or_else(|| "tally-purchase-voucher".into()),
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
            let xml = format!(
                "<ENVELOPE><HEADER><TALLYREQUEST>Import Data</TALLYREQUEST></HEADER><BODY><IMPORTDATA><REQUESTDATA><TALLYMESSAGE><VOUCHER VCHTYPE=\"Journal\" ACTION=\"Create\"><DATE>{}</DATE><NARRATION>{}</NARRATION></VOUCHER></TALLYMESSAGE></REQUESTDATA></IMPORTDATA></BODY></ENVELOPE>",
                payload.entry_date.format("%Y%m%d"),
                payload.narration
            );
            let resp = self.fetch_tally(creds, "journals", &xml).await?;
            Ok(ExternalWriteResult {
                external_id: str_field(&resp, &["id", "external_id"])
                    .unwrap_or_else(|| "tally-journal-voucher".into()),
                status: "posted".into(),
                raw: resp,
            })
        })
    }
}
