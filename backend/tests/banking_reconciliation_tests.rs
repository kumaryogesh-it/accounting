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
async fn test_bank_reconciliation_import_auto_match_adjustments_and_double_entry_invariants() {
    let (app, _pool) = setup_test_app().await;

    let (token, _, _) = register_tenant_admin(&app, "bank_reco", "Recon Holdings").await;

    // 1. Create ready-to-work USD organization with IFRS COA & 2026 periods
    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token),
        Some(json!({
            "name": "Recon US Corp",
            "code": "REC-US",
            "legal_name": "Recon US Corp.",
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
    let rev_id = accs.iter().find(|a| a["code"] == "4010").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let bank_charge_id = accs.iter().find(|a| a["code"] == "6900").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let cloud_exp_id = accs.iter().find(|a| a["code"] == "6030").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 2. Linking a non-asset GL account (Revenue) fails cleanly
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/bank-accounts", org_id),
        Some(&token),
        Some(json!({
            "account_code": "BAD-BNK",
            "account_name": "Invalid Revenue Link",
            "bank_name": "Demo Bank",
            "gl_account_id": rev_id
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 3. Create valid operating bank account linked to 1010 Cash
    let (st, bank_acc) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/bank-accounts", org_id),
        Some(&token),
        Some(json!({
            "account_code": "CHK-01",
            "account_name": "Primary Checking",
            "bank_name": "First Global Bank",
            "account_number_last4": "4821",
            "currency_code": "USD",
            "gl_account_id": cash_id,
            "opening_balance": "0.00"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let bank_id = bank_acc["id"].as_str().unwrap().to_string();

    // 4. Post two cash-affecting GL journals: +5000.00 sales receipt and -1200.00 software payment
    let (st, j1) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals", org_id),
        Some(&token),
        Some(json!({
            "transaction_date": "2026-12-10",
            "posting_date": "2026-12-10",
            "reference_number": "DEP-5000",
            "description": "Customer deposit",
            "lines": [
                { "account_id": cash_id, "debit_amount": "5000.00", "credit_amount": "0.00" },
                { "account_id": rev_id, "debit_amount": "0.00", "credit_amount": "5000.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let j1_id = j1["id"].as_str().unwrap();
    for step in ["submit", "approve", "post"] {
        let (st, _) = send_json(
            &app,
            "POST",
            &format!(
                "/api/v1/organizations/{}/journals/{}/{}",
                org_id, j1_id, step
            ),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

    let (st, j2) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals", org_id),
        Some(&token),
        Some(json!({
            "transaction_date": "2026-12-14",
            "posting_date": "2026-12-14",
            "reference_number": "ACH-1200",
            "description": "Vendor cloud bill payment",
            "lines": [
                { "account_id": cloud_exp_id, "debit_amount": "1200.00", "credit_amount": "0.00" },
                { "account_id": cash_id, "debit_amount": "0.00", "credit_amount": "1200.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let j2_id = j2["id"].as_str().unwrap();
    for step in ["submit", "approve", "post"] {
        let (st, _) = send_json(
            &app,
            "POST",
            &format!(
                "/api/v1/organizations/{}/journals/{}/{}",
                org_id, j2_id, step
            ),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

    // 5. Import CSV bank statement (+5000.00, -1200.00, and an unrecorded -25.00 bank fee => ending 3775.00)
    let csv = "date,description,amount,reference,external_id\n2026-12-11,Customer Wire 5000,5000.00,DEP-5000,stmt-1\n2026-12-15,Cloud Hosting ACH,-1200.00,ACH-1200,stmt-2\n2026-12-20,Monthly Account Fee,-25.00,FEE-DEC,stmt-3\n";
    let (st, imp1) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/bank-accounts/{}/transactions/import",
            org_id, bank_id
        ),
        Some(&token),
        Some(json!({ "csv_content": csv })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(imp1["imported_count"], 3);
    assert_eq!(imp1["duplicate_skipped_count"], 0);

    // Re-importing exact same CSV detects duplicates idempotently
    let (st, imp2) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/bank-accounts/{}/transactions/import",
            org_id, bank_id
        ),
        Some(&token),
        Some(json!({ "csv_content": csv })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(imp2["imported_count"], 0);
    assert_eq!(imp2["duplicate_skipped_count"], 3);

    let fee_tx_id = imp1["transactions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["reference"] == "FEE-DEC")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 6. Start December reconciliation with ending statement balance 3775.00
    let (st, recon) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/bank-reconciliations", org_id),
        Some(&token),
        Some(json!({
            "bank_account_id": bank_id,
            "statement_start_date": "2026-12-01",
            "statement_end_date": "2026-12-31",
            "statement_ending_balance": "3775.00"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let recon_id = recon["id"].as_str().unwrap().to_string();

    // 7. Auto-match matches the 5000 deposit and -1200 withdrawal (cleared = 3800.00, diff = -25.00)
    let (st, after_auto) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/bank-reconciliations/{}/auto-match",
            org_id, recon_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(after_auto["matches"].as_array().unwrap().len(), 2);
    assert_eq!(after_auto["cleared_balance"], "3800.0000");
    assert_eq!(after_auto["difference"], "-25.0000");

    // Completing before difference reaches 0 is strictly rejected (409)
    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/bank-reconciliations/{}/complete",
            org_id, recon_id
        ),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // 8. Record double-entry bank fee adjustment (-25.00 -> Debit 6900, Credit 1010) & match fee line
    let (st, after_adj) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/bank-reconciliations/{}/adjustments",
            org_id, recon_id
        ),
        Some(&token),
        Some(json!({
            "bank_transaction_id": fee_tx_id,
            "adjustment_date": "2026-12-20",
            "amount": "-25.00",
            "offset_account_id": bank_charge_id,
            "description": "Monthly maintenance fee",
            "reference": "FEE-DEC"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(after_adj["cleared_balance"], "3775.0000");
    let diff: rust_decimal::Decimal = after_adj["difference"].as_str().unwrap().parse().unwrap();
    assert_eq!(diff, rust_decimal::Decimal::ZERO);

    // 9. Complete reconciliation via MCP bank_reconciliation_complete tool
    let (st, tok_res) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&token),
        Some(json!({ "name": "Bank Reco MCP", "scopes": ["*"] })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let mcp_tok = tok_res["plaintext_token"].as_str().unwrap();

    let (st, mcp_done) = mcp_call(
        &app,
        mcp_tok,
        10,
        "bank_reconciliation_complete",
        json!({ "organization_id": org_id, "reconciliation_id": recon_id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(mcp_done["error"].is_null());
    let done_detail: Value =
        serde_json::from_str(mcp_done["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(done_detail["status"], "completed");

    // Verify Trial Balance remains 100% balanced after bank adjustment & reconciliation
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
    assert_eq!(tb["total_debits"], tb["total_credits"]);
}
