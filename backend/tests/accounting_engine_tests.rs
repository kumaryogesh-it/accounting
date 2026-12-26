mod common;

use axum::http::StatusCode;
use serde_json::{json, Value};
use uuid::Uuid;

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
async fn test_double_entry_invariants_immutability_periods_and_reversals() {
    let (app, pool) = setup_test_app().await;

    let (token_a, _, _) = register_tenant_admin(&app, "acct_a", "DoubleEntry Corp").await;
    let (token_b, _, _) = register_tenant_admin(&app, "acct_b", "Other Tenant").await;

    // 1. Create organization with require_journal_approval = true (default)
    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "Ledger Corp",
            "code": "LDG-1",
            "legal_name": "Ledger Corp Inc.",
            "country_code": "US",
            "functional_currency": "USD",
            "accounting_framework": "us_gaap"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let org_id = org["id"].as_str().unwrap().to_string();

    // 2. Apply US GAAP Chart of Accounts template and generate 2026 periods
    let (st, created_accounts) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/accounts/template", org_id),
        Some(&token_a),
        Some(json!({ "template": "us_gaap_standard" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let accs = created_accounts.as_array().unwrap();
    let cash_id = accs.iter().find(|a| a["code"] == "1010").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let rev_id = accs.iter().find(|a| a["code"] == "4020").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let exp_id = accs.iter().find(|a| a["code"] == "6030").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (st, hierarchy) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/accounts/hierarchy", org_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(!hierarchy.as_array().unwrap().is_empty());

    let (st, periods) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/periods/generate-fiscal-year",
            org_id
        ),
        Some(&token_a),
        Some(json!({ "fiscal_year": 2026 })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let jan_period_id = periods.as_array().unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 3. Reject unbalanced journal creation (422)
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals", org_id),
        Some(&token_a),
        Some(json!({
            "transaction_date": "2026-06-15",
            "description": "Unbalanced test",
            "lines": [
                { "account_id": cash_id, "debit_amount": "100.00", "credit_amount": "0.00" },
                { "account_id": rev_id, "debit_amount": "0.00", "credit_amount": "99.99" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 4. Create balanced draft journal
    let (st, je) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals", org_id),
        Some(&token_a),
        Some(json!({
            "transaction_date": "2026-06-15",
            "description": "Consulting invoice receipt",
            "lines": [
                { "account_id": cash_id, "description": "Cash in", "debit_amount": "500.00", "credit_amount": "0.00" },
                { "account_id": rev_id, "description": "Consulting rev", "debit_amount": "0.00", "credit_amount": "500.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let je_id = je["id"].as_str().unwrap().to_string();

    // Cannot post unapproved journal when require_journal_approval = true -> 409
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals/{}/post", org_id, je_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Submit -> Approve -> Post
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals/{}/submit", org_id, je_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/journals/{}/approve",
            org_id, je_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, posted) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals/{}/post", org_id, je_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(posted["status"], "posted");

    // 5. Posted journal immutability at API and PostgreSQL trigger layers
    let (st, _) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/organizations/{}/journals/{}", org_id, je_id),
        Some(&token_a),
        Some(json!({ "description": "Tamper" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (st, _) = send_json(
        &app,
        "DELETE",
        &format!("/api/v1/organizations/{}/journals/{}", org_id, je_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let je_uuid = Uuid::parse_str(&je_id).unwrap();
    assert!(
        sqlx::query("UPDATE journal_entries SET description = 'hacked' WHERE id = $1")
            .bind(je_uuid)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("DELETE FROM journal_lines WHERE journal_entry_id = $1")
            .bind(je_uuid)
            .execute(&pool)
            .await
            .is_err()
    );

    // Cannot archive account with posted journal lines -> 409
    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/accounts/{}/archive",
            org_id, cash_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // 6. Reverse posted journal and verify net zero balance
    let (st, rev_je) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/journals/{}/reverse",
            org_id, je_id
        ),
        Some(&token_a),
        Some(json!({ "reason": "Test reversal" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rev_je["source_type"], "reversal");
    assert_eq!(rev_je["status"], "posted");

    let (st, cash_bal) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/accounts/{}/balance",
            org_id, cash_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cash_bal["debit_total"], "500.0000");
    assert_eq!(cash_bal["credit_total"], "500.0000");
    assert_eq!(cash_bal["net_balance"], "0.0000");

    // 7. Lock Jan 2026 period and confirm posting into locked period is rejected
    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/periods/{}/lock",
            org_id, jan_period_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, jan_je) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals", org_id),
        Some(&token_a),
        Some(json!({
            "transaction_date": "2026-01-10",
            "description": "Locked period attempt",
            "lines": [
                { "account_id": exp_id, "debit_amount": "50.00", "credit_amount": "0.00" },
                { "account_id": cash_id, "debit_amount": "0.00", "credit_amount": "50.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let jan_je_id = jan_je["id"].as_str().unwrap();

    send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/journals/{}/approve",
            org_id, jan_je_id
        ),
        Some(&token_a),
        None,
    )
    .await;

    let (st, _) = send_json(
        &app,
        "POST",
        &format!(
            "/api/v1/organizations/{}/journals/{}/post",
            org_id, jan_je_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // 8. Tenant B cannot access Tenant A's accounts, journals, or trial balance
    let (st, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/ledger/trial-balance", org_id),
        Some(&token_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 9. Read-only user cannot create/post journals (RBAC)
    let ro_email = unique_email("acct_ro");
    send_json(
        &app,
        "POST",
        "/api/v1/tenants/current/users",
        Some(&token_a),
        Some(json!({
            "email": ro_email,
            "full_name": "Acct Reader",
            "password": "Password123!",
            "role_slug": "read_only"
        })),
    )
    .await;
    let (_, ro_login) = send_json(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": ro_email, "password": "Password123!" })),
    )
    .await;
    let token_ro = ro_login["access_token"].as_str().unwrap();
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals", org_id),
        Some(token_ro),
        Some(json!({
            "transaction_date": "2026-06-15",
            "description": "Blocked",
            "lines": [
                { "account_id": cash_id, "debit_amount": "10.00", "credit_amount": "0.00" },
                { "account_id": rev_id, "debit_amount": "0.00", "credit_amount": "10.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 10. Full MCP double-entry workflow: create, validate, approve, post, and read Trial Balance
    let (st, mcp_je) = mcp_call(
        &app,
        &token_a,
        101,
        "journal_create",
        json!({
            "organization_id": org_id,
            "transaction_date": "2026-07-01",
            "description": "MCP SaaS Revenue",
            "lines": [
                { "account_id": cash_id, "debit_amount": "1250.50", "credit_amount": "0.00" },
                { "account_id": rev_id, "debit_amount": "0.00", "credit_amount": "1250.50" }
            ]
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let mcp_je_id = mcp_je["result"]["structuredContent"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (_, val_res) = mcp_call(
        &app,
        &token_a,
        102,
        "journal_validate",
        json!({ "organization_id": org_id, "journal_id": mcp_je_id }),
    )
    .await;
    assert_eq!(val_res["result"]["structuredContent"]["is_valid"], true);

    mcp_call(
        &app,
        &token_a,
        103,
        "journal_approve",
        json!({ "organization_id": org_id, "journal_id": mcp_je_id }),
    )
    .await;

    let (_, post_res) = mcp_call(
        &app,
        &token_a,
        104,
        "journal_post",
        json!({ "organization_id": org_id, "journal_id": mcp_je_id }),
    )
    .await;
    assert_eq!(post_res["result"]["structuredContent"]["status"], "posted");

    let (_, tb_res) = mcp_call(
        &app,
        &token_a,
        105,
        "ledger_trial_balance",
        json!({ "organization_id": org_id }),
    )
    .await;
    assert_eq!(tb_res["result"]["structuredContent"]["is_balanced"], true);
    assert_eq!(
        tb_res["result"]["structuredContent"]["total_debits"],
        "2250.5000"
    );
    assert_eq!(
        tb_res["result"]["structuredContent"]["total_credits"],
        "2250.5000"
    );
    assert_eq!(
        tb_res["result"]["structuredContent"]["total_ending_debits"],
        "1250.5000"
    );
    assert_eq!(
        tb_res["result"]["structuredContent"]["total_ending_credits"],
        "1250.5000"
    );
}
