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
async fn test_zoho_milestones_a_to_d_with_gl_integrity_and_mcp() {
    let (app, _pool) = setup_test_app().await;
    let (token_a, _, _) = register_tenant_admin(&app, "zoho_a", "ZohoSuite Alpha").await;
    let (token_b, _, _) = register_tenant_admin(&app, "zoho_b", "ZohoSuite Beta").await;

    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "ZohoSuite India Pvt Ltd",
            "code": "ZOHO-IN",
            "legal_name": "ZohoSuite India Pvt Ltd",
            "tax_id": "27AABCU9603R1ZM",
            "country_code": "IN",
            "functional_currency": "INR",
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let org_id = org["id"].as_str().unwrap();

    let (st, accts) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{org_id}/accounts?per_page=200"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let acct_items = accts["items"].as_array().unwrap();
    let find_acct = |code: &str| {
        acct_items
            .iter()
            .find(|a| a["code"].as_str() == Some(code))
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let cash_id = find_acct("1010");
    let inv_acct_id = find_acct("1200");
    let cogs_acct_id = find_acct("5010");
    let rev_id = find_acct("4010");
    let exp_id = find_acct("6030");

    // -------------------------------------------------------------------------
    // Milestone A: CSV Bulk Import + Reporting Tags + Dimensional P&L + Bulk Reclassify + Module Lock
    // -------------------------------------------------------------------------
    let (st, preview) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/import/preview"),
        Some(&token_a),
        Some(json!({
            "entity_type": "customers",
            "csv_content": "code,name,email,currency_code\nCUST-IMP-1,Infosys BPM Ltd,ap@infosys.example,INR"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(preview["ready_count"], 1);

    let (st, imp_job) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/import/execute"),
        Some(&token_a),
        Some(json!({
            "entity_type": "customers",
            "csv_content": "code,name,email,currency_code\nCUST-IMP-1,Infosys BPM Ltd,ap@infosys.example,INR"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(imp_job["imported_rows"], 1);

    let (st, custs) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{org_id}/customers"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let cust_id = custs["items"][0]["id"].as_str().unwrap().to_string();

    let (st, sup) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/suppliers"),
        Some(&token_a),
        Some(json!({ "code": "SUP-IN-1", "name": "Tata Cloud Services", "tax_id": "27AAACT2727Q1ZW" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let sup_id = sup["id"].as_str().unwrap();

    // Create Reporting Tag & Tag a posted journal line -> verify Tag P&L
    let (st, tag_res) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/reporting-tags"),
        Some(&token_a),
        Some(json!({
            "name": "Department",
            "initial_values": [{ "code": "ENG", "label": "Engineering" }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let tag_val_id = tag_res["values"][0]["id"].as_str().unwrap();

    let (st, je) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/journals"),
        Some(&token_a),
        Some(json!({
            "transaction_date": "2026-08-05",
            "posting_date": "2026-08-05",
            "currency_code": "INR",
            "description": "Engineering SaaS consulting revenue",
            "lines": [
                { "account_id": cash_id, "debit_amount": "5000.00", "credit_amount": "0.00" },
                { "account_id": rev_id, "debit_amount": "0.00", "credit_amount": "5000.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let je_id = je["id"].as_str().unwrap();
    let rev_jline_id = je["lines"][1]["id"].as_str().unwrap();

    for step in ["submit", "approve", "post"] {
        let (s, _) = send_json(
            &app,
            "POST",
            &format!("/api/v1/organizations/{org_id}/journals/{je_id}/{step}"),
            Some(&token_a),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
    }

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/journals/{je_id}/tags"),
        Some(&token_a),
        Some(json!({
            "assignments": [{ "journal_line_id": rev_jline_id, "tag_value_ids": [tag_val_id] }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, tag_pnl) = mcp_call(
        &app,
        &token_a,
        1,
        "report_tag_pnl",
        json!({ "organization_id": org_id, "from_date": "2026-01-01", "to_date": "2026-12-31" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        tag_pnl["result"]["structuredContent"][0]["revenue"],
        "5000.0000"
    );

    // Module Lock enforcement: lock sales <= 2026-06-30, verify invoice on 2026-06-15 fails to approve
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/module-locks"),
        Some(&token_a),
        Some(
            json!({ "module_name": "sales", "lock_before_date": "2026-06-30", "is_locked": true }),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, locked_inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/invoices"),
        Some(&token_a),
        Some(json!({
            "customer_id": cust_id,
            "issue_date": "2026-06-15",
            "lines": [{ "description": "Old Item", "quantity": "1", "unit_price": "100.00", "tax_rate": "0", "revenue_account_id": rev_id }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let locked_inv_id = locked_inv["id"].as_str().unwrap();
    let (st_lock_fail, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/invoices/{locked_inv_id}/approve"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st_lock_fail, StatusCode::CONFLICT);

    // -------------------------------------------------------------------------
    // Milestone B: Inventory Adjustments, Price Lists, Expense Claims -> Billable Invoice
    // -------------------------------------------------------------------------
    let (st, item) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/inventory/items"),
        Some(&token_a),
        Some(json!({
            "sku": "RACK-99",
            "name": "Server Switch",
            "sale_price": "1000.00",
            "inventory_account_id": inv_acct_id,
            "cogs_account_id": cogs_acct_id
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let item_id = item["id"].as_str().unwrap();

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/inventory/items/{item_id}/movements"),
        Some(&token_a),
        Some(json!({ "movement_type": "opening_balance", "movement_date": "2026-08-01", "quantity": "10", "unit_cost": "500.00" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, adj) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/inventory/adjustments"),
        Some(&token_a),
        Some(json!({
            "adjustment_date": "2026-08-08",
            "reason": "Damaged unit write-off",
            "adjustment_account_id": cogs_acct_id,
            "lines": [{ "inventory_item_id": item_id, "quantity_delta": "-2" }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(adj["adjustment"]["total_value_impact"], "-1000.0000");

    let (st, pl) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/price-lists"),
        Some(&token_a),
        Some(json!({ "name": "VIP -10%", "pricing_mode": "percentage", "markup_percent": "-10" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let pl_id = pl["price_list"]["id"].as_str().unwrap();
    let (st, resolved_p) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{org_id}/price-lists/{pl_id}/resolve?item_id={item_id}"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(resolved_p["effective_rate"], "900.0000");

    let (st, exp_claim) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/expense-claims"),
        Some(&token_a),
        Some(json!({
            "employee_name": "Arjun Mehta",
            "expense_date": "2026-08-10",
            "is_billable": true,
            "customer_id": cust_id,
            "lines": [{ "description": "Client onsite travel", "amount": "800.00", "expense_account_id": exp_id }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let claim_id = exp_claim["claim"]["id"].as_str().unwrap();
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/expense-claims/{claim_id}/approve"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, billed_exp_inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/expense-claims/{claim_id}/convert-to-invoice"),
        Some(&token_a),
        Some(json!({ "issue_date": "2026-08-11" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(billed_exp_inv["total_amount"], "800.0000");

    // -------------------------------------------------------------------------
    // Milestone C: Projects & Timesheets -> Invoice, Sales Orders, Delivery Challans, Retainers
    // -------------------------------------------------------------------------
    let (st, proj) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/projects"),
        Some(&token_a),
        Some(json!({ "code": "PRJ-ERP", "name": "ERP Rollout", "customer_id": cust_id, "hourly_rate": "250.00", "budget_hours": "40" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let proj_id = proj["id"].as_str().unwrap();

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/projects/{proj_id}/time-entries"),
        Some(&token_a),
        Some(json!({ "task_name": "GST Config", "staff_name": "Priya", "work_date": "2026-08-12", "hours": "4" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, time_inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/projects/{proj_id}/bill-time"),
        Some(&token_a),
        Some(json!({ "issue_date": "2026-08-15" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(time_inv["total_amount"], "1000.0000");
    let time_inv_id = time_inv["id"].as_str().unwrap();
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/invoices/{time_inv_id}/approve"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Retainer Invoice -> Collect Deposit -> Apply to Approved Invoice
    let (st, ret) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/retainer-invoices"),
        Some(&token_a),
        Some(json!({ "customer_id": cust_id, "issue_date": "2026-08-15", "amount": "400.00" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let ret_id = ret["id"].as_str().unwrap();
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/retainer-invoices/{ret_id}/collect"),
        Some(&token_a),
        Some(json!({ "payment_date": "2026-08-15", "amount": "400.00" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, ret_applied) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/retainer-invoices/{ret_id}/apply"),
        Some(&token_a),
        Some(
            json!({ "invoice_id": time_inv_id, "amount": "400.00", "applied_date": "2026-08-16" }),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ret_applied["status"], "applied");

    // -------------------------------------------------------------------------
    // Milestone D: Workflows, Portals (Pay Invoice), India TDS, GSTR-2B & e-Invoice
    // -------------------------------------------------------------------------
    let (st, portal_res) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/portals"),
        Some(&token_a),
        Some(json!({ "portal_type": "customer", "customer_id": cust_id })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let p_token = portal_res["portal_token"].as_str().unwrap();
    let (st, ws) = send_json(
        &app,
        "GET",
        &format!("/api/v1/portal/{p_token}"),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ws["portal_type"], "customer");

    // India TDS 194J + GSTR-2B + e-Invoice IRN
    let (st, bill) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/bills"),
        Some(&token_a),
        Some(json!({
            "supplier_id": sup_id,
            "supplier_invoice_number": "TCS-INV-88",
            "issue_date": "2026-08-18",
            "lines": [{ "description": "Cloud Consulting", "quantity": "1", "unit_price": "1000.00", "tax_rate": "18", "expense_account_id": exp_id }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let bill_id = bill["id"].as_str().unwrap();
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/bills/{bill_id}/approve"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, tds) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/india/tds"),
        Some(&token_a),
        Some(json!({
            "section_code": "194J",
            "supplier_id": sup_id,
            "bill_id": bill_id,
            "deduction_date": "2026-08-18",
            "gross_amount": "1000.00",
            "tds_rate": "10"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(tds["tds_amount"], "100.0000");

    let (st, g2b) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/india/gstr2b/reconcile"),
        Some(&token_a),
        Some(json!({
            "return_period": "2026-08",
            "entries": [{
                "supplier_gstin": "27AAACT2727Q1ZW",
                "supplier_name": "Tata Cloud Services",
                "invoice_number": "TCS-INV-88",
                "invoice_date": "2026-08-18",
                "taxable_value": "1000.00",
                "tax_amount": "180.00"
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(g2b["summary"]["matched_count"], 1);
    assert_eq!(g2b["summary"]["eligible_itc_total"], "180.0000");

    let (st, einv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/india/einvoices/generate"),
        Some(&token_a),
        Some(json!({ "document_type": "einvoice", "invoice_id": time_inv_id })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert!(einv["irn"].as_str().unwrap().len() == 64);

    let (st, wf) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/workflows"),
        Some(&token_a),
        Some(json!({ "name": "Overdue Checker", "trigger_event": "invoice_overdue_reminder", "overdue_days": 0, "action_type": "send_reminder_log" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let wf_id = wf["id"].as_str().unwrap();
    let (st, wf_exec) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/workflows/{wf_id}/execute"),
        Some(&token_a),
        Some(json!({ "as_of_date": "2026-12-31" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(wf_exec["status"], "executed");

    // Verify Global Trial Balance remains strictly balanced across every posting!
    let (st, tb) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{org_id}/ledger/trial-balance"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(tb["is_balanced"].as_bool().unwrap());

    // Tenant Isolation Check
    let (st_iso, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{org_id}/reporting-tags"),
        Some(&token_b),
        None,
    )
    .await;
    assert!(matches!(
        st_iso,
        StatusCode::FORBIDDEN | StatusCode::NOT_FOUND
    ));
}
