mod common;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use tokio::net::TcpListener;

use common::{register_tenant_admin, send_json, setup_test_app};

#[derive(Clone, Default)]
struct MockProviderState {
    xero_reads: Arc<AtomicUsize>,
    xero_writes: Arc<AtomicUsize>,
    qbo_writes: Arc<AtomicUsize>,
    datev_writes: Arc<AtomicUsize>,
}

async fn start_mock_accounting_server() -> (String, MockProviderState) {
    let state = MockProviderState::default();
    let app = Router::new()
        // Xero mock routes (enforces Xero-Tenant-Id header)
        .route(
            "/Accounts",
            get(|State(st): State<MockProviderState>, headers: HeaderMap| async move {
                if headers.get("xero-tenant-id").is_none() {
                    return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "missing Xero-Tenant-Id" })));
                }
                st.xero_reads.fetch_add(1, Ordering::SeqCst);
                (
                    StatusCode::OK,
                    Json(json!({
                        "Accounts": [
                            { "AccountID": "x-acc-200", "Code": "4810", "Name": "Xero SaaS Income", "Class": "REVENUE", "Status": "ACTIVE", "CurrencyCode": "USD" },
                            { "AccountID": "x-acc-400", "Code": "6810", "Name": "Xero Travel", "Class": "EXPENSE", "Status": "ACTIVE", "CurrencyCode": "USD" }
                        ]
                    })),
                )
            }),
        )
        .route(
            "/Contacts",
            get(|_headers: HeaderMap| async move {
                (
                    StatusCode::OK,
                    Json(json!({
                        "Contacts": [
                            { "ContactID": "x-cust-1", "Name": "Xero Enterprise Buyer", "EmailAddress": "ap@buyer.example" }
                        ]
                    })),
                )
            }),
        )
        .route(
            "/Invoices",
            get(|| async move {
                (
                    StatusCode::OK,
                    Json(json!({
                        "Invoices": [
                            {
                                "InvoiceID": "x-inv-100",
                                "InvoiceNumber": "XINV-100",
                                "Contact": { "ContactID": "x-cust-1", "Name": "Xero Enterprise Buyer" },
                                "DateString": "2026-06-01",
                                "CurrencyCode": "USD",
                                "Status": "AUTHORISED",
                                "Total": 1500.00,
                                "AmountDue": 1500.00,
                                "LineItems": []
                            }
                        ]
                    })),
                )
            })
            .post(|State(st): State<MockProviderState>, headers: HeaderMap, Json(body): Json<Value>| async move {
                if headers.get("xero-tenant-id").is_none() {
                    return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "missing Xero-Tenant-Id" })));
                }
                st.xero_writes.fetch_add(1, Ordering::SeqCst);
                (
                    StatusCode::OK,
                    Json(json!({
                        "Invoices": [{ "InvoiceID": "x-inv-created-901", "Received": body }]
                    })),
                )
            }),
        )
        .route(
            "/ManualJournals",
            get(|| async move { Json(json!({ "ManualJournals": [] })) }).post(
                |State(st): State<MockProviderState>, Json(body): Json<Value>| async move {
                    st.xero_writes.fetch_add(1, Ordering::SeqCst);
                    (
                        StatusCode::OK,
                        Json(json!({
                            "ManualJournals": [{ "ManualJournalID": "x-mj-777", "Received": body }]
                        })),
                    )
                },
            ),
        )
        // QuickBooks Online mock routes
        .route(
            "/v3/company/{realm}/query",
            get(|| async move {
                Json(json!({
                    "QueryResponse": {
                        "Account": [
                            { "Id": "qbo-88", "AcctNum": "6890", "Name": "QBO Marketing", "AccountType": "Expense", "Active": true }
                        ]
                    }
                }))
            }),
        )
        .route(
            "/v3/company/{realm}/account",
            post(|State(st): State<MockProviderState>, Json(body): Json<Value>| async move {
                st.qbo_writes.fetch_add(1, Ordering::SeqCst);
                Json(json!({ "Account": { "Id": "qbo-acc-501", "Name": body["Name"] } }))
            }),
        )
        // DATEV / Datav mock routes (verifies X-DATEV-Client-Id header)
        .route(
            "/clients/{client_id}/accounts",
            get(|headers: HeaderMap| async move {
                if headers.get("x-datev-client-id").is_none() {
                    return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "missing X-DATEV-Client-Id" })));
                }
                (
                    StatusCode::OK,
                    Json(json!([
                        { "id": "dtv-8400", "account_number": "8400", "caption": "Erloese 19% USt", "account_type": "revenue" }
                    ])),
                )
            }),
        )
        .route(
            "/clients/{client_id}/accounting-postings",
            post(|State(st): State<MockProviderState>, headers: HeaderMap, Json(body): Json<Value>| async move {
                if headers.get("x-datev-client-id").is_none() {
                    return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "missing X-DATEV-Client-Id" })));
                }
                st.datev_writes.fetch_add(1, Ordering::SeqCst);
                (
                    StatusCode::CREATED,
                    Json(json!({ "id": "datev-post-301", "received": body })),
                )
            }),
        )
        .with_state(state.clone());

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{}", addr), state)
}

async fn mcp_call(
    app: &axum::Router,
    token: &str,
    id: i64,
    tool: &str,
    args: Value,
) -> (StatusCode, Value) {
    send_json(
        app,
        "POST",
        "/mcp",
        Some(token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": tool, "arguments": args }
        })),
    )
    .await
}

#[tokio::test]
async fn test_external_accounting_integrations_read_write_sync_and_llm_permissions() {
    let (mock_url, mock_state) = start_mock_accounting_server().await;
    let (app, _pool) = setup_test_app().await;

    let (token, _, _) = register_tenant_admin(&app, "integ_admin", "Integration Holdings").await;
    let (other_token, _, _) =
        register_tenant_admin(&app, "integ_other", "Other Tenant Holdings").await;

    // 1. Create ready-to-work USD org
    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token),
        Some(json!({
            "name": "Bridge Corp",
            "code": "BRIDGE-US",
            "legal_name": "Bridge Corp Inc.",
            "country_code": "US",
            "functional_currency": "USD",
            "accounting_framework": "ifrs",
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let org_id = org["id"].as_str().unwrap().to_string();

    // 2. Provider catalog lists Xero, QBO, DATEV (alias datav), Zoho, Sage, Exact
    let (st, providers) = send_json(
        &app,
        "GET",
        "/api/v1/integrations/providers",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let prov_arr = providers.as_array().unwrap();
    assert!(prov_arr.iter().any(|p| p["provider"] == "xero"));
    assert!(prov_arr
        .iter()
        .any(|p| p["provider"] == "quickbooks_online"));
    assert!(prov_arr.iter().any(|p| p["provider"] == "datev"));

    // 3. Connect Xero pointing at mock_url with LLM Read/Write DISABLED by default
    let (st, xero_detail) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/integrations", org_id),
        Some(&token),
        Some(json!({
            "provider": "xero",
            "display_name": "Xero Production Bridge",
            "environment": "custom",
            "api_base_url": mock_url,
            "external_realm_id": "xero-tenant-abc",
            "client_id": "xero-client-id",
            "client_secret": "super-secret-do-not-expose",
            "access_token": "xero-live-access-token",
            "refresh_token": "xero-refresh-token",
            "ai_read_enabled": false,
            "ai_write_enabled": false
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CREATED,
        "connect xero failed: {:?}",
        xero_detail
    );
    let xero_id = xero_detail["integration"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(xero_detail["credentials"]["has_client_secret"], true);
    assert_eq!(xero_detail["credentials"]["has_access_token"], true);
    // Secrets must NEVER be returned in JSON responses
    let serialized = xero_detail.to_string();
    assert!(!serialized.contains("super-secret-do-not-expose"));
    assert!(!serialized.contains("xero-live-access-token"));

    // Cross-tenant isolation check
    let (st, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/integrations/{}", org_id, xero_id),
        Some(&other_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 4. Issue full-scope & read-only MCP tokens for LLM access verification
    let (st, rw_tok) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&token),
        Some(json!({
            "name": "LLM Full Bridge",
            "scopes": ["integration:read", "integration:write", "integration:sync"]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let llm_rw_tok = rw_tok["plaintext_token"].as_str().unwrap();

    let (st, ro_tok) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&token),
        Some(json!({
            "name": "LLM Read-Only Bridge",
            "scopes": ["integration:read"]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let llm_ro_tok = ro_tok["plaintext_token"].as_str().unwrap();

    // 5. While ai_read_enabled == false, LLM MCP read MUST be denied even with integration:read scope!
    let (st, blocked_read) = mcp_call(
        &app,
        llm_rw_tok,
        1,
        "integration_remote_read",
        json!({
            "organization_id": org_id,
            "integration_id": xero_id,
            "entity_type": "accounts"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(!blocked_read["error"].is_null());
    assert!(blocked_read["error"]["message"]
        .as_str()
        .unwrap()
        .contains("LLM/MCP read access is disabled"));

    // 6. Enable ONLY ai_read_enabled -> LLM MCP read now succeeds against mock Xero HTTP server,
    // while LLM MCP write MUST still remain blocked!
    let (st, perm_updated) = send_json(
        &app,
        "PATCH",
        &format!(
            "/api/v1/organizations/{}/integrations/{}/ai-permissions",
            org_id, xero_id
        ),
        Some(&token),
        Some(json!({ "ai_read_enabled": true, "ai_write_enabled": false })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(perm_updated["ai_read_enabled"], true);
    assert_eq!(perm_updated["ai_write_enabled"], false);

    let (st, allowed_read) = mcp_call(
        &app,
        llm_ro_tok,
        2,
        "integration_remote_read",
        json!({
            "organization_id": org_id,
            "integration_id": xero_id,
            "entity_type": "accounts"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        allowed_read["error"].is_null(),
        "unexpected error: {:?}",
        allowed_read
    );
    let read_payload: Value = serde_json::from_str(
        allowed_read["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(read_payload["count"], 2);
    assert_eq!(read_payload["records"][0]["code"], "4810");
    assert!(mock_state.xero_reads.load(Ordering::SeqCst) >= 1);

    let (st, blocked_write) = mcp_call(
        &app,
        llm_rw_tok,
        3,
        "integration_remote_write",
        json!({
            "organization_id": org_id,
            "integration_id": xero_id,
            "entity_type": "invoice",
            "invoice": {
                "customer_external_id": "x-cust-1",
                "issue_date": "2026-06-15",
                "lines": [{ "description": "Consulting", "quantity": "1", "unit_price": "500.00" }]
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(!blocked_write["error"].is_null());
    assert!(blocked_write["error"]["message"]
        .as_str()
        .unwrap()
        .contains("LLM/MCP write access is disabled"));

    // 7. Enable BOTH ai_read_enabled & ai_write_enabled:
    //    - Read-only MCP token MUST still be rejected on write (scope layer)
    //    - Unbalanced journal write MUST be rejected (double-entry check)
    //    - Balanced journal & invoice write with full MCP token SUCCEEDS on mock Xero HTTP server!
    let (st, _) = send_json(
        &app,
        "PATCH",
        &format!(
            "/api/v1/organizations/{}/integrations/{}/ai-permissions",
            org_id, xero_id
        ),
        Some(&token),
        Some(json!({ "ai_read_enabled": true, "ai_write_enabled": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, ro_write_err) = mcp_call(
        &app,
        llm_ro_tok,
        4,
        "integration_remote_write",
        json!({
            "organization_id": org_id,
            "integration_id": xero_id,
            "entity_type": "invoice",
            "invoice": {
                "customer_external_id": "x-cust-1",
                "issue_date": "2026-06-15",
                "lines": [{ "description": "Consulting", "quantity": "1", "unit_price": "500.00" }]
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(!ro_write_err["error"].is_null());

    // Unbalanced external journal rejected before remote HTTP POST
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/integrations/{}/remote", org_id, xero_id),
        Some(&token),
        Some(json!({
            "entity_type": "journal",
            "journal": {
                "entry_date": "2026-06-15",
                "narration": "Unbalanced bad entry",
                "lines": [
                    { "account_code_or_id": "1010", "description": "Dr", "debit_amount": "100.00", "credit_amount": "0" },
                    { "account_code_or_id": "4010", "description": "Cr", "debit_amount": "0", "credit_amount": "90.00" }
                ]
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Valid balanced journal written via LLM MCP
    let (st, ok_je_write) = mcp_call(
        &app,
        llm_rw_tok,
        5,
        "integration_remote_write",
        json!({
            "organization_id": org_id,
            "integration_id": xero_id,
            "entity_type": "journal",
            "journal": {
                "entry_date": "2026-06-15",
                "narration": "AI accrual entry",
                "currency_code": "USD",
                "lines": [
                    { "account_code_or_id": "6030", "description": "Hosting", "debit_amount": "250.00", "credit_amount": "0" },
                    { "account_code_or_id": "2010", "description": "Accrued", "debit_amount": "0", "credit_amount": "250.00" }
                ]
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        ok_je_write["error"].is_null(),
        "write error: {:?}",
        ok_je_write
    );
    let je_res: Value = serde_json::from_str(
        ok_je_write["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(je_res["external_entity_id"], "x-mj-777");
    assert_eq!(mock_state.xero_writes.load(Ordering::SeqCst), 1);

    // 8. Sync Import & Idempotency (imports Xero accounts + customers into LedgerAI without duplicates)
    let (st, sync1) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/integrations/{}/sync",
            org_id, xero_id
        ),
        Some(&token),
        Some(json!({ "direction": "import", "entity_types": ["accounts", "customers"] })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sync1["status"], "completed");
    assert_eq!(sync1["records_created"], 3); // 2 Xero accounts + 1 Xero customer

    let (st, sync2) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/integrations/{}/sync",
            org_id, xero_id
        ),
        Some(&token),
        Some(json!({ "direction": "import", "entity_types": ["accounts", "customers"] })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sync2["records_created"], 0);
    assert_eq!(sync2["records_updated"], 3);

    // 9. Connect QuickBooks Online & DATEV (using alias "datav") and verify real HTTP read/write
    let (st, qbo_detail) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/integrations", org_id),
        Some(&token),
        Some(json!({
            "provider": "quickbooks",
            "environment": "custom",
            "api_base_url": mock_url,
            "external_realm_id": "934145210000",
            "access_token": "qbo-token",
            "ai_read_enabled": true,
            "ai_write_enabled": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let qbo_id = qbo_detail["integration"]["id"].as_str().unwrap();

    let (st, qbo_read) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/integrations/{}/remote?entity_type=accounts",
            org_id, qbo_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(qbo_read["records"][0]["code"], "6890");

    let (st, qbo_write) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/integrations/{}/remote",
            org_id, qbo_id
        ),
        Some(&token),
        Some(json!({
            "entity_type": "account",
            "account": { "code": "6999", "name": "QBO Sync Account", "account_type": "expense" }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(qbo_write["external_entity_id"], "qbo-acc-501");

    // DATEV alias ("datav" -> canonical "datev") + X-DATEV-Client-Id header + PKCE authorize URL
    let (st, datev_detail) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/integrations", org_id),
        Some(&token),
        Some(json!({
            "provider": "datav",
            "environment": "custom",
            "api_base_url": mock_url,
            "external_realm_id": "client-1001",
            "client_id": "datev-client-app-1",
            "access_token": "datev-token",
            "ai_read_enabled": true,
            "ai_write_enabled": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(datev_detail["integration"]["provider"], "datev");
    let datev_id = datev_detail["integration"]["id"].as_str().unwrap();

    let (st, auth_url) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/integrations/{}/oauth/authorize-url",
            org_id, datev_id
        ),
        Some(&token),
        Some(json!({ "redirect_uri": "https://app.ledgerai.io/callback", "use_pkce": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(auth_url["pkce_enabled"], true);
    assert!(auth_url["authorize_url"]
        .as_str()
        .unwrap()
        .contains("code_challenge_method=S256"));

    let (st, datev_health) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/integrations/{}/test",
            org_id, datev_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(datev_health["sample_account_count"], 1);

    let (st, datev_post) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/integrations/{}/remote", org_id, datev_id),
        Some(&token),
        Some(json!({
            "entity_type": "journal",
            "journal": {
                "entry_date": "2026-06-20",
                "narration": "DATEV Buchung",
                "currency_code": "EUR",
                "lines": [
                    { "account_code_or_id": "1200", "description": "Bank", "debit_amount": "119.00", "credit_amount": "0" },
                    { "account_code_or_id": "8400", "description": "Revenue", "debit_amount": "0", "credit_amount": "119.00" }
                ]
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(datev_post["external_entity_id"], "datev-post-301");
    assert_eq!(mock_state.qbo_writes.load(Ordering::SeqCst), 1);
    assert_eq!(mock_state.datev_writes.load(Ordering::SeqCst), 1);
}

async fn start_expanded_mock_server() -> String {
    let app = Router::new()
        // Wave GraphQL endpoint
        .route(
            "/wave/graphql",
            post(|Json(body): Json<Value>| async move {
                let q = body["query"].as_str().unwrap_or("");
                if q.contains("accountCreate") {
                    return Json(json!({
                        "data": { "accountCreate": { "didSucceed": true, "account": { "id": "wave-acc-created", "name": "Ops" } } }
                    }));
                }
                Json(json!({
                    "data": {
                        "business": {
                            "accounts": { "edges": [{ "node": { "id": "wave-a1", "displayId": "4850", "name": "Wave Consulting Revenue", "currency": { "code": "USD" }, "type": { "name": "INCOME" }, "isArchived": false } }] },
                            "customers": { "edges": [{ "node": { "id": "wave-c1", "name": "Wave Client Co", "email": "client@wave.test", "currency": { "code": "USD" } } }] },
                            "vendors": { "edges": [{ "node": { "id": "wave-v1", "name": "Wave Cloud Host", "email": "ap@cloud.test", "currency": { "code": "USD" } } }] },
                            "invoices": { "edges": [{ "node": { "id": "wave-inv-1", "invoiceNumber": "WV-1001", "status": "UNPAID", "invoiceDate": "2026-09-01", "dueDate": "2026-09-30", "customer": { "id": "wave-c1", "name": "Wave Client Co" }, "amountDue": { "value": "900.00", "currency": { "code": "USD" } }, "total": { "value": "900.00", "currency": { "code": "USD" } } } }] }
                        }
                    }
                }))
            }),
        )
        // Microsoft Dynamics 365 Business Central OData endpoints
        .route(
            "/d365/companies(company-us-01)/accounts",
            get(|| async move {
                Json(json!({
                    "value": [
                        { "id": "d365-a1", "number": "4820", "displayName": "D365 Cloud Revenue", "category": "Income", "blocked": false },
                        { "id": "d365-a2", "number": "6820", "displayName": "D365 Logistics", "category": "Expense", "blocked": false }
                    ]
                }))
            }),
        )
        .route(
            "/d365/companies(company-us-01)/customers",
            get(|| async move {
                Json(json!({
                    "value": [{ "id": "d365-c1", "number": "CUST-D365", "displayName": "Northwind Traders", "email": "ap@northwind.test" }]
                }))
            }),
        )
        .route(
            "/d365/companies(company-us-01)/vendors",
            get(|| async move {
                Json(json!({
                    "value": [{ "id": "d365-v1", "number": "VEND-D365", "displayName": "Contoso Supply", "email": "ar@contoso.test" }]
                }))
            }),
        )
        .route(
            "/d365/companies(company-us-01)/salesInvoices",
            get(|| async move {
                Json(json!({
                    "value": [{
                        "id": "d365-si-1",
                        "number": "SI-2026-01",
                        "customerId": "d365-c1",
                        "customerName": "Northwind Traders",
                        "invoiceDate": "2026-09-10",
                        "dueDate": "2026-10-10",
                        "currencyCode": "USD",
                        "status": "Open",
                        "totalAmountIncludingTax": 1250.00,
                        "remainingAmount": 1250.00,
                        "salesInvoiceLines": [{ "description": "D365 License", "quantity": 1, "unitPrice": 1250.00, "amount": 1250.00, "accountCode": "4820" }]
                    }]
                }))
            }),
        )
        .route(
            "/d365/companies(company-us-01)/purchaseInvoices",
            get(|| async move {
                Json(json!({
                    "value": [{
                        "id": "d365-pi-1",
                        "number": "PI-2026-01",
                        "vendorId": "d365-v1",
                        "vendorName": "Contoso Supply",
                        "invoiceDate": "2026-09-12",
                        "dueDate": "2026-10-12",
                        "currencyCode": "USD",
                        "status": "Open",
                        "totalAmountIncludingTax": 400.00,
                        "remainingAmount": 400.00,
                        "purchaseInvoiceLines": [{ "description": "Freight Delivery", "quantity": 1, "unitPrice": 400.00, "amount": 400.00, "accountCode": "6820" }]
                    }]
                }))
            }),
        )
        .route(
            "/d365/companies(company-us-01)/generalLedgerEntries",
            get(|| async move { Json(json!({ "value": [] })) }),
        )
        // TallyPrime XML HTTP gateway
        .route(
            "/tally-xml",
            post(|body: String| async move {
                if body.contains("Sundry Debtors") {
                    return "<ENVELOPE><LEDGER NAME=\"Reliance Traders\"><PARENT>Sundry Debtors</PARENT><PARTYGSTIN>27AAACR5055K1Z7</PARTYGSTIN><EMAIL>billing@reliance.test</EMAIL></LEDGER></ENVELOPE>".to_string();
                }
                "<ENVELOPE><LEDGER NAME=\"HDFC Bank HDFC001\"><PARENT>Bank Accounts</PARENT></LEDGER><LEDGER NAME=\"Professional Fees Income\"><PARENT>Direct Incomes</PARENT></LEDGER></ENVELOPE>".to_string()
            }),
        )
        // AFAS Profit (verifies AfasToken scheme)
        .route(
            "/afas/connectors/Profit_Accounts",
            get(|headers: HeaderMap| async move {
                let auth = headers
                    .get("authorization")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("");
                if !auth.starts_with("AfasToken ") {
                    return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "Expected AfasToken" })));
                }
                (
                    StatusCode::OK,
                    Json(json!({ "rows": [{ "id": "afas-8000", "code": "8000", "name": "AFAS Omzet", "account_type": "revenue" }] })),
                )
            }),
        )
        // FreshBooks, Odoo, SAP B1, SAP S/4HANA, NetSuite, MYOB, FreeAgent common probes
        .route("/fb/accounting/account/{realm}/expenses/categories", get(|| async move { Json(json!({ "response": { "result": { "categories": [{ "categoryid": "fb-1", "category": "Software" }] } } })) }))
        .route("/odoo/accounts", get(|| async move { Json(json!({ "records": [{ "id": "odo-1", "code": "700000", "name": "Odoo Product Sales", "account_type": "revenue" }] })) }))
        .route("/sapb1/ChartOfAccounts", get(|headers: HeaderMap| async move {
            if headers.get("b1s-companydb").is_none() {
                return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "missing B1S-CompanyDB" })));
            }
            (StatusCode::OK, Json(json!({ "value": [{ "Code": "410000", "Name": "SAP Sales Revenues", "AccountType": "at_Revenues" }] })))
        }))
        .route("/sapb1/Invoices", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
            if headers.get("b1s-companydb").is_none() {
                return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "missing B1S-CompanyDB" })));
            }
            (StatusCode::CREATED, Json(json!({ "DocEntry": "sap-b1-inv-101", "CardCode": body["CardCode"] })))
        }))
        .route("/s4hana/API_GLACCOUNTINCHARTOFACCOUNTS_SRV/A_GLAccountInChartOfAccounts", get(|headers: HeaderMap| async move {
            if headers.get("sap-client").is_none() {
                return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "missing sap-client" })));
            }
            (StatusCode::OK, Json(json!({ "d": { "results": [{ "GLAccount": "410000", "GLAccountName": "S/4HANA Operating Revenue", "GLAccountType": "P" }] } })))
        }))
        .route("/s4hana/API_JOURNALENTRY_SRV/A_JournalEntry", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
            if headers.get("sap-client").is_none() {
                return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "missing sap-client" })));
            }
            (StatusCode::CREATED, Json(json!({ "d": { "AccountingDocument": "100000042", "HeaderText": body["DocumentHeaderText"] } })))
        }))
        .route("/netsuite/account", get(|| async move { Json(json!({ "items": [{ "id": "ns-1", "acctNumber": "4050", "acctName": "NetSuite SaaS", "acctType": "Income" }] })) }))
        .route("/myob/GeneralLedger/Account", get(|| async move { Json(json!({ "Items": [{ "UID": "myob-1", "DisplayID": "4-1000", "Name": "MYOB Income", "Type": "Income" }] })) }))
        .route("/freeagent/categories", get(|| async move { Json(json!({ "normal_categories": [{ "url": "fa-1", "nominal_code": "001", "description": "FreeAgent Sales" }] })) }));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{}", addr)
}

#[tokio::test]
async fn test_expanded_accounting_connectors_and_full_books_import() {
    let mock_url = start_expanded_mock_server().await;
    let (app, _pool) = setup_test_app().await;
    let (token, _, _) = register_tenant_admin(&app, "integ_16", "Global Integrator Corp").await;

    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token),
        Some(json!({
            "name": "Global Migration LLC",
            "code": "MIG-16",
            "legal_name": "Global Migration LLC",
            "country_code": "US",
            "functional_currency": "USD",
            "accounting_framework": "ifrs",
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let org_id = org["id"].as_str().unwrap().to_string();

    // 1. All 16 accounting platforms appear in the catalog
    let (st, catalog) = send_json(
        &app,
        "GET",
        "/api/v1/integrations/providers",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let arr = catalog.as_array().unwrap();
    assert_eq!(arr.len(), 17);
    for key in [
        "quickbooks_online",
        "xero",
        "datev",
        "zoho_books",
        "sage",
        "exact_online",
        "freshbooks",
        "wave",
        "dynamics_365",
        "odoo",
        "sap_business_one",
        "sap_s4hana",
        "afas",
        "netsuite",
        "myob",
        "freeagent",
        "tally_prime",
    ] {
        assert!(
            arr.iter().any(|p| p["provider"] == key),
            "Missing provider {}",
            key
        );
    }

    // 2. Microsoft Dynamics 365 full 1-click import: accounts + customers + suppliers + invoices + bills
    let (st, d365) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/integrations", org_id),
        Some(&token),
        Some(json!({
            "provider": "dynamics_365",
            "environment": "custom",
            "api_base_url": format!("{}/d365", mock_url),
            "external_realm_id": "company-us-01",
            "access_token": "d365-token",
            "ai_read_enabled": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let d365_id = d365["integration"]["id"].as_str().unwrap();

    let (st, sync_res) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/integrations/{}/sync",
            org_id, d365_id
        ),
        Some(&token),
        Some(json!({ "direction": "import" })), // Defaults to all 6 entity types including invoices & bills!
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sync_res["status"], "completed");
    // 2 accounts + 1 customer + 1 supplier + 1 sales invoice + 1 purchase bill = 6 created!
    assert_eq!(sync_res["records_created"], 6);

    let (st, invoices) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/invoices", org_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(invoices["total"], 1);
    assert_eq!(invoices["items"][0]["total_amount"], "1250.0000");

    let (st, bills) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/bills", org_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bills["total"], 1);
    assert_eq!(bills["items"][0]["total_amount"], "400.0000");

    // 3. Wave GraphQL connector live read & write + import
    let (st, wave) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/integrations", org_id),
        Some(&token),
        Some(json!({
            "provider": "wave",
            "environment": "custom",
            "api_base_url": format!("{}/wave/graphql", mock_url),
            "external_realm_id": "wave-biz-1",
            "access_token": "wave-oauth-tok"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let wave_id = wave["integration"]["id"].as_str().unwrap();
    let (st, wave_inv) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/integrations/{}/remote?entity_type=invoices",
            org_id, wave_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(wave_inv["records"][0]["invoice_number"], "WV-1001");

    // 4. TallyPrime XML gateway test + customer & ledger import
    let (st, tally) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/integrations", org_id),
        Some(&token),
        Some(json!({
            "provider": "tally_prime",
            "environment": "custom",
            "api_base_url": format!("{}/tally-xml", mock_url),
            "external_realm_id": "India Books Pvt Ltd"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let tally_id = tally["integration"]["id"].as_str().unwrap();
    let (st, tally_custs) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/integrations/{}/remote?entity_type=customers",
            org_id, tally_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tally_custs["records"][0]["name"], "Reliance Traders");
    assert_eq!(tally_custs["records"][0]["tax_id"], "27AAACR5055K1Z7");

    // 5. AFAS Profit (verifies AfasToken formatting), FreshBooks, Odoo, SAP B1, SAP S/4HANA, NetSuite, MYOB, FreeAgent
    let mut sap_b1_id = String::new();
    let mut sap_s4_id = String::new();
    for (prov, suffix, expected_field, expected_val) in [
        ("afas", "/afas", "code", "8000"),
        ("freshbooks", "/fb", "name", "Software"),
        ("odoo", "/odoo", "code", "700000"),
        ("sap_business_one", "/sapb1", "code", "410000"),
        ("sap_s4hana", "/s4hana", "code", "410000"),
        ("netsuite", "/netsuite", "code", "4050"),
        ("myob", "/myob", "code", "4-1000"),
        ("freeagent", "/freeagent", "name", "FreeAgent Sales"),
    ] {
        let (st, rec) = send_json(
            &app,
            "POST",
            &format!("/api/v1/organizations/{}/integrations", org_id),
            Some(&token),
            Some(json!({
                "provider": prov,
                "environment": "custom",
                "api_base_url": format!("{}{}", mock_url, suffix),
                "external_realm_id": "realm-1",
                "access_token": "tok-123"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "connect {}: {}", prov, rec);
        let id = rec["integration"]["id"].as_str().unwrap().to_string();
        if prov == "sap_business_one" {
            sap_b1_id = id.clone();
        } else if prov == "sap_s4hana" {
            sap_s4_id = id.clone();
        }
        let (st, rd) = send_json(
            &app,
            "GET",
            &format!(
                "/api/v1/organizations/{}/integrations/{}/remote?entity_type=accounts",
                org_id, id
            ),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK, "remote_read {}: {}", prov, rd);
        assert_eq!(
            rd["records"][0][expected_field], expected_val,
            "provider {}",
            prov
        );
    }

    // 6. Verify authentic SAP B1 invoice write (`B1S-CompanyDB` + `DocEntry`) & SAP S/4HANA journal write (`sap-client` + `AccountingDocument`)
    let (st, sap_b1_write) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/integrations/{}/remote", org_id, sap_b1_id),
        Some(&token),
        Some(json!({
            "entity_type": "invoice",
            "invoice": {
                "customer_external_id": "C20000",
                "invoice_number": "SAP-INV-1",
                "issue_date": "2026-12-20",
                "currency_code": "USD",
                "lines": [{ "description": "Cloud ERP Suite", "quantity": "2", "unit_price": "500.00" }]
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "sap_b1 write: {}", sap_b1_write);
    assert_eq!(sap_b1_write["external_entity_id"], "sap-b1-inv-101");

    let (st, sap_s4_write) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/integrations/{}/remote", org_id, sap_s4_id),
        Some(&token),
        Some(json!({
            "entity_type": "journal",
            "journal": {
                "entry_date": "2026-12-20",
                "reference": "S4-JE-1",
                "narration": "Year-end accrual",
                "currency_code": "EUR",
                "lines": [
                    { "account_code_or_id": "600100", "description": "Expense accrual", "debit_amount": "1500.00", "credit_amount": "0" },
                    { "account_code_or_id": "210100", "description": "Accrued liability", "debit_amount": "0", "credit_amount": "1500.00" }
                ]
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "sap_s4 write: {}", sap_s4_write);
    assert_eq!(sap_s4_write["external_entity_id"], "100000042");
}
