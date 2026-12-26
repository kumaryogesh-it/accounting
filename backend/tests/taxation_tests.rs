mod common;

use axum::http::StatusCode;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::str::FromStr;
use uuid::Uuid;

use common::{register_tenant_admin, send_json, setup_test_app};

fn dec(v: &Value) -> Decimal {
    Decimal::from_str(v.as_str().expect("decimal string")).expect("valid decimal")
}

fn mcp_data(res: &Value) -> Value {
    let txt = res["result"]["content"][0]["text"]
        .as_str()
        .expect("mcp content[0].text string");
    serde_json::from_str(txt).expect("valid JSON in MCP text payload")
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
async fn test_country_gst_vat_versioning_returns_settlement_and_mcp_parity() {
    let (app, _pool) = setup_test_app().await;

    let (token, _, _) = register_tenant_admin(&app, "tax_admin", "Global Tax Corp").await;
    let (other_token, _, _) = register_tenant_admin(&app, "other_tax", "Other Tax Tenant").await;

    // 1. India GST organization auto-bootstraps IN country GST codes
    let in_code = format!("IN-{}", &Uuid::new_v4().simple().to_string()[..6]);
    let (st, org_in) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token),
        Some(json!({
            "name": "Apex India Operations",
            "code": in_code,
            "legal_name": "Apex India Pvt Ltd",
            "country_code": "IN",
            "functional_currency": "INR",
            "accounting_framework": "local",
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create IN org failed: {}", org_in);
    let org_in_id = org_in["id"].as_str().unwrap().to_string();

    let (st, profile) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/tax/profile", org_in_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(profile["country_code"], "IN");
    assert_eq!(profile["regime_info"]["regime"], "GST");
    assert_eq!(
        profile["regime_info"]["return_form_name"],
        "GSTR-3B / GSTR-1"
    );

    let (st, codes) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/tax/codes", org_in_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let code_arr = codes.as_array().unwrap();
    let gst18 = code_arr
        .iter()
        .find(|c| c["code"] == "IN-GST-18")
        .expect("IN-GST-18 seeded");
    let gst12 = code_arr
        .iter()
        .find(|c| c["code"] == "IN-GST-12")
        .expect("IN-GST-12 seeded");
    let gst18_id = gst18["id"].as_str().unwrap().to_string();
    let gst12_id = gst12["id"].as_str().unwrap().to_string();

    // Verify India intra-state CGST+SGST vs inter-state IGST calculation
    let (st, calc_intra) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/tax/calculate", org_in_id),
        Some(&token),
        Some(json!({
            "tax_code_id": gst18_id,
            "amount": "1000.00",
            "transaction_date": "2026-12-10",
            "supply_scope": "intra_state"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(dec(&calc_intra["tax_amount"]), Decimal::new(18000, 2));
    assert_eq!(calc_intra["components"].as_array().unwrap().len(), 2);

    let (st, calc_inter) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/tax/calculate", org_in_id),
        Some(&token),
        Some(json!({
            "tax_code": "IN-GST-18",
            "amount": "1000.00",
            "transaction_date": "2026-12-10",
            "supply_scope": "inter_state"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        calc_inter["components"].as_array().unwrap()[0]["code"],
        "IGST"
    );
    assert_eq!(
        dec(&calc_inter["components"].as_array().unwrap()[0]["amount"]),
        Decimal::new(18000, 2)
    );

    // Fetch Revenue & Expense GL accounts
    let (st, accounts) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/accounts?per_page=100", org_in_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let accs = accounts["items"].as_array().unwrap();
    let rev_id = accs.iter().find(|a| a["code"] == "4010").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let exp_id = accs.iter().find(|a| a["code"] == "6030").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 2. Create Customer & Invoice using tax_code_id (IN-GST-18 -> auto-resolves 18% -> 1800 tax)
    let (st, cust) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/customers", org_in_id),
        Some(&token),
        Some(json!({ "code": "C-BLR", "name": "Bengaluru Tech Pvt Ltd", "tax_id": "29AAACB1234F1Z2" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let cust_id = cust["id"].as_str().unwrap().to_string();

    let (st, inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/invoices", org_in_id),
        Some(&token),
        Some(json!({
            "customer_id": cust_id,
            "issue_date": "2026-12-10",
            "lines": [{
                "description": "Cloud Platform License",
                "quantity": "1",
                "unit_price": "10000.00",
                "tax_code_id": gst18_id,
                "revenue_account_id": rev_id
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "inv create failed: {}", inv);
    assert_eq!(dec(&inv["tax_total"]), Decimal::new(180000, 2));
    assert_eq!(dec(&inv["total_amount"]), Decimal::new(1180000, 2));
    let inv_id = inv["id"].as_str().unwrap().to_string();

    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/invoices/{}/approve",
            org_in_id, inv_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 3. Create Supplier & Bill using tax_code_id (IN-GST-12 -> auto-resolves 12% -> 600 ITC)
    let (st, sup) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/suppliers", org_in_id),
        Some(&token),
        Some(
            json!({ "code": "S-MUM", "name": "Mumbai Hardware Corp", "tax_id": "27AAACM9876K1Z1" }),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let sup_id = sup["id"].as_str().unwrap().to_string();

    let (st, bill) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/bills", org_in_id),
        Some(&token),
        Some(json!({
            "supplier_id": sup_id,
            "issue_date": "2026-12-12",
            "lines": [{
                "description": "Edge Networking Gear",
                "quantity": "1",
                "unit_price": "5000.00",
                "tax_code_id": gst12_id,
                "expense_account_id": exp_id
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "bill create failed: {}", bill);
    assert_eq!(dec(&bill["tax_total"]), Decimal::new(60000, 2));
    let bill_id = bill["id"].as_str().unwrap().to_string();

    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/bills/{}/approve",
            org_in_id, bill_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 4. Generate GSTR-3B Return, File, and Settle -> verifies 1800 - 600 = 1200 payable & GL posting
    let (st, ret) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/tax/returns", org_in_id),
        Some(&token),
        Some(json!({
            "period_start": "2026-12-01",
            "period_end": "2026-12-31",
            "notes": "Dec 2026 GSTR-3B"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tax return create failed: {}", ret);
    assert_eq!(dec(&ret["output_tax_total"]), Decimal::new(180000, 2));
    assert_eq!(dec(&ret["input_tax_total"]), Decimal::new(60000, 2));
    assert_eq!(dec(&ret["net_tax_payable"]), Decimal::new(120000, 2));
    let ret_id = ret["id"].as_str().unwrap().to_string();

    let (st, filed) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/tax/returns/{}/file",
            org_in_id, ret_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(filed["status"], "filed");

    let (st, settled) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/tax/returns/{}/settle",
            org_in_id, ret_id
        ),
        Some(&token),
        Some(json!({ "settlement_date": "2026-12-31" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "settle failed: {}", settled);
    assert_eq!(settled["status"], "paid");
    assert!(settled["settlement_journal_entry_id"].as_str().is_some());

    // Trial balance still balanced
    let (st, tb) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/ledger/trial-balance", org_in_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tb["is_balanced"], json!(true));

    // 5. UK VAT org + rate versioning preserves historical rate
    let uk_code = format!("UK-{}", &Uuid::new_v4().simple().to_string()[..6]);
    let (st, org_uk) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token),
        Some(json!({
            "name": "Apex UK VAT",
            "code": uk_code,
            "legal_name": "Apex UK Ltd",
            "country_code": "GB",
            "functional_currency": "GBP",
            "accounting_framework": "ifrs",
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let org_uk_id = org_uk["id"].as_str().unwrap().to_string();

    let (st, uk_codes) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/tax/codes", org_uk_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let uk_std_id = uk_codes
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["code"] == "UK-VAT-20")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Add future rate version 22% effective 2027-01-01
    let (st, ver_detail) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/tax/codes/{}/rates",
            org_uk_id, uk_std_id
        ),
        Some(&token),
        Some(json!({
            "rate": "22.0",
            "effective_from": "2027-01-01",
            "notes": "2027 statutory rate revision"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(ver_detail["rates"].as_array().unwrap().len(), 2);

    // Date in 2026 resolves 20%, date in 2027 resolves 22%
    let (st, c_2026) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/tax/calculate", org_uk_id),
        Some(&token),
        Some(json!({ "tax_code_id": uk_std_id, "amount": "100.00", "transaction_date": "2026-12-20" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(dec(&c_2026["tax_amount"]), Decimal::new(2000, 2));

    let (st, c_2027) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/tax/calculate", org_uk_id),
        Some(&token),
        Some(json!({ "tax_code_id": uk_std_id, "amount": "100.00", "transaction_date": "2027-01-10" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(dec(&c_2027["tax_amount"]), Decimal::new(2200, 2));

    // 6. Tenant isolation check
    let (st_iso, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/tax/codes", org_in_id),
        Some(&other_token),
        None,
    )
    .await;
    assert!(st_iso == StatusCode::NOT_FOUND || st_iso == StatusCode::FORBIDDEN);

    // 7. MCP Tool Parity
    let (st, mcp_tpls) = mcp_call(&app, &token, 201, "tax_country_templates_list", json!({})).await;
    assert_eq!(st, StatusCode::OK);
    assert!(mcp_data(&mcp_tpls)["regimes"].as_array().unwrap().len() >= 10);

    let (st, mcp_calc) = mcp_call(
        &app,
        &token,
        202,
        "tax_calculate",
        json!({
            "organization_id": org_uk_id,
            "tax_code": "UK-VAT-20",
            "amount": "120.00",
            "transaction_date": "2026-12-26",
            "is_tax_inclusive": true
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let calc_json = mcp_data(&mcp_calc);
    assert_eq!(dec(&calc_json["net_amount"]), Decimal::new(10000, 2));
    assert_eq!(dec(&calc_json["tax_amount"]), Decimal::new(2000, 2));
}
