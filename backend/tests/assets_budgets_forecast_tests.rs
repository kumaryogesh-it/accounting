mod common;

use axum::http::StatusCode;
use rust_decimal::Decimal;
use serde_json::{json, Value};

use common::{register_tenant_admin, send_json, setup_test_app};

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

fn dec(v: &Value) -> Decimal {
    v.as_str().unwrap().parse().unwrap()
}

#[tokio::test]
async fn test_fixed_assets_budgets_and_cash_flow_forecast_e2e() {
    let (app, _pool) = setup_test_app().await;
    let (token_a, _, _) = register_tenant_admin(&app, "asset_a", "CapEx Co A").await;
    let (token_b, _, _) = register_tenant_admin(&app, "asset_b", "CapEx Co B").await;

    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "CapEx Dynamics Inc",
            "code": "CAP-US",
            "legal_name": "CapEx Dynamics Inc",
            "country_code": "US",
            "functional_currency": "USD",
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let org_id = org["id"].as_str().unwrap();

    // Also generate FY 2027 so January 2027 depreciation succeeds
    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/periods/generate-fiscal-year",
            org_id
        ),
        Some(&token_a),
        Some(json!({ "fiscal_year": 2027 })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (_, accounts) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/accounts?per_page=100", org_id),
        Some(&token_a),
        None,
    )
    .await;
    let find_acct = |code: &str| {
        accounts["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["code"].as_str() == Some(code))
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let cash_acct = find_acct("1010");
    let rev_acct = find_acct("4010");
    let exp_acct = find_acct("6030");
    let eq_acct = find_acct("3010");

    // Seed initial $10,000 cash via balanced Equity contribution journal
    let (st, je) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals", org_id),
        Some(&token_a),
        Some(json!({
            "transaction_date": "2026-12-01",
            "posting_date": "2026-12-01",
            "description": "Initial Capital Injection",
            "lines": [
                { "account_id": cash_acct, "debit_amount": "10000.00", "credit_amount": "0" },
                { "account_id": eq_acct, "debit_amount": "0", "credit_amount": "10000.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let je_id = je["id"].as_str().unwrap();
    send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals/{}/submit", org_id, je_id),
        Some(&token_a),
        None,
    )
    .await;
    send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/journals/{}/approve",
            org_id, je_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals/{}/post", org_id, je_id),
        Some(&token_a),
        None,
    )
    .await;

    // -------------------------------------------------------------------------
    // 1. Fixed Assets Register -> Monthly Depreciation -> Disposal & GL Balance
    // -------------------------------------------------------------------------
    let (st, asset) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/fixed-assets", org_id),
        Some(&token_a),
        Some(json!({
            "asset_code": "FA-SRV-01",
            "name": "GPU Training Cluster",
            "category": "IT Hardware",
            "purchase_date": "2026-12-01",
            "purchase_cost": "12000.00",
            "salvage_value": "0.00",
            "useful_life_months": 24,
            "depreciation_method": "straight_line",
            "acquisition_offset_account_id": cash_acct
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let asset_id = asset["asset"]["id"].as_str().unwrap();
    assert_eq!(
        dec(&asset["asset"]["net_book_value"]),
        Decimal::new(1200000, 2)
    );

    let (st, dep1) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/fixed-assets/depreciate", org_id),
        Some(&token_a),
        Some(json!({ "depreciation_date": "2026-12-31" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(dep1["processed_count"], 1);
    assert_eq!(dec(&dep1["total_depreciation"]), Decimal::new(50000, 2));

    let (st, dep2) = mcp_call(
        &app,
        &token_a,
        1,
        "fixed_asset_run_depreciation",
        json!({ "organization_id": org_id, "depreciation_date": "2027-01-31" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let dep2_json: Value =
        serde_json::from_str(dep2["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(
        dec(&dep2_json["total_depreciation"]),
        Decimal::new(50000, 2)
    );

    let (st, disposed) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/fixed-assets/{}/dispose",
            org_id, asset_id
        ),
        Some(&token_a),
        Some(json!({ "disposal_date": "2027-02-01", "proceeds": "9500.00" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(disposed["asset"]["status"], "disposed");

    // -------------------------------------------------------------------------
    // 2. Budgets & Budget vs Actual Variance Reporting (REST & MCP)
    // -------------------------------------------------------------------------
    let (st, cust) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/customers", org_id),
        Some(&token_a),
        Some(json!({ "code": "C-BGT", "name": "Enterprise AI Client" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let cust_id = cust["id"].as_str().unwrap();

    let (st, inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/invoices", org_id),
        Some(&token_a),
        Some(json!({
            "customer_id": cust_id,
            "issue_date": "2026-12-05",
            "due_date": "2026-12-25",
            "lines": [
                { "description": "Annual Subscription", "quantity": "1", "unit_price": "6000.00", "tax_rate": "0", "revenue_account_id": rev_acct }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let inv_id = inv["id"].as_str().unwrap();
    send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/invoices/{}/approve",
            org_id, inv_id
        ),
        Some(&token_a),
        None,
    )
    .await;

    let (st, budget) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/budgets", org_id),
        Some(&token_a),
        Some(json!({
            "name": "FY2026 Operating Plan",
            "fiscal_year": 2026,
            "lines": [
                { "account_id": rev_acct, "month_index": 12, "budget_amount": "5000.00" },
                { "account_id": exp_acct, "month_index": 12, "budget_amount": "2000.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let budget_id = budget["budget"]["id"].as_str().unwrap();

    let (st, bva) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/budgets/{}/vs-actual?through_month=12",
            org_id, budget_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(dec(&bva["total_budget_revenue"]), Decimal::new(500000, 2));
    assert_eq!(dec(&bva["total_actual_revenue"]), Decimal::new(600000, 2));

    let (st, bva_mcp) = mcp_call(
        &app,
        &token_a,
        2,
        "report_budget_vs_actual",
        json!({ "organization_id": org_id, "budget_id": budget_id, "through_month": 12 }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let bva_mcp_json: Value =
        serde_json::from_str(bva_mcp["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(
        dec(&bva_mcp_json["total_actual_revenue"]),
        Decimal::new(600000, 2)
    );

    // -------------------------------------------------------------------------
    // 3. 30 / 90 / 180-Day Cash Flow Runway Forecast & Tenant Isolation
    // -------------------------------------------------------------------------
    let (st, forecast) = mcp_call(
        &app,
        &token_a,
        3,
        "report_cash_flow_forecast",
        json!({ "organization_id": org_id, "as_of_date": "2026-12-10" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let fc_json: Value =
        serde_json::from_str(forecast["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(fc_json["horizons"].as_array().unwrap().len(), 3);
    assert_eq!(
        dec(&fc_json["horizons"][0]["expected_ar_inflows"]),
        Decimal::new(600000, 2)
    );

    let (st, tb) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/ledger/trial-balance", org_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tb["is_balanced"], true);

    let (st_iso, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/fixed-assets", org_id),
        Some(&token_b),
        None,
    )
    .await;
    assert_ne!(st_iso, StatusCode::OK);
}
