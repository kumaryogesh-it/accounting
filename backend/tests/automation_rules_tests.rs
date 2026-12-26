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
async fn test_bank_rules_and_recurring_templates_e2e_with_mcp_parity() {
    let (app, _pool) = setup_test_app().await;

    let (token_a, _, _) = register_tenant_admin(&app, "auto_a", "Automation Co A").await;
    let (token_b, _, _) = register_tenant_admin(&app, "auto_b", "Automation Co B").await;

    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "AutoFlow Labs LLC",
            "code": "AUTO-US",
            "legal_name": "AutoFlow Labs LLC",
            "country_code": "US",
            "functional_currency": "USD",
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let org_id = org["id"].as_str().unwrap();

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
    let fee_acct = find_acct("6900");

    // -------------------------------------------------------------------------
    // 1. Bank Rules Engine: Create Rule + Import Feed + Apply Rules -> Balanced GL
    // -------------------------------------------------------------------------
    let (st, bank) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/bank-accounts", org_id),
        Some(&token_a),
        Some(json!({
            "account_name": "Mercury Operating",
            "account_code": "MERC-OP",
            "bank_name": "Mercury",
            "gl_account_id": cash_acct
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let bank_id = bank["id"].as_str().unwrap();

    let (st, rule_res) = mcp_call(
        &app,
        &token_a,
        1,
        "bank_rule_create",
        json!({
            "organization_id": org_id,
            "name": "Stripe Wire Fee Rule",
            "priority": 10,
            "direction": "outflow",
            "match_field": "description",
            "match_operator": "contains",
            "match_value": "STRIPE FEE",
            "target_account_id": fee_acct
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(rule_res["result"]["content"][0]["text"].is_string());

    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/bank-accounts/{}/transactions/import",
            org_id, bank_id
        ),
        Some(&token_a),
        Some(json!({
            "csv_content": "date,description,amount,reference\n2026-12-10,STRIPE FEE DEDUCTION,-45.00,STR-001\n2026-12-11,UNCLASSIFIED WIRE,900.00,WIRE-99\n"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, applied) = mcp_call(
        &app,
        &token_a,
        2,
        "bank_rule_apply",
        json!({ "organization_id": org_id, "bank_account_id": bank_id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let applied_json: Value =
        serde_json::from_str(applied["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(applied_json["matched_count"], 1);
    assert!(applied_json["matches"][0]["journal_entry_id"].is_string());

    // -------------------------------------------------------------------------
    // 2. Recurring Invoices & Bills: Monthly Schedule Execution & Advancement
    // -------------------------------------------------------------------------
    let (_, cust) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/customers", org_id),
        Some(&token_a),
        Some(json!({ "code": "C-REC", "name": "Retainer Client Corp" })),
    )
    .await;
    let cust_id = cust["id"].as_str().unwrap();

    let (_, sup) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/suppliers", org_id),
        Some(&token_a),
        Some(json!({ "code": "S-REC", "name": "Datacenter Lease LLC" })),
    )
    .await;
    let sup_id = sup["id"].as_str().unwrap();

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/recurring-templates", org_id),
        Some(&token_a),
        Some(json!({
            "name": "Monthly Platform Retainer",
            "template_type": "invoice",
            "customer_id": cust_id,
            "frequency": "monthly",
            "start_date": "2026-12-01",
            "auto_approve": true,
            "lines": [
                {
                    "description": "Monthly AI Ledger Retainer",
                    "quantity": "1",
                    "unit_price": "2500.00",
                    "tax_rate": "0",
                    "account_id": rev_acct
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/recurring-templates", org_id),
        Some(&token_a),
        Some(json!({
            "name": "Monthly Server Colocation",
            "template_type": "bill",
            "supplier_id": sup_id,
            "frequency": "monthly",
            "start_date": "2026-12-01",
            "auto_approve": true,
            "lines": [
                {
                    "description": "Colocation Rack Rent",
                    "quantity": "1",
                    "unit_price": "600.00",
                    "tax_rate": "0",
                    "account_id": exp_acct
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, run1) = mcp_call(
        &app,
        &token_a,
        3,
        "recurring_run_due",
        json!({ "organization_id": org_id, "as_of_date": "2026-12-15" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let run1_json: Value =
        serde_json::from_str(run1["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(run1_json["generated_count"], 2);
    assert_eq!(run1_json["generated"][0]["status"], "approved");

    // Re-running on Dec 20 produces 0 because next_run_date advanced to 2027-01-01
    let (st, run2) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/recurring-templates/run-due",
            org_id
        ),
        Some(&token_a),
        Some(json!({ "as_of_date": "2026-12-20" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(run2["generated_count"], 0);

    // Trial balance stays 100% balanced & Tenant Isolation holds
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
        &format!("/api/v1/organizations/{}/bank-rules", org_id),
        Some(&token_b),
        None,
    )
    .await;
    assert_ne!(st_iso, StatusCode::OK);
}
