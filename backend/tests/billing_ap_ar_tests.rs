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
async fn test_ap_ar_invoices_bills_payments_reversals_and_double_entry_invariants() {
    let (app, _pool) = setup_test_app().await;

    let (token_a, _, _) = register_tenant_admin(&app, "ap_ar_a", "Trading Co A").await;
    let (token_b, _, _) = register_tenant_admin(&app, "ap_ar_b", "Trading Co B").await;

    // 1. Create ready-to-work USD organization with IFRS COA & 2026 periods
    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "Apex Trading Corp",
            "code": "TRD-US",
            "legal_name": "Apex Trading Corp.",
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

    // Record EUR -> USD spot exchange rate for multi-currency invoice test
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/currencies/exchange-rates", org_id),
        Some(&token_a),
        Some(json!({
            "from_currency": "EUR",
            "to_currency": "USD",
            "rate": "1.1000",
            "effective_date": "2026-12-01",
            "rate_type": "spot"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, accounts) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/accounts?per_page=100", org_id),
        Some(&token_a),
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

    // 2. Create customer & verify duplicate code returns 409 & cross-tenant access returns 404/403
    let (st, customer) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/customers", org_id),
        Some(&token_a),
        Some(json!({
            "code": "CUST-001",
            "name": "Acme Enterprise Customer",
            "email": "billing@acme-cust.com",
            "payment_terms_days": 30
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let customer_id = customer["id"].as_str().unwrap().to_string();

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/customers", org_id),
        Some(&token_a),
        Some(json!({ "code": "CUST-001", "name": "Dup" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (st, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/customers/{}", org_id, customer_id),
        Some(&token_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 3. Create multi-currency Sales Invoice (1,000 EUR + 10% tax = 1,100 EUR @ 1.10 = 1,210 USD)
    let (st, inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/invoices", org_id),
        Some(&token_a),
        Some(json!({
            "customer_id": customer_id,
            "issue_date": "2026-12-10",
            "currency_code": "EUR",
            "reference_number": "PO-991",
            "lines": [
                {
                    "description": "Enterprise Platform License",
                    "quantity": "10",
                    "unit_price": "100.00",
                    "tax_rate": "10",
                    "revenue_account_id": rev_id
                }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let inv_id = inv["id"].as_str().unwrap().to_string();
    assert_eq!(inv["status"], "draft");
    assert_eq!(inv["subtotal"], "1000.0000");
    assert_eq!(inv["tax_total"], "100.0000");
    assert_eq!(inv["total_amount"], "1100.0000");
    assert_eq!(inv["functional_total"], "1210.0000");

    // Sending before approval fails cleanly
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/invoices/{}/send", org_id, inv_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Approve invoice -> atomically posts balanced AR / Revenue / Output Tax journal
    let (st, approved_inv) = send_json(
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
    assert_eq!(approved_inv["status"], "approved");
    let inv_je_id = approved_inv["journal_entry_id"]
        .as_str()
        .unwrap()
        .to_string();

    let (st, je) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/journals/{}", org_id, inv_je_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(je["status"], "posted");
    assert_eq!(je["total_debit"], je["total_credit"]);

    // Mark sent, then record partial + final payment
    let (st, sent_inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/invoices/{}/send", org_id, inv_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sent_inv["status"], "sent");

    // Overpayment rejected
    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/invoices/{}/payments",
            org_id, inv_id
        ),
        Some(&token_a),
        Some(json!({ "payment_date": "2026-12-15", "amount": "1200.00" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Partial payment (500 EUR)
    let (st, partial_inv) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/invoices/{}/payments",
            org_id, inv_id
        ),
        Some(&token_a),
        Some(json!({
            "payment_date": "2026-12-15",
            "amount": "500.00",
            "payment_method": "bank_transfer",
            "reference": "WIRE-101"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(partial_inv["status"], "partially_paid");
    assert_eq!(partial_inv["payments"].as_array().unwrap().len(), 1);

    // Paid invoice cannot be cancelled
    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/invoices/{}/cancel",
            org_id, inv_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Remaining 600 EUR payment marks invoice paid
    let (st, paid_inv) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/invoices/{}/payments",
            org_id, inv_id
        ),
        Some(&token_a),
        Some(json!({ "payment_date": "2026-12-20", "amount": "600.00" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(paid_inv["status"], "paid");

    // 4. Create & approve an unpaid invoice, then cancel -> automatically reverses posted GL journal
    let (st, rev_inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/invoices", org_id),
        Some(&token_a),
        Some(json!({
            "customer_id": customer_id,
            "issue_date": "2026-12-18",
            "lines": [{
                "description": "Mistaken Invoice",
                "quantity": "1",
                "unit_price": "250.00",
                "tax_rate": "0",
                "revenue_account_id": rev_id
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let rev_inv_id = rev_inv["id"].as_str().unwrap().to_string();

    let (st, rev_inv_app) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/invoices/{}/approve",
            org_id, rev_inv_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let orig_je_id = rev_inv_app["journal_entry_id"]
        .as_str()
        .unwrap()
        .to_string();

    let (st, cancelled_inv) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/invoices/{}/cancel",
            org_id, rev_inv_id
        ),
        Some(&token_a),
        Some(json!({ "reason": "Duplicate order" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cancelled_inv["status"], "cancelled");

    let (st, orig_je) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/journals/{}", org_id, orig_je_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(orig_je["status"], "reversed");

    // 5. Supplier & Bills (AP) workflow via REST + MCP tools
    let (st, tok_res) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&token_a),
        Some(json!({ "name": "AP AR Runner", "scopes": ["*"] })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let mcp_tok = tok_res["plaintext_token"].as_str().unwrap().to_string();

    let (st, mcp_sup) = mcp_call(
        &app,
        &mcp_tok,
        1,
        "supplier_create",
        json!({
            "organization_id": org_id,
            "code": "SUP-AWS",
            "name": "Cloud Hosting Vendor",
            "email": "ar@cloudvendor.io",
            "payment_terms_days": 15
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let sup_json: Value =
        serde_json::from_str(mcp_sup["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let supplier_id = sup_json["id"].as_str().unwrap().to_string();

    let (st, mcp_bill) = mcp_call(
        &app,
        &mcp_tok,
        2,
        "bill_create",
        json!({
            "organization_id": org_id,
            "supplier_id": supplier_id,
            "supplier_invoice_number": "VENDOR-2026-88",
            "issue_date": "2026-12-12",
            "lines": [
                {
                    "description": "Compute Cluster Hosting",
                    "quantity": "1",
                    "unit_price": "400.00",
                    "tax_rate": "5",
                    "expense_account_id": exp_id
                }
            ]
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let bill_json: Value =
        serde_json::from_str(mcp_bill["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let bill_id = bill_json["id"].as_str().unwrap().to_string();
    assert_eq!(bill_json["total_amount"], "420.0000");

    // Approve & pay bill via MCP
    let (_, mcp_bill_app) = mcp_call(
        &app,
        &mcp_tok,
        3,
        "bill_approve",
        json!({ "organization_id": org_id, "bill_id": bill_id }),
    )
    .await;
    assert!(mcp_bill_app["error"].is_null());

    let (_, mcp_bill_pay) = mcp_call(
        &app,
        &mcp_tok,
        4,
        "bill_pay",
        json!({
            "organization_id": org_id,
            "bill_id": bill_id,
            "payment_date": "2026-12-22",
            "amount": "420.00",
            "payment_method": "bank_transfer",
            "reference": "ACH-420"
        }),
    )
    .await;
    assert!(mcp_bill_pay["error"].is_null());
    let paid_bill: Value = serde_json::from_str(
        mcp_bill_pay["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(paid_bill["status"], "paid");

    // 5b. Create an open overdue invoice & open bill, then verify AR/AP Aging & Statements (REST + MCP)
    let (st, open_inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/invoices", org_id),
        Some(&token_a),
        Some(json!({
            "customer_id": customer_id,
            "issue_date": "2026-11-01",
            "due_date": "2026-11-15",
            "lines": [{
                "description": "Overdue Retainer",
                "quantity": "1",
                "unit_price": "300.00",
                "tax_rate": "0",
                "revenue_account_id": rev_id
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let open_inv_id = open_inv["id"].as_str().unwrap().to_string();
    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/invoices/{}/approve",
            org_id, open_inv_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, ar_aging) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/receivables/aging?as_of_date=2026-12-30",
            org_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let days_31_60: rust_decimal::Decimal = ar_aging["summary"]["days_31_60"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(days_31_60, rust_decimal::Decimal::new(30000, 2));

    let (st, cust_stmt) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/customers/{}/statement",
            org_id, customer_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let closing: rust_decimal::Decimal = cust_stmt["closing_balance"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(closing, rust_decimal::Decimal::new(30000, 2));

    let (_, mcp_ar) = mcp_call(
        &app,
        &mcp_tok,
        5,
        "report_accounts_receivable",
        json!({ "organization_id": org_id, "as_of_date": "2026-12-30" }),
    )
    .await;
    assert!(mcp_ar["error"].is_null());

    let (_, mcp_ap) = mcp_call(
        &app,
        &mcp_tok,
        6,
        "report_accounts_payable",
        json!({ "organization_id": org_id, "as_of_date": "2026-12-30" }),
    )
    .await;
    assert!(mcp_ap["error"].is_null());

    // 6. Verify General Ledger Trial Balance reconciles 100% (Debits == Credits)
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
    assert_eq!(tb["total_debits"], tb["total_credits"]);
    assert_eq!(tb["total_ending_debits"], tb["total_ending_credits"]);
}
