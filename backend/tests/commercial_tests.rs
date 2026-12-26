mod common;

use axum::http::StatusCode;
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

#[tokio::test]
async fn test_quotes_purchase_orders_and_credit_notes_end_to_end() {
    let (app, _pool) = setup_test_app().await;

    let (token_a, _, _) = register_tenant_admin(&app, "comm_a", "Commerce Co A").await;
    let (token_b, _, _) = register_tenant_admin(&app, "comm_b", "Commerce Co B").await;

    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "Apex Commerce Corp",
            "code": "COMM-US",
            "legal_name": "Apex Commerce Corp",
            "country_code": "US",
            "functional_currency": "USD",
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let org_id = org["id"].as_str().unwrap().to_string();

    // Lookup seeded accounts
    let (_, accts) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/accounts?per_page=100", org_id),
        Some(&token_a),
        None,
    )
    .await;
    let find_acct = |code: &str| {
        accts["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["code"].as_str() == Some(code))
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let rev_acct = find_acct("4010");
    let exp_acct = find_acct("6030");

    // Create Customer & Supplier
    let (st, cust) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/customers", org_id),
        Some(&token_a),
        Some(json!({ "code": "C-100", "name": "Horizon Tech" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let cust_id = cust["id"].as_str().unwrap();

    let (st, sup) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/suppliers", org_id),
        Some(&token_a),
        Some(json!({ "code": "S-100", "name": "Cloud Host Inc" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let sup_id = sup["id"].as_str().unwrap();

    // -------------------------------------------------------------------------
    // 1. Sales Quote -> Send -> Accept -> 1-Click Convert to Invoice -> Approve
    // -------------------------------------------------------------------------
    let (st, quote) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/quotes", org_id),
        Some(&token_a),
        Some(json!({
            "customer_id": cust_id,
            "issue_date": "2026-12-05",
            "expiry_date": "2026-12-31",
            "lines": [
                {
                    "description": "Implementation Sprint",
                    "quantity": "2",
                    "unit_price": "1000.00",
                    "tax_rate": "10",
                    "revenue_account_id": rev_acct
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let quote_id = quote["quote"]["id"].as_str().unwrap();
    assert_eq!(quote["quote"]["total_amount"], "2200.0000");

    let (st, sent_q) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/quotes/{}/send", org_id, quote_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sent_q["quote"]["status"], "sent");

    let (st, acc_q) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/quotes/{}/accept",
            org_id, quote_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(acc_q["quote"]["status"], "accepted");

    let (st, conv_inv) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/quotes/{}/convert",
            org_id, quote_id
        ),
        Some(&token_a),
        Some(json!({ "issue_date": "2026-12-06" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let inv_id = conv_inv["id"].as_str().unwrap();
    assert_eq!(conv_inv["status"], "draft");
    assert_eq!(conv_inv["total_amount"], "2200.0000");

    let (st, _) = send_json(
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
    assert_eq!(st, StatusCode::OK);

    // -------------------------------------------------------------------------
    // 2. Sales Credit Note -> Approve (GL Entry) -> Apply to Invoice -> Balances
    // -------------------------------------------------------------------------
    let (st, scn) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/credit-notes", org_id),
        Some(&token_a),
        Some(json!({
            "credit_type": "sales_credit",
            "customer_id": cust_id,
            "invoice_id": inv_id,
            "issue_date": "2026-12-08",
            "reason": "Scope adjustment",
            "lines": [
                {
                    "description": "Discount credit",
                    "quantity": "1",
                    "unit_price": "200.00",
                    "tax_rate": "10",
                    "account_id": rev_acct
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let scn_id = scn["credit_note"]["id"].as_str().unwrap();
    assert_eq!(scn["credit_note"]["total_amount"], "220.0000");

    let (st, scn_app) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/credit-notes/{}/approve",
            org_id, scn_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(scn_app["credit_note"]["status"], "approved");
    assert!(scn_app["credit_note"]["journal_entry_id"].is_string());

    let (st, scn_applied) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/credit-notes/{}/apply",
            org_id, scn_id
        ),
        Some(&token_a),
        Some(json!({ "target_id": inv_id, "amount": "220.00", "applied_date": "2026-12-09" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(scn_applied["credit_note"]["status"], "applied");

    let (_, inv_after) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/invoices/{}", org_id, inv_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(inv_after["amount_paid"], "220.0000");
    assert_eq!(inv_after["status"], "partially_paid");

    // -------------------------------------------------------------------------
    // 3. Purchase Order -> Approve -> Convert to Bill -> Approve -> Vendor Credit via MCP
    // -------------------------------------------------------------------------
    let (st, po_res) = mcp_call(
        &app,
        &token_a,
        1,
        "purchase_order_create",
        json!({
            "organization_id": org_id,
            "payload": {
                "supplier_id": sup_id,
                "issue_date": "2026-12-10",
                "expected_date": "2026-12-20",
                "lines": [
                    {
                        "description": "Cloud Cluster Hosting",
                        "quantity": "1",
                        "unit_price": "1000.00",
                        "tax_rate": "0",
                        "expense_account_id": exp_acct
                    }
                ]
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let po_id = po_res["result"]["content"][0]["text"]
        .as_str()
        .map(|s| serde_json::from_str::<Value>(s).unwrap())
        .unwrap()["purchase_order"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (st, _) = mcp_call(
        &app,
        &token_a,
        2,
        "purchase_order_approve",
        json!({ "organization_id": org_id, "purchase_order_id": po_id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, bill_res) = mcp_call(
        &app,
        &token_a,
        3,
        "purchase_order_convert_to_bill",
        json!({ "organization_id": org_id, "purchase_order_id": po_id, "issue_date": "2026-12-11" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let bill_json: Value =
        serde_json::from_str(bill_res["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let bill_id = bill_json["id"].as_str().unwrap();

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/bills/{}/approve", org_id, bill_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, vc_res) = mcp_call(
        &app,
        &token_a,
        4,
        "credit_note_create",
        json!({
            "organization_id": org_id,
            "payload": {
                "credit_type": "vendor_credit",
                "supplier_id": sup_id,
                "bill_id": bill_id,
                "issue_date": "2026-12-12",
                "reason": "Service downtime credit",
                "lines": [
                    {
                        "description": "SLA outage credit",
                        "quantity": "1",
                        "unit_price": "250.00",
                        "tax_rate": "0",
                        "account_id": exp_acct
                    }
                ]
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let vc_json: Value =
        serde_json::from_str(vc_res["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let vc_id = vc_json["credit_note"]["id"].as_str().unwrap();

    let (st, _) = mcp_call(
        &app,
        &token_a,
        5,
        "credit_note_approve",
        json!({ "organization_id": org_id, "credit_note_id": vc_id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, vc_app) = mcp_call(
        &app,
        &token_a,
        6,
        "credit_note_apply",
        json!({
            "organization_id": org_id,
            "credit_note_id": vc_id,
            "target_id": bill_id,
            "amount": "250.00",
            "applied_date": "2026-12-12"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let vc_app_json: Value =
        serde_json::from_str(vc_app["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(vc_app_json["credit_note"]["status"], "applied");

    // -------------------------------------------------------------------------
    // 4. Trial Balance remains strictly balanced & Tenant Isolation holds
    // -------------------------------------------------------------------------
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
        &format!("/api/v1/organizations/{}/quotes", org_id),
        Some(&token_b),
        None,
    )
    .await;
    assert_ne!(st_iso, StatusCode::OK);
}
