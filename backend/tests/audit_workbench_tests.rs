mod common;

use axum::http::StatusCode;
use serde_json::{json, Value};
use uuid::Uuid;

use common::{register_tenant_admin, send_json, setup_test_app};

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
async fn test_accountant_audit_workbench_anomalies_provenance_workpapers_and_mcp() {
    let (app, _pool) = setup_test_app().await;

    let (token, _, _) = register_tenant_admin(&app, "audit_wb_admin", "Audit Workbench Corp").await;
    let (other_token, _, _) =
        register_tenant_admin(&app, "other_audit_wb", "Other Audit Tenant").await;

    let code = format!("AUD-{}", &Uuid::new_v4().simple().to_string()[..6]);
    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token),
        Some(json!({
            "name": "Apex Audit Entity",
            "code": code,
            "legal_name": "Apex Audit Entity Inc.",
            "country_code": "US",
            "functional_currency": "USD",
            "accounting_framework": "us_gaap",
            "coa_template": "us_gaap_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let org_id = org["id"].as_str().unwrap().to_string();

    // Lookup Cash & Expense GL accounts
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
    let exp_id = accs.iter().find(|a| a["code"] == "6030").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Create & self-approve/post a large round-sum $10,000 manual journal on a Sunday (triggers SoD, Round-Sum, & Weekend Cutoff findings!)
    let (st, je) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals", org_id),
        Some(&token),
        Some(json!({
            "transaction_date": "2026-12-20",
            "posting_date": "2026-12-20",
            "currency_code": "USD",
            "description": "Large round-sum Sunday consulting accrual",
            "lines": [
                { "account_id": exp_id, "description": "Expense", "debit_amount": "10000.00", "credit_amount": "0" },
                { "account_id": cash_id, "description": "Cash", "debit_amount": "0", "credit_amount": "10000.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let je_id = je["id"].as_str().unwrap().to_string();

    for action in ["submit", "approve", "post"] {
        let (st, _) = send_json(
            &app,
            "POST",
            &format!(
                "/api/v1/organizations/{}/journals/{}/{}",
                org_id, je_id, action
            ),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

    // Create two identical bills within 3 days to trigger Duplicate Bill Detection
    let (st, sup) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/suppliers", org_id),
        Some(&token),
        Some(json!({ "code": "SUP-AUD", "name": "Duplicate Risk Vendor" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let sup_id = sup["id"].as_str().unwrap().to_string();

    let mut first_bill_id = String::new();
    for (idx, dt) in ["2026-12-10", "2026-12-12"].iter().enumerate() {
        let (st, bill) = send_json(
            &app,
            "POST",
            &format!("/api/v1/organizations/{}/bills", org_id),
            Some(&token),
            Some(json!({
                "supplier_id": sup_id,
                "issue_date": dt,
                "lines": [{
                    "description": "Cloud service fee",
                    "quantity": "1",
                    "unit_price": "1250.00",
                    "tax_rate": "0",
                    "expense_account_id": exp_id
                }]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        if idx == 0 {
            first_bill_id = bill["id"].as_str().unwrap().to_string();
        }
    }
    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/bills/{}/approve",
            org_id, first_bill_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 1. Run Audit Workbench -> verifies controls passed for DE & BS, plus SoD, Outlier, Cutoff, and Duplicate findings!
    let (st, wb) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/audit/workbench", org_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "workbench failed: {}", wb);
    let controls = wb["control_checks"].as_array().unwrap();
    assert_eq!(controls.len(), 8);
    assert_eq!(
        controls
            .iter()
            .find(|c| c["check_code"] == "CTRL-DE-01")
            .unwrap()["status"],
        "passed"
    );
    assert_eq!(
        controls
            .iter()
            .find(|c| c["check_code"] == "CTRL-BS-02")
            .unwrap()["status"],
        "passed"
    );

    let findings = wb["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["category"] == "segregation_of_duties"));
    assert!(findings.iter().any(|f| f["category"] == "duplicate_risk"));
    assert!(findings.iter().any(|f| f["category"] == "anomaly"));
    assert!(findings.iter().any(|f| f["category"] == "period_cutoff"));
    let initial_score = wb["health_score"].as_i64().unwrap();
    assert!(initial_score < 100);

    // 2. Sign off a workpaper clearing the duplicate risk finding -> Health Score increases!
    let dup_key = findings
        .iter()
        .find(|f| f["category"] == "duplicate_risk")
        .unwrap()["finding_key"]
        .as_str()
        .unwrap()
        .to_string();

    let (st, wp) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/audit/workpapers", org_id),
        Some(&token),
        Some(json!({
            "finding_key": dup_key,
            "category": "duplicate_risk",
            "severity": "high",
            "status": "cleared",
            "title": "Duplicate bill check",
            "resource_type": "bill",
            "resource_id": first_bill_id,
            "auditor_notes": "Confirmed two distinct monthly invoices with different POs."
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "workpaper failed: {}", wp);
    assert_eq!(wp["status"], "cleared");

    let (st, wb2) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/audit/workbench", org_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(wb2["health_score"].as_i64().unwrap() > initial_score);
    assert_eq!(wb2["cleared_findings_count"].as_u64().unwrap(), 1);

    // 3. Provenance Tracing from Bill -> GL Journal -> Immutable Audit Logs -> Workpapers
    let (st, prov) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/audit/provenance?resource_type=bill&resource_id={}",
            org_id, first_bill_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(prov["journal"]["is_balanced"], json!(true));
    assert!(!prov["audit_events"].as_array().unwrap().is_empty());
    assert_eq!(prov["workpapers"].as_array().unwrap().len(), 1);

    // 4. Tenant Isolation
    let (st_iso, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/audit/workbench", org_id),
        Some(&other_token),
        None,
    )
    .await;
    assert!(st_iso == StatusCode::NOT_FOUND || st_iso == StatusCode::FORBIDDEN);

    // 5. MCP Audit Tools Parity
    let (st, mcp_hc) = mcp_call(
        &app,
        &token,
        301,
        "audit_health_check",
        json!({ "organization_id": org_id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(mcp_data(&mcp_hc)["total_controls"], json!(8));

    let (st, mcp_pr) = mcp_call(
        &app,
        &token,
        302,
        "audit_provenance_trace",
        json!({
            "organization_id": org_id,
            "resource_type": "bill",
            "resource_id": first_bill_id
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(mcp_data(&mcp_pr)["journal"]["is_balanced"], json!(true));
}
