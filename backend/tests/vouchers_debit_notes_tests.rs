mod common;

use axum::http::StatusCode;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::str::FromStr;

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
async fn test_all_eight_vouchers_debit_notes_and_standalone_payments_receipts_with_mcp() {
    let (app, _pool) = setup_test_app().await;
    let (token_a, _, _) = register_tenant_admin(&app, "voucher_a", "VoucherCo Alpha").await;
    let (token_b, _, _) = register_tenant_admin(&app, "voucher_b", "VoucherCo Beta").await;

    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "VoucherCo US",
            "code": "VCH-US",
            "legal_name": "VoucherCo US Inc",
            "functional_currency": "USD",
            "country_code": "US",
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let org_id = org["id"].as_str().unwrap();

    let (st, accounts_page) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{org_id}/accounts?per_page=200"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let accounts = accounts_page["items"].as_array().unwrap();
    let find_acct = |code: &str| {
        accounts
            .iter()
            .find(|a| a["code"].as_str() == Some(code))
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let cash_id = find_acct("1010");
    let rev_id = find_acct("4010");
    let exp_id = find_acct("6030");

    // Parties: 1 customer + 1 supplier
    let (st, customer) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/customers"),
        Some(&token_a),
        Some(json!({ "code": "CUST-V1", "name": "Metro Retail Group", "currency_code": "USD" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let cust_id = customer["id"].as_str().unwrap();

    let (st, supplier) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/suppliers"),
        Some(&token_a),
        Some(json!({ "code": "SUP-V1", "name": "Precision Hardware Supply", "currency_code": "USD" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let sup_id = supplier["id"].as_str().unwrap();

    // 1. Quotation -> Convert to Sales Invoice (2. Sales)
    let (st, quote) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/quotes"),
        Some(&token_a),
        Some(json!({
            "customer_id": cust_id,
            "issue_date": "2026-06-05",
            "expiry_date": "2026-07-05",
            "lines": [{
                "description": "Enterprise Implementation",
                "quantity": "1",
                "unit_price": "1500.00",
                "tax_rate": "0",
                "revenue_account_id": rev_id
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let quote_id = quote["quote"]["id"].as_str().unwrap();

    let (st, inv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/quotes/{quote_id}/convert"),
        Some(&token_a),
        Some(json!({ "issue_date": "2026-06-06" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let inv_id = inv["id"].as_str().unwrap();

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/invoices/{inv_id}/approve"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 3. Purchase Order -> Convert to Bill -> Approve Bill
    let (st, po) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/purchase-orders"),
        Some(&token_a),
        Some(json!({
            "supplier_id": sup_id,
            "issue_date": "2026-06-07",
            "expected_date": "2026-06-14",
            "lines": [{
                "description": "Server Racks",
                "quantity": "2",
                "unit_price": "500.00",
                "tax_rate": "0",
                "expense_account_id": exp_id
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let po_id = po["purchase_order"]["id"].as_str().unwrap();

    let (st, bill) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/purchase-orders/{po_id}/convert"),
        Some(&token_a),
        Some(json!({ "issue_date": "2026-06-08" })),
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

    // 4. Standalone Payment Voucher (direct expense payment) + Bill Settlement via /payments
    let (st, direct_pay) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/payments"),
        Some(&token_a),
        Some(json!({
            "payment_type": "supplier_payment",
            "payment_date": "2026-06-10",
            "amount": "125.00",
            "cash_account_id": cash_id,
            "offset_account_id": exp_id,
            "payment_method": "bank_transfer",
            "reference": "PAY-DIRECT-01",
            "notes": "Courier and freight cash disbursement"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "direct payment: {direct_pay}");
    assert!(direct_pay["payment_number"]
        .as_str()
        .unwrap()
        .starts_with("PAY-"));

    // 5. Receipt Voucher (against Invoice AND direct receipt via MCP!)
    let (st, inv_rcp) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/payments"),
        Some(&token_a),
        Some(json!({
            "payment_type": "customer_receipt",
            "payment_date": "2026-06-11",
            "amount": "500.00",
            "invoice_id": inv_id,
            "cash_account_id": cash_id,
            "payment_method": "ach"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "invoice receipt: {inv_rcp}");

    let (st, mcp_rcp) = mcp_call(
        &app,
        &token_a,
        101,
        "payment_voucher_create",
        json!({
            "organization_id": org_id,
            "payment_type": "customer_receipt",
            "payment_date": "2026-06-12",
            "amount": "200.00",
            "cash_account_id": cash_id,
            "offset_account_id": rev_id,
            "payment_method": "cash",
            "notes": "Direct counter cash receipt"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rcp_num = mcp_rcp["result"]["structuredContent"]["payment_number"]
        .as_str()
        .unwrap();
    assert!(
        rcp_num.starts_with("RCP-"),
        "expected RCP prefix: {rcp_num}"
    );

    // 6. Sales Credit Note (approve & apply to remaining invoice)
    let (st, cn) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/credit-notes"),
        Some(&token_a),
        Some(json!({
            "credit_type": "sales_credit",
            "customer_id": cust_id,
            "issue_date": "2026-06-13",
            "reason": "Early settlement discount credit",
            "lines": [{
                "description": "Discount Credit",
                "quantity": "1",
                "unit_price": "100.00",
                "tax_rate": "0",
                "account_id": rev_id
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let cn_id = cn["credit_note"]["id"].as_str().unwrap();

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/credit-notes/{cn_id}/approve"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/credit-notes/{cn_id}/apply"),
        Some(&token_a),
        Some(json!({ "target_id": inv_id, "amount": "100.00", "applied_date": "2026-06-14" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 7. Purchase Debit Note (create -> approve -> apply to Bill via REST & check MCP)
    let (st, dn) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/debit-notes"),
        Some(&token_a),
        Some(json!({
            "debit_type": "vendor_debit",
            "supplier_id": sup_id,
            "issue_date": "2026-06-15",
            "reason": "Damaged unit returned to supplier",
            "lines": [{
                "description": "Damaged Rack Return",
                "quantity": "1",
                "unit_price": "200.00",
                "tax_rate": "0",
                "account_id": exp_id
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "debit note create: {dn}");
    let dn_id = dn["debit_note"]["id"].as_str().unwrap();
    assert!(dn["debit_note"]["debit_note_number"]
        .as_str()
        .unwrap()
        .starts_with("DN-"));

    let (st, approved_dn) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/debit-notes/{dn_id}/approve"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(approved_dn["debit_note"]["status"], "approved");

    let (st, applied_dn) = mcp_call(
        &app,
        &token_a,
        102,
        "debit_note_apply",
        json!({
            "organization_id": org_id,
            "debit_note_id": dn_id,
            "target_id": bill_id,
            "amount": "200.00",
            "applied_date": "2026-06-16"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        applied_dn["result"]["structuredContent"]["debit_note"]["status"],
        "applied"
    );

    // Also test supplementary Sales Debit Note via MCP
    let (st, sales_dn) = mcp_call(
        &app,
        &token_a,
        103,
        "debit_note_create",
        json!({
            "organization_id": org_id,
            "payload": {
                "debit_type": "sales_debit",
                "customer_id": cust_id,
                "issue_date": "2026-06-17",
                "reason": "Expedited shipping surcharge",
                "lines": [{
                    "description": "Expedited Shipping",
                    "quantity": "1",
                    "unit_price": "50.00",
                    "tax_rate": "0",
                    "account_id": rev_id
                }]
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let sales_dn_id = sales_dn["result"]["structuredContent"]["debit_note"]["id"]
        .as_str()
        .unwrap();
    let (st, _) = mcp_call(
        &app,
        &token_a,
        104,
        "debit_note_approve",
        json!({ "organization_id": org_id, "debit_note_id": sales_dn_id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Verify Bill balance reduced cleanly by $200 debit note (remaining = $800)
    let (st, bill_after) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{org_id}/bills/{bill_id}"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bill_after["status"], "partially_paid");
    assert_eq!(
        Decimal::from_str(bill_after["amount_paid"].as_str().unwrap()).unwrap(),
        Decimal::new(20000, 2)
    );

    // 8. Manual Journal Entry
    let (st, je) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/journals"),
        Some(&token_a),
        Some(json!({
            "transaction_date": "2026-06-20",
            "posting_date": "2026-06-20",
            "currency_code": "USD",
            "description": "Petty cash replenishment",
            "lines": [
                { "account_id": cash_id, "debit_amount": "75.00", "credit_amount": "0.00" },
                { "account_id": rev_id, "debit_amount": "0.00", "credit_amount": "75.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let je_id = je["id"].as_str().unwrap();
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/journals/{je_id}/submit"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/journals/{je_id}/approve"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{org_id}/journals/{je_id}/post"),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Verify Trial Balance balances across all 8 voucher postings!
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

    // Tenant isolation on debit notes & payment vouchers
    let (st_iso, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{org_id}/debit-notes"),
        Some(&token_b),
        None,
    )
    .await;
    assert!(
        matches!(st_iso, StatusCode::FORBIDDEN | StatusCode::NOT_FOUND),
        "expected cross-tenant debit-notes access blocked, got {st_iso}"
    );

    let (st_iso_pay, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{org_id}/payments"),
        Some(&token_b),
        None,
    )
    .await;
    assert!(
        matches!(st_iso_pay, StatusCode::FORBIDDEN | StatusCode::NOT_FOUND),
        "expected cross-tenant payments access blocked, got {st_iso_pay}"
    );
}
