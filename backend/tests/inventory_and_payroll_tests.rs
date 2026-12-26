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
async fn test_inventory_payroll_gl_posting_isolation_and_mcp_parity() {
    let (app, _pool) = setup_test_app().await;

    let (token, _, _) = register_tenant_admin(&app, "inv_pr_admin", "Inventory Payroll Corp").await;
    let (other_token, _, _) =
        register_tenant_admin(&app, "other_inv_pr", "Other Tenant Corp").await;

    let code = format!("IP-{}", &Uuid::new_v4().simple().to_string()[..6]);
    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token),
        Some(json!({
            "name": "Apex Operations US",
            "code": code,
            "legal_name": "Apex Operations US Inc.",
            "country_code": "US",
            "functional_currency": "USD",
            "accounting_framework": "ifrs",
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create org failed: {}", org);
    let org_id = org["id"].as_str().unwrap().to_string();

    // =========================================================================
    // 1. INVENTORY: Perpetual Weighted-Average & Double-Entry GL Posting
    // =========================================================================
    let (st, item) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/inventory/items", org_id),
        Some(&token),
        Some(json!({
            "sku": "HW-NODE-01",
            "name": "AI Inference Appliance",
            "description": "Edge hardware",
            "unit_of_measure": "unit",
            "sale_price": "2200.00",
            "reorder_point": "5"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create SKU failed: {}", item);
    let item_id = item["id"].as_str().unwrap().to_string();

    // Purchase 10 @ $100
    let (st, m1) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/inventory/items/{}/movements",
            org_id, item_id
        ),
        Some(&token),
        Some(json!({
            "movement_type": "purchase_receipt",
            "movement_date": "2026-12-05",
            "quantity": "10",
            "unit_cost": "100.00",
            "reference": "PO-1001"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "m1 failed: {}", m1);
    assert_eq!(dec(&m1["quantity_after"]), Decimal::new(10, 0));
    assert_eq!(dec(&m1["avg_cost_after"]), Decimal::new(100, 0));
    assert!(m1["journal_entry_id"].as_str().is_some());

    // Purchase 10 @ $140 -> weighted avg $120, value $2400
    let (st, m2) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/inventory/items/{}/movements",
            org_id, item_id
        ),
        Some(&token),
        Some(json!({
            "movement_type": "purchase_receipt",
            "movement_date": "2026-12-10",
            "quantity": "10",
            "unit_cost": "140.00",
            "reference": "PO-1002"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "m2 failed: {}", m2);
    assert_eq!(dec(&m2["quantity_after"]), Decimal::new(20, 0));
    assert_eq!(dec(&m2["avg_cost_after"]), Decimal::new(120, 0));

    // Sale issue 5 units -> COGS = 600.00, 15 remaining @ $120 = $1800
    let (st, m3) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/inventory/items/{}/movements",
            org_id, item_id
        ),
        Some(&token),
        Some(json!({
            "movement_type": "sale_issue",
            "movement_date": "2026-12-12",
            "quantity": "5",
            "reference": "SO-500"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "m3 failed: {}", m3);
    assert_eq!(dec(&m3["total_cost"]), Decimal::new(60000, 2));
    assert_eq!(dec(&m3["quantity_after"]), Decimal::new(15, 0));

    // Negative stock must be rejected
    let (st, _neg) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/inventory/items/{}/movements",
            org_id, item_id
        ),
        Some(&token),
        Some(json!({
            "movement_type": "sale_issue",
            "movement_date": "2026-12-13",
            "quantity": "20"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (st, val) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/inventory/valuation", org_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(dec(&val["total_units"]), Decimal::new(15, 0));
    assert_eq!(dec(&val["total_valuation"]), Decimal::new(180000, 2));

    // =========================================================================
    // 2. PAYROLL: Employees, Run Creation, Accrual Posting, Payment & Cancel
    // =========================================================================
    let (st, e1) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/payroll/employees", org_id),
        Some(&token),
        Some(json!({
            "employee_code": "EMP-01",
            "full_name": "Alice Mercer",
            "department": "Engineering",
            "job_title": "Principal Engineer",
            "pay_frequency": "monthly",
            "base_salary": "10000.00",
            "tax_rate_percent": "20.0",
            "deduction_amount": "200.00",
            "employer_tax_rate_percent": "7.65"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create emp failed: {}", e1);
    let e1_id = e1["id"].as_str().unwrap().to_string();

    let (st, updated_e1) = send_json(
        &app,
        "PUT",
        &format!(
            "/api/v1/organizations/{}/payroll/employees/{}",
            org_id, e1_id
        ),
        Some(&token),
        Some(json!({ "job_title": "Staff Systems Architect" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(updated_e1["job_title"], "Staff Systems Architect");

    // Draft run #1
    let (st, run1) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/payroll/runs", org_id),
        Some(&token),
        Some(json!({
            "period_start": "2026-12-01",
            "period_end": "2026-12-31",
            "pay_date": "2026-12-31",
            "pay_frequency": "monthly",
            "notes": "December Payroll"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create run1 failed: {}", run1);
    let run1_id = run1["id"].as_str().unwrap().to_string();
    assert_eq!(dec(&run1["total_gross"]), Decimal::new(1000000, 2));
    assert_eq!(dec(&run1["total_employee_taxes"]), Decimal::new(200000, 2));
    assert_eq!(dec(&run1["total_deductions"]), Decimal::new(20000, 2));
    assert_eq!(dec(&run1["total_net"]), Decimal::new(780000, 2));
    assert_eq!(dec(&run1["total_employer_taxes"]), Decimal::new(76500, 2));

    // Approve -> posts accrual JE
    let (st, run1_app) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/payroll/runs/{}/approve",
            org_id, run1_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "approve run1 failed: {}", run1_app);
    assert_eq!(run1_app["status"], "approved");
    assert!(run1_app["accrual_journal_entry_id"].as_str().is_some());

    // Pay -> posts disbursement JE
    let (st, run1_paid) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/payroll/runs/{}/pay",
            org_id, run1_id
        ),
        Some(&token),
        Some(json!({ "payment_date": "2026-12-31" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "pay run1 failed: {}", run1_paid);
    assert_eq!(run1_paid["status"], "paid");
    assert!(run1_paid["payment_journal_entry_id"].as_str().is_some());

    // Draft -> Approve -> Cancel Run #2 (verifies accrual journal reversal)
    let (st, run2) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/payroll/runs", org_id),
        Some(&token),
        Some(json!({
            "period_start": "2026-12-01",
            "period_end": "2026-12-15",
            "pay_date": "2026-12-15"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let run2_id = run2["id"].as_str().unwrap().to_string();

    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/payroll/runs/{}/approve",
            org_id, run2_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, run2_cancelled) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/payroll/runs/{}/cancel",
            org_id, run2_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "cancel failed: {}", run2_cancelled);
    assert_eq!(run2_cancelled["status"], "cancelled");

    // Verify General Ledger Trial Balance balances across all Inventory + Payroll JEs
    let (st, tb) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/ledger/trial-balance", org_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tb["is_balanced"], json!(true));
    assert_eq!(dec(&tb["total_debits"]), dec(&tb["total_credits"]));

    // =========================================================================
    // 3. TENANT ISOLATION
    // =========================================================================
    let (st_iso1, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/inventory/items", org_id),
        Some(&other_token),
        None,
    )
    .await;
    assert!(st_iso1 == StatusCode::NOT_FOUND || st_iso1 == StatusCode::FORBIDDEN);

    let (st_iso2, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/payroll/runs", org_id),
        Some(&other_token),
        None,
    )
    .await;
    assert!(st_iso2 == StatusCode::NOT_FOUND || st_iso2 == StatusCode::FORBIDDEN);

    // =========================================================================
    // 4. MCP TOOL PARITY
    // =========================================================================
    let (st, mcp_sku) = mcp_call(
        &app,
        &token,
        101,
        "inventory_item_create",
        json!({
            "organization_id": org_id,
            "sku": "MCP-KEY-99",
            "name": "MCP Hardware Token",
            "sale_price": "95.00"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let mcp_sku_data = mcp_data(&mcp_sku);
    let mcp_sku_id = mcp_sku_data["id"].as_str().unwrap();

    let (st, mcp_move) = mcp_call(
        &app,
        &token,
        102,
        "inventory_movement_record",
        json!({
            "organization_id": org_id,
            "item_id": mcp_sku_id,
            "movement_type": "opening_balance",
            "movement_date": "2026-12-01",
            "quantity": "10",
            "unit_cost": "40.00"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let mcp_move_data = mcp_data(&mcp_move);
    assert_eq!(dec(&mcp_move_data["quantity_after"]), Decimal::new(10, 0));

    let (st, mcp_val) = mcp_call(
        &app,
        &token,
        103,
        "inventory_valuation_get",
        json!({ "organization_id": org_id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let mcp_val_data = mcp_data(&mcp_val);
    assert_eq!(mcp_val_data["total_skus"], json!(2));

    let (st, mcp_emp) = mcp_call(
        &app,
        &token,
        104,
        "payroll_employee_create",
        json!({
            "organization_id": org_id,
            "employee_code": "MCP-EMP-02",
            "full_name": "Bob MCP",
            "base_salary": "4000.00",
            "tax_rate_percent": "15"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let mcp_emp_data = mcp_data(&mcp_emp);
    assert!(mcp_emp_data["id"].is_string());

    let (st, mcp_runs) = mcp_call(
        &app,
        &token,
        105,
        "payroll_run_list",
        json!({ "organization_id": org_id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let mcp_runs_data = mcp_data(&mcp_runs);
    assert_eq!(mcp_runs_data["runs"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn test_inventory_on_bills_invoices_and_invoice_pdf_export() {
    let (app, _pool) = setup_test_app().await;
    let (token, _, _) = register_tenant_admin(&app, "inv_billing", "StockFlow Co").await;

    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token),
        Some(json!({
            "name": "StockFlow Hardware Inc",
            "code": "SF-US",
            "legal_name": "StockFlow Hardware Inc",
            "tax_id": "US-99-887766",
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
        Some(&token),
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
    let inv_acct = find_acct("1200");
    let rev_acct = find_acct("4010");

    let (st, sku) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/inventory/items", org_id),
        Some(&token),
        Some(json!({
            "sku": "HW-ROUTER-X",
            "name": "Enterprise SD-WAN Router",
            "sale_price": "400.00"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let sku_id = sku["id"].as_str().unwrap();

    let (st, sup) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/suppliers", org_id),
        Some(&token),
        Some(json!({ "code": "SUP-HW", "name": "NetGear Wholesale" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let sup_id = sup["id"].as_str().unwrap();

    let (st, cust) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/customers", org_id),
        Some(&token),
        Some(json!({ "code": "CUST-NW", "name": "Metro ISP LLC" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let cust_id = cust["id"].as_str().unwrap();

    // 1. Purchase 10 units via Supplier Bill ($150 each = $1,500)
    let (st, bill) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/bills", org_id),
        Some(&token),
        Some(json!({
            "supplier_id": sup_id,
            "issue_date": "2026-12-05",
            "lines": [
                {
                    "description": "HW-ROUTER-X Stock Replenishment",
                    "quantity": "10",
                    "unit_price": "150.00",
                    "tax_rate": "0",
                    "expense_account_id": inv_acct,
                    "inventory_item_id": sku_id
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let bill_id = bill["id"].as_str().unwrap();

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/bills/{}/approve", org_id, bill_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Check QOH is now 10 and average cost is $150.00
    let (st, val_after_bill) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/inventory/valuation", org_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(dec(&val_after_bill["total_units"]), Decimal::from(10));
    assert_eq!(
        dec(&val_after_bill["total_valuation"]),
        Decimal::new(150000, 2)
    );

    // 2. Sell 4 units via Sales Invoice ($400 each + 10% tax = $1,760)
    let (st, inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/invoices", org_id),
        Some(&token),
        Some(json!({
            "customer_id": cust_id,
            "issue_date": "2026-12-10",
            "lines": [
                {
                    "description": "HW-ROUTER-X Enterprise Bundle",
                    "quantity": "4",
                    "unit_price": "400.00",
                    "tax_rate": "10",
                    "revenue_account_id": rev_acct,
                    "inventory_item_id": sku_id
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let inv_id = inv["id"].as_str().unwrap();

    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/invoices/{}/approve",
            org_id, inv_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // QOH should automatically drop to 6 units ($900 valuation) and COGS posted for $600!
    let (st, val_after_inv) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/inventory/valuation", org_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(dec(&val_after_inv["total_units"]), Decimal::from(6));
    assert_eq!(
        dec(&val_after_inv["total_valuation"]),
        Decimal::new(90000, 2)
    );

    // Trial balance must remain 100% balanced
    let (st, tb) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/ledger/trial-balance", org_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tb["is_balanced"], true);

    // 3. Export branded Invoice PDF via REST & MCP
    use axum::{
        body::Body,
        http::{header, Request},
    };
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let req = Request::builder()
        .method("GET")
        .uri(format!(
            "/api/v1/organizations/{}/invoices/{}/pdf",
            org_id, inv_id
        ))
        .header(header::AUTHORIZATION, format!("Bearer {}", token))
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers()
            .get(header::CONTENT_TYPE)
            .unwrap()
            .to_str()
            .unwrap(),
        "application/pdf"
    );
    let pdf_bytes = resp.into_body().collect().await.unwrap().to_bytes();
    assert!(pdf_bytes.starts_with(b"%PDF-1.4"));

    let (st, mcp_pdf) = mcp_call(
        &app,
        &token,
        201,
        "invoice_pdf_export",
        json!({ "organization_id": org_id, "invoice_id": inv_id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let pdf_meta = mcp_data(&mcp_pdf);
    assert_eq!(pdf_meta["content_type"], "application/pdf");
    assert_eq!(pdf_meta["encoding"], "base64");
}
