mod common;

use axum::http::StatusCode;
use serde_json::{json, Value};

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
async fn test_multi_currency_fx_revaluation_and_localization_preferences() {
    let (app, _pool) = setup_test_app().await;

    let (token_a, _, _) = register_tenant_admin(&app, "fx_a", "Global FX Corp").await;
    let (token_b, _, _) = register_tenant_admin(&app, "fx_b", "Other FX Corp").await;

    // 1. User preferred_language persistence & validation
    let (st, pref) = send_json(
        &app,
        "PATCH",
        "/api/v1/auth/me/preferences",
        Some(&token_a),
        Some(json!({ "preferred_language": "ar" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pref["preferred_language"], "ar");

    let (st, _) = send_json(
        &app,
        "PATCH",
        "/api/v1/auth/me/preferences",
        Some(&token_a),
        Some(json!({ "preferred_language": "zz" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 2. Create USD organization with regional formatting settings
    let (st, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "FX US Corp",
            "code": "FX-US",
            "legal_name": "FX US Corporation",
            "country_code": "US",
            "functional_currency": "USD",
            "default_language": "en"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let org_id = org["id"].as_str().unwrap().to_string();

    let (st, upd_settings) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/organizations/{}/settings", org_id),
        Some(&token_a),
        Some(json!({
            "default_language": "fr",
            "reporting_currency": "EUR",
            "decimal_separator": ",",
            "thousands_separator": " ",
            "currency_symbol_position": "after",
            "first_day_of_week": 1
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(upd_settings["reporting_currency"], "EUR");
    assert_eq!(upd_settings["decimal_separator"], ",");
    assert_eq!(upd_settings["currency_symbol_position"], "after");

    // 3. Apply COA template & generate 2026 periods
    let (st, accs_res) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/accounts/template", org_id),
        Some(&token_a),
        Some(json!({ "template": "us_gaap_standard" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let accs = accs_res.as_array().unwrap();
    let ar_id = accs.iter().find(|a| a["code"] == "1100").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let rev_id = accs.iter().find(|a| a["code"] == "4020").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    send_json(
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

    // 4. Record historical EUR -> USD exchange rate (1.1000 on 2026-12-01)
    let (st, rate_res) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/currencies/exchange-rates", org_id),
        Some(&token_a),
        Some(json!({
            "from_currency": "EUR",
            "to_currency": "USD",
            "rate": "1.1000",
            "effective_date": "2026-12-01",
            "rate_type": "spot",
            "source": "ecb"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(rate_res["rate"], "1.1000000000");

    // Inverse lookup USD -> EUR
    let (st, inv_lookup) = send_json(
        &app,
        "GET",
        &format!(
            "/api/v1/organizations/{}/currencies/exchange-rates/lookup?from_currency=USD&to_currency=EUR&as_of_date=2026-12-10",
            org_id
        ),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(inv_lookup["is_inverse"], true);

    // Currency conversion endpoint (1000 EUR -> 1100.00 USD)
    let (st, conv) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/currencies/convert", org_id),
        Some(&token_a),
        Some(json!({
            "amount": "1000.00",
            "from_currency": "EUR",
            "to_currency": "USD",
            "as_of_date": "2026-12-10"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(conv["converted_amount"], "1100.00");

    // 5. Create & post a EUR journal without specifying exchange_rate -> auto-resolved to 1.10
    let (st, je) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals", org_id),
        Some(&token_a),
        Some(json!({
            "transaction_date": "2026-12-10",
            "currency_code": "EUR",
            "description": "EUR invoice to European client",
            "lines": [
                { "account_id": ar_id, "debit_amount": "1000.00", "credit_amount": "0.00" },
                { "account_id": rev_id, "debit_amount": "0.00", "credit_amount": "1000.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(je["currency_code"], "EUR");
    assert_eq!(je["exchange_rate"], "1.1000000000");
    assert_eq!(je["exchange_rate_source"], "ecb");
    assert_eq!(je["total_debit"], "1100.0000");
    assert_eq!(je["lines"][0]["debit_amount"], "1000.0000");
    assert_eq!(je["lines"][0]["functional_debit"], "1100.0000");
    let je_id = je["id"].as_str().unwrap().to_string();

    send_json(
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
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals/{}/post", org_id, je_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 6. Add a newer closing rate (1.1500 on 2026-12-31) -> historical posted JE keeps 1.1000!
    let (st, _) = mcp_call(
        &app,
        &token_a,
        1,
        "currency_update_exchange_rate",
        json!({
            "organization_id": org_id,
            "from_currency": "EUR",
            "to_currency": "USD",
            "rate": "1.1500",
            "effective_date": "2026-12-31",
            "rate_type": "closing",
            "source": "yearend"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, je_after) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/journals/{}", org_id, je_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(je_after["exchange_rate"], "1.1000000000");

    // 7. Run FX revaluation via MCP at 1.1500 -> unrealized gain on 1000 EUR AR = +50.00 USD
    let (st, reval_res) = mcp_call(
        &app,
        &token_a,
        2,
        "currency_revaluation",
        json!({
            "organization_id": org_id,
            "foreign_currency": "EUR",
            "revaluation_date": "2026-12-31"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rv = &reval_res["result"]["structuredContent"];
    assert_eq!(rv["unrealized_gain_loss"], "50.0000");
    assert!(rv["journal_entry_id"].is_string());

    // Trial Balance remains strictly balanced after FX revaluation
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
    assert_eq!(tb["total_debits"], "1150.0000");
    assert_eq!(tb["total_credits"], "1150.0000");

    // 8. MCP currency_get_exchange_rate & currency_convert
    let (_, mcp_rate) = mcp_call(
        &app,
        &token_a,
        3,
        "currency_get_exchange_rate",
        json!({
            "organization_id": org_id,
            "from_currency": "EUR",
            "to_currency": "USD",
            "as_of_date": "2026-12-31"
        }),
    )
    .await;
    assert_eq!(
        mcp_rate["result"]["structuredContent"]["rate"],
        "1.1500000000"
    );

    let (_, mcp_conv) = mcp_call(
        &app,
        &token_a,
        4,
        "currency_convert",
        json!({
            "organization_id": org_id,
            "amount": "200.00",
            "from_currency": "EUR",
            "to_currency": "USD",
            "as_of_date": "2026-12-31"
        }),
    )
    .await;
    assert_eq!(
        mcp_conv["result"]["structuredContent"]["converted_amount"],
        "230.00"
    );

    // 9. Tenant B isolation & Read-Only RBAC rejection
    let (st, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/currencies/exchange-rates", org_id),
        Some(&token_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let ro_email = unique_email("fx_ro");
    send_json(
        &app,
        "POST",
        "/api/v1/tenants/current/users",
        Some(&token_a),
        Some(json!({
            "email": ro_email,
            "full_name": "FX RO",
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
        &format!("/api/v1/organizations/{}/currencies/exchange-rates", org_id),
        Some(token_ro),
        Some(json!({
            "from_currency": "EUR",
            "to_currency": "USD",
            "rate": "1.20",
            "effective_date": "2026-12-31"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
}
