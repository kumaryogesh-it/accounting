mod common;

use axum::http::StatusCode;
use base64::Engine as _;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::str::FromStr;

use common::{register_tenant_admin, send_json, setup_test_app, unique_email};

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
async fn test_end_to_end_recurring_journals_orders_challans_portals_tds_deposit_and_rbac() {
    let (app, _pool) = setup_test_app().await;
    let (admin_jwt, _, _) = register_tenant_admin(&app, "e2e_full", "E2E Complete Corp").await;
    let (other_jwt, _, _) = register_tenant_admin(&app, "e2e_other", "E2E Isolated Corp").await;

    // 1. Create Organization with IFRS COA & FY 2026 periods
    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&admin_jwt),
        Some(json!({
            "name": "E2E Global Ops",
            "code": "E2E-OPS",
            "legal_name": "E2E Global Ops Ltd",
            "tax_id": "29AABCE1234F1Z5",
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
        Some(&admin_jwt),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let items = accts["items"].as_array().unwrap();
    let find_acct = |code: &str| {
        items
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
    let alt_exp_id = find_acct("6900");

    // Add a read-only viewer user to test RBAC across both REST and MCP
    let viewer_email = unique_email("viewer");
    let (st, _) = send_json(
        &app,
        "POST",
        "/api/v1/tenants/current/users",
        Some(&admin_jwt),
        Some(json!({
            "email": viewer_email,
            "full_name": "Read Only Auditor",
            "password": "ViewerPass123!",
            "role_slug": "read_only"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let (st, viewer_login) = send_json(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": viewer_email, "password": "ViewerPass123!" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let viewer_jwt = viewer_login["access_token"].as_str().unwrap();

    // Create full-scope & read-only MCP tokens
    let (_, tok_admin_mcp) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&admin_jwt),
        Some(json!({ "name": "E2E Admin MCP", "scopes": ["*"] })),
    )
    .await;
    let admin_mcp = tok_admin_mcp["plaintext_token"].as_str().unwrap();

    let (_, tok_ro_mcp) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&admin_jwt),
        Some(json!({ "name": "E2E ReadOnly MCP", "scopes": ["organization:list", "account:read", "report:read"] })),
    )
    .await;
    let ro_mcp = tok_ro_mcp["plaintext_token"].as_str().unwrap();

    // -------------------------------------------------------------------------
    // 2. Recurring Journals E2E: Create -> List -> Execute Due -> Verify Advance & Idempotency
    // -------------------------------------------------------------------------
    let (st, rj) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/recurring-journals"),
        Some(&admin_jwt),
        Some(json!({
            "name": "Monthly SaaS Hosting Accrual",
            "frequency": "monthly",
            "start_date": "2026-09-01",
            "auto_post": true,
            "description": "Automated monthly cloud hosting accrual",
            "lines": [
                { "account_id": exp_id, "description": "Cloud fee", "debit_amount": "1500.00", "credit_amount": "0.00" },
                { "account_id": cash_id, "description": "Cash sweep", "debit_amount": "0.00", "credit_amount": "1500.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "recurring journal create: {}", rj);

    let (st, rj_list) = mcp_call(
        &app,
        admin_mcp,
        1,
        "recurring_journal_list",
        json!({ "organization_id": org_id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        rj_list["result"]["structuredContent"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let (st, run_rj) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/recurring-templates/run-due"),
        Some(&admin_jwt),
        Some(json!({ "as_of_date": "2026-09-10" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(run_rj["generated_count"], 1);
    assert_eq!(run_rj["generated"][0]["document_type"], "journal");
    assert_eq!(run_rj["generated"][0]["status"], "posted");

    // Same-period re-run should produce 0 because next_run_date moved to 2026-10-01
    let (st, run_rj2) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/recurring-templates/run-due"),
        Some(&admin_jwt),
        Some(json!({ "as_of_date": "2026-09-25" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(run_rj2["generated_count"], 0);

    // -------------------------------------------------------------------------
    // 3. Bulk Account Reclassification via REST + MCP + RBAC enforcement
    // -------------------------------------------------------------------------
    let (st_forbidden, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/accounts/bulk-recategorize"),
        Some(viewer_jwt),
        Some(json!({
            "from_account_id": exp_id,
            "to_account_id": alt_exp_id,
            "posting_date": "2026-09-15",
            "amount": "500.00"
        })),
    )
    .await;
    assert_eq!(st_forbidden, StatusCode::FORBIDDEN);

    let (st, mcp_denied) = mcp_call(
        &app,
        ro_mcp,
        2,
        "account_bulk_recategorize",
        json!({
            "organization_id": org_id,
            "payload": {
                "from_account_id": exp_id,
                "to_account_id": alt_exp_id,
                "posting_date": "2026-09-15",
                "amount": "500.00"
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(mcp_denied["error"].is_object());

    let (st, reclass) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/accounts/bulk-recategorize"),
        Some(&admin_jwt),
        Some(json!({
            "from_account_id": exp_id,
            "to_account_id": alt_exp_id,
            "posting_date": "2026-09-15",
            "amount": "500.00",
            "description": "Reclassify hosting sub-charges to Bank & Platform Fees"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "reclass failed: {}", reclass);
    assert_eq!(reclass["amount"], "500.00");

    // -------------------------------------------------------------------------
    // 4. Sales Orders -> Confirm -> Convert to Invoice + Customer Portal Payment E2E
    // -------------------------------------------------------------------------
    let (st, cust) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/customers"),
        Some(&admin_jwt),
        Some(
            json!({ "code": "CUST-SO", "name": "Bajaj Finserv Ltd", "email": "ap@bajaj.example" }),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let cust_id = cust["id"].as_str().unwrap();

    let (st, sup) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/suppliers"),
        Some(&admin_jwt),
        Some(json!({ "code": "SUP-TDS", "name": "KPMG India LLP", "email": "ar@kpmg.example" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let sup_id = sup["id"].as_str().unwrap();

    let (st, so) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/sales-orders"),
        Some(&admin_jwt),
        Some(json!({
            "customer_id": cust_id,
            "order_date": "2026-09-16",
            "lines": [{
                "description": "Annual Platform License",
                "quantity": "2",
                "unit_price": "1200.00",
                "tax_rate": "0",
                "revenue_account_id": rev_id
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create SO: {}", so);
    let so_id = so["sales_order"]["id"].as_str().unwrap();

    let (st, so_conf) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/sales-orders/{so_id}/confirm"),
        Some(&admin_jwt),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(so_conf["sales_order"]["status"], "confirmed");

    let (st, so_inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/sales-orders/{so_id}/convert"),
        Some(&admin_jwt),
        Some(json!({ "issue_date": "2026-09-17" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let so_inv_id = so_inv["id"].as_str().unwrap();
    assert_eq!(so_inv["total_amount"], "2400.0000");

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/invoices/{so_inv_id}/approve"),
        Some(&admin_jwt),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Customer Portal Token -> Inspect -> Add Comment -> Online Pay Invoice -> Revoke
    let (st, cp_res) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/portals"),
        Some(&admin_jwt),
        Some(json!({ "portal_type": "customer", "customer_id": cust_id, "label": "Bajaj Billing Portal" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let cp_tok_id = cp_res["record"]["id"].as_str().unwrap();
    let cp_token = cp_res["portal_token"].as_str().unwrap();

    let (st, comment_res) = send_json(
        &app,
        "POST",
        &format!("/api/v1/portal/{cp_token}/comments"),
        None,
        Some(json!({
            "resource_type": "invoice",
            "resource_id": so_inv_id,
            "comment": "PO #BJ-991 verified, initiating NEFT transfer."
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(comment_res["author_type"], "customer");

    let (st, pay_res) = send_json(
        &app,
        "POST",
        &format!("/api/v1/portal/{cp_token}/pay-invoice"),
        None,
        Some(json!({
            "invoice_id": so_inv_id,
            "amount": "2400.00",
            "payment_method": "bank_transfer",
            "reference": "NEFT-88221"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "portal pay failed: {}", pay_res);
    assert_eq!(pay_res["status"], "paid");

    // Revoke portal token -> subsequent access fails
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/portals/{cp_tok_id}/revoke"),
        Some(&admin_jwt),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);

    let (st_revoked, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/portal/{cp_token}"),
        None,
        None,
    )
    .await;
    assert_ne!(st_revoked, StatusCode::OK);

    // -------------------------------------------------------------------------
    // 5. Inventory + Delivery Challan -> Dispatch (Inventory Issue) -> Convert to Invoice
    // -------------------------------------------------------------------------
    let (st, item) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/inventory/items"),
        Some(&admin_jwt),
        Some(json!({
            "sku": "DC-HW-01",
            "name": "IoT Edge Gateway",
            "sale_price": "2000.00",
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
        Some(&admin_jwt),
        Some(json!({ "movement_type": "opening_balance", "movement_date": "2026-09-01", "quantity": "10", "unit_cost": "1000.00" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, dc) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/delivery-challans"),
        Some(&admin_jwt),
        Some(json!({
            "challan_type": "supply_on_approval",
            "customer_id": cust_id,
            "challan_date": "2026-09-18",
            "transporter_name": "BlueDart Logistics",
            "vehicle_number": "MH-12-AB-1234",
            "lines": [{
                "description": "IoT Edge Gateway Dispatch",
                "quantity": "3",
                "unit_rate": "2000.00",
                "inventory_item_id": item_id,
                "revenue_account_id": rev_id
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create DC: {}", dc);
    let dc_id = dc["challan"]["id"].as_str().unwrap();

    let (st, dc_disp) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/delivery-challans/{dc_id}/dispatch"),
        Some(&admin_jwt),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(dc_disp["challan"]["status"], "dispatched");

    // Verify stock dropped 10 -> 7 upon dispatch!
    let (st, inv_items) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{org_id}/inventory/items"),
        Some(&admin_jwt),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let hw_item = inv_items
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"].as_str() == Some(item_id))
        .unwrap();
    assert_eq!(
        Decimal::from_str(hw_item["quantity_on_hand"].as_str().unwrap()).unwrap(),
        Decimal::from(7)
    );

    let (st, dc_inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/delivery-challans/{dc_id}/convert"),
        Some(&admin_jwt),
        Some(json!({ "issue_date": "2026-09-19" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(dc_inv["total_amount"], "6000.0000");

    // -------------------------------------------------------------------------
    // 6. Vendor Portal OCR Bill Upload + India TDS Deduct -> Challan Deposit + Scheduled Report
    // -------------------------------------------------------------------------
    let (st, vp_res) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/portals"),
        Some(&admin_jwt),
        Some(json!({ "portal_type": "vendor", "supplier_id": sup_id, "label": "KPMG Vendor Portal" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let vp_token = vp_res["portal_token"].as_str().unwrap();

    let txt_b64 = base64::engine::general_purpose::STANDARD
        .encode(b"INVOICE INV-VP-77\nKPMG India LLP\nTotal INR 2000.00");
    let (st, vp_doc) = send_json(
        &app,
        "POST",
        &format!("/api/v1/portal/{vp_token}/upload-bill"),
        None,
        Some(json!({
            "file_name": "kpmg_bill.txt",
            "mime_type": "text/plain",
            "content_base64": txt_b64
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "vendor portal upload: {}", vp_doc);

    // Deduct TDS Sec 194J then Deposit Challan to Govt Bank
    let (st, tds) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/india/tds"),
        Some(&admin_jwt),
        Some(json!({
            "section_code": "194J",
            "supplier_id": sup_id,
            "deduction_date": "2026-09-20",
            "gross_amount": "5000.00",
            "tds_rate": "10"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let tds_id = tds["id"].as_str().unwrap();
    assert_eq!(tds["status"], "deducted");

    let (st, tds_dep) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/india/tds/{tds_id}/deposit"),
        Some(&admin_jwt),
        Some(json!({
            "challan_number": "ITNS-281-092026",
            "deposit_date": "2026-09-22",
            "cash_account_id": cash_id
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tds_dep["status"], "deposited");

    // Scheduled Report Create & Execute Due
    let (st, sched) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/scheduled-reports"),
        Some(&admin_jwt),
        Some(json!({
            "name": "Executive Monthly P&L",
            "report_type": "profit_and_loss",
            "format": "pdf",
            "frequency": "monthly",
            "recipient_email": "board@e2e.example",
            "next_run_date": "2026-09-25"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "sched failed: {}", sched);

    let (st, run_sched) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/scheduled-reports/run-due"),
        Some(&admin_jwt),
        Some(json!({ "as_of_date": "2026-09-30" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(run_sched.as_array().unwrap().len(), 1);

    // -------------------------------------------------------------------------
    // 7. Global Accounting Invariant & Cross-Tenant Isolation Checks
    // -------------------------------------------------------------------------
    let (st, tb) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{org_id}/ledger/trial-balance"),
        Some(&admin_jwt),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tb["is_balanced"], true);

    let (st_iso, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{org_id}/sales-orders"),
        Some(&other_jwt),
        None,
    )
    .await;
    assert!(matches!(
        st_iso,
        StatusCode::FORBIDDEN | StatusCode::NOT_FOUND
    ));
}
