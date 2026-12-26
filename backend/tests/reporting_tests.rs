mod common;

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::str::FromStr;
use tower::ServiceExt;

use common::{register_tenant_admin, send_json, setup_test_app};

fn dec(v: &Value) -> Decimal {
    Decimal::from_str(v.as_str().expect("decimal string")).expect("valid decimal")
}

async fn send_bytes(app: &axum::Router, uri: &str, token: &str) -> (StatusCode, String, Vec<u8>) {
    let req = Request::builder()
        .method("GET")
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {}", token))
        .body(Body::empty())
        .unwrap();

    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let ctype = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (status, ctype, bytes)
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

struct JournalEntrySpec<'a> {
    date: &'a str,
    description: &'a str,
    debit_account_id: &'a str,
    credit_account_id: &'a str,
    amount: &'a str,
}

async fn create_and_post_journal(
    app: &axum::Router,
    token: &str,
    org_id: &str,
    spec: JournalEntrySpec<'_>,
) {
    let (st, journal) = send_json(
        app,
        "POST",
        &format!("/api/v1/organizations/{}/journals", org_id),
        Some(token),
        Some(json!({
            "transaction_date": spec.date,
            "posting_date": spec.date,
            "currency_code": "USD",
            "exchange_rate": "1.0",
            "description": spec.description,
            "lines": [
                {
                    "account_id": spec.debit_account_id,
                    "description": spec.description,
                    "debit_amount": spec.amount,
                    "credit_amount": "0"
                },
                {
                    "account_id": spec.credit_account_id,
                    "description": spec.description,
                    "debit_amount": "0",
                    "credit_amount": spec.amount
                }
            ]
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CREATED,
        "journal create failed: {:?}",
        journal
    );
    let journal_id = journal["id"].as_str().unwrap();

    for action in ["submit", "approve", "post"] {
        let (st, res) = send_json(
            app,
            "POST",
            &format!(
                "/api/v1/organizations/{}/journals/{}/{}",
                org_id, journal_id, action
            ),
            Some(token),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK, "journal {} failed: {:?}", action, res);
    }
}

#[tokio::test]
async fn test_financial_statements_exports_isolation_and_mcp_parity() {
    let (app, _pool) = setup_test_app().await;

    let (token, _, _) = register_tenant_admin(&app, "reports_admin", "Reports Corp").await;
    let (other_token, _, _) =
        register_tenant_admin(&app, "other_reports", "Other Tenant Corp").await;

    // 1. Create ready-to-work USD organization with IFRS COA & 2026 periods
    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token),
        Some(json!({
            "name": "Apex Reporting US",
            "code": "RPT-US",
            "legal_name": "Apex Reporting US Inc.",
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

    let (st, accounts) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/accounts?per_page=100", org_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let accs = accounts["items"].as_array().unwrap();
    let cash_id = accs.iter().find(|a| a["code"] == "1010").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let equity_id = accs.iter().find(|a| a["account_type"] == "equity").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let rev_id = accs.iter().find(|a| a["code"] == "4010").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let exp_id = accs.iter().find(|a| a["code"] == "6030").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 2. Post equity financing + sales revenue + operating expense
    create_and_post_journal(
        &app,
        &token,
        &org_id,
        JournalEntrySpec {
            date: "2026-01-15",
            description: "Initial owner capital",
            debit_account_id: &cash_id,
            credit_account_id: &equity_id,
            amount: "50000.00",
        },
    )
    .await;
    create_and_post_journal(
        &app,
        &token,
        &org_id,
        JournalEntrySpec {
            date: "2026-03-10",
            description: "Enterprise software subscription",
            debit_account_id: &cash_id,
            credit_account_id: &rev_id,
            amount: "12000.00",
        },
    )
    .await;
    create_and_post_journal(
        &app,
        &token,
        &org_id,
        JournalEntrySpec {
            date: "2026-03-20",
            description: "Cloud hosting infrastructure",
            debit_account_id: &exp_id,
            credit_account_id: &cash_id,
            amount: "2500.00",
        },
    )
    .await;

    // 3. Profit & Loss with comparative window
    let (st, pnl) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/reports/profit-and-loss?from_date=2026-03-01&to_date=2026-03-31&compare_from_date=2026-01-01&compare_to_date=2026-02-28",
            org_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "pnl failed: {:?}", pnl);
    assert_eq!(dec(&pnl["total_revenue"]), Decimal::new(1200000, 2));
    assert_eq!(
        dec(&pnl["total_operating_expenses"]),
        Decimal::new(250000, 2)
    );
    assert_eq!(dec(&pnl["net_profit"]), Decimal::new(950000, 2));
    assert_eq!(dec(&pnl["comparative_net_profit"]), Decimal::ZERO);

    // 4. Balance Sheet verifying Assets == Liabilities + Equity
    let (st, bs) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/reports/balance-sheet?as_of_date=2026-03-31",
            org_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "balance sheet failed: {:?}", bs);
    assert_eq!(bs["is_balanced"], true);
    assert_eq!(dec(&bs["total_assets"]), Decimal::new(5950000, 2));
    assert_eq!(dec(&bs["total_liabilities"]), Decimal::ZERO);
    assert_eq!(dec(&bs["current_period_earnings"]), Decimal::new(950000, 2));
    assert_eq!(dec(&bs["total_equity"]), Decimal::new(5950000, 2));
    assert_eq!(
        dec(&bs["total_liabilities_and_equity"]),
        Decimal::new(5950000, 2)
    );

    // 5. Cash Flow Statement (Indirect & Direct methods)
    let (st, cf_indirect) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/reports/cash-flow?from_date=2026-01-01&to_date=2026-03-31&method=indirect",
            org_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "cf indirect failed: {:?}", cf_indirect);
    assert_eq!(cf_indirect["method"], "indirect");
    assert_eq!(dec(&cf_indirect["opening_cash_balance"]), Decimal::ZERO);
    assert_eq!(
        dec(&cf_indirect["net_change_in_cash"]),
        Decimal::new(5950000, 2)
    );
    assert_eq!(
        dec(&cf_indirect["closing_cash_balance"]),
        Decimal::new(5950000, 2)
    );
    assert_eq!(cf_indirect["reconciles_to_cash"], true);

    let (st, cf_direct) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/reports/cash-flow?from_date=2026-01-01&to_date=2026-03-31&method=direct",
            org_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "cf direct failed: {:?}", cf_direct);
    assert_eq!(cf_direct["method"], "direct");
    assert_eq!(
        dec(&cf_direct["net_change_in_cash"]),
        Decimal::new(5950000, 2)
    );
    assert_eq!(
        dec(&cf_direct["closing_cash_balance"]),
        Decimal::new(5950000, 2)
    );
    assert_eq!(cf_direct["reconciles_to_cash"], true);

    // 6. Export endpoints (PDF, XLSX, CSV, JSON)
    let (st, ctype, pdf_bytes) = send_bytes(
        &app,
        &format!(
            "/api/v1/organizations/{}/reports/export?report=balance_sheet&format=pdf&as_of_date=2026-03-31",
            org_id
        ),
        &token,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ctype, "application/pdf");
    assert!(pdf_bytes.starts_with(b"%PDF-1.4"));

    let (st, _, xlsx_bytes) = send_bytes(
        &app,
        &format!(
            "/api/v1/organizations/{}/reports/export?report=profit_and_loss&format=xlsx&from_date=2026-01-01&to_date=2026-03-31",
            org_id
        ),
        &token,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(xlsx_bytes.starts_with(b"PK\x03\x04"));

    let (st, _, csv_bytes) = send_bytes(
        &app,
        &format!(
            "/api/v1/organizations/{}/reports/export?report=trial_balance&format=csv&as_of_date=2026-03-31",
            org_id
        ),
        &token,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let csv_text = String::from_utf8(csv_bytes).unwrap();
    assert!(csv_text.contains("Apex Reporting US"));
    assert!(csv_text.contains("Trial Balance"));

    let (st, json_export) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/reports/export?report=cash_flow&format=json&from_date=2026-01-01&to_date=2026-03-31",
            org_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(json_export["closing_cash_balance"], "59500.00");

    // 7. Tenant isolation check
    let (st, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/reports/balance-sheet", org_id),
        Some(&other_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 8. MCP tool parity (report_profit_and_loss, report_balance_sheet, report_cash_flow, report_export)
    let (st, tok_res) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&token),
        Some(json!({ "name": "Reporting MCP", "scopes": ["*"] })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let mcp_tok = tok_res["plaintext_token"].as_str().unwrap();

    let (st, mcp_pnl) = mcp_call(
        &app,
        mcp_tok,
        101,
        "report_profit_and_loss",
        json!({
            "organization_id": org_id,
            "from_date": "2026-03-01",
            "to_date": "2026-03-31"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let pnl_data: Value =
        serde_json::from_str(mcp_pnl["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(dec(&pnl_data["net_profit"]), Decimal::new(950000, 2));

    let (st, mcp_bs) = mcp_call(
        &app,
        mcp_tok,
        102,
        "report_balance_sheet",
        json!({
            "organization_id": org_id,
            "as_of_date": "2026-03-31"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let bs_data: Value =
        serde_json::from_str(mcp_bs["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(bs_data["is_balanced"], true);
    assert_eq!(dec(&bs_data["total_assets"]), Decimal::new(5950000, 2));

    let (st, mcp_cf) = mcp_call(
        &app,
        mcp_tok,
        103,
        "report_cash_flow",
        json!({
            "organization_id": org_id,
            "from_date": "2026-01-01",
            "to_date": "2026-03-31",
            "method": "direct"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let cf_data: Value =
        serde_json::from_str(mcp_cf["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(
        dec(&cf_data["closing_cash_balance"]),
        Decimal::new(5950000, 2)
    );

    let (st, mcp_exp) = mcp_call(
        &app,
        mcp_tok,
        104,
        "report_export",
        json!({
            "organization_id": org_id,
            "report": "balance_sheet",
            "format": "pdf",
            "as_of_date": "2026-03-31"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let exp_data: Value =
        serde_json::from_str(mcp_exp["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(exp_data["content_type"], "application/pdf");
    assert_eq!(exp_data["encoding"], "base64");
    assert!(exp_data["content"].as_str().unwrap().len() > 50);

    // Per-Ledger Activity Report (transaction counts per ledger + opening/closing balances)
    let (st, la) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/reports/ledger-activity?from_date=2026-01-01&to_date=2026-03-31",
            org_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "ledger-activity failed: {}", la);
    assert_eq!(dec(&la["total_debits"]), dec(&la["total_credits"]));
    let la_accounts = la["accounts"].as_array().unwrap();
    let cash_row = la_accounts
        .iter()
        .find(|a| a["code"] == "1010")
        .expect("cash ledger row present");
    assert!(cash_row["transaction_count"].as_i64().unwrap() >= 3);
    assert_eq!(dec(&cash_row["closing_balance"]), Decimal::new(5950000, 2));

    let (st_exp, ct_exp, csv_bytes) = send_bytes(
        &app,
        &format!(
            "/api/v1/organizations/{}/reports/export?report=ledger_summary&format=csv&from_date=2026-01-01&to_date=2026-03-31",
            org_id
        ),
        &token,
    )
    .await;
    assert_eq!(st_exp, StatusCode::OK);
    assert!(ct_exp.contains("text/csv"));
    let csv_str = String::from_utf8(csv_bytes).unwrap();
    assert!(csv_str.contains("Per-Ledger Transaction Summary"));
    assert!(csv_str.contains("1010"));

    let (st_mcp_gl, mcp_gl) = mcp_call(
        &app,
        mcp_tok,
        105,
        "report_general_ledger",
        json!({
            "organization_id": org_id,
            "from_date": "2026-01-01",
            "to_date": "2026-03-31"
        }),
    )
    .await;
    assert_eq!(st_mcp_gl, StatusCode::OK);
    let gl_data: Value =
        serde_json::from_str(mcp_gl["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert!(gl_data["total_transaction_count"].as_i64().unwrap() >= 3);
}
