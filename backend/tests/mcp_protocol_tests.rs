mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use axum::http::StatusCode;
use serde_json::{json, Value};

use common::{register_tenant_admin, send_json, setup_test_app, test_db_url};

async fn mcp_call(
    app: &axum::Router,
    token: Option<&str>,
    id: i64,
    method: &str,
    params: Value,
) -> (StatusCode, Value) {
    send_json(
        app,
        "POST",
        "/mcp",
        token,
        Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        })),
    )
    .await
}

#[tokio::test]
async fn test_all_mcp_tools_resources_prompts_and_error_handling() {
    let (app, pool) = setup_test_app().await;
    let (jwt, _, _) = register_tenant_admin(&app, "mcp_full", "MCP Full Tenant").await;

    // 1. Protocol handshake, ping, notifications, invalid requests
    let (st, init) = mcp_call(&app, None, 1, "initialize", json!({})).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        init["result"]["serverInfo"]["name"],
        "accounting-platform-mcp"
    );

    let (st, ping) = mcp_call(&app, None, 2, "ping", json!({})).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ping["result"], json!({}));

    let (st, unknown) = mcp_call(&app, None, 3, "nonexistent/method", json!({})).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(unknown["error"]["code"], -32601);

    let (st, bad_ver) = send_json(
        &app,
        "POST",
        "/mcp",
        None,
        Some(json!({ "jsonrpc": "1.0", "id": 4, "method": "ping" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bad_ver["error"]["code"], -32600);

    // Unauthenticated tools/call & resources/read -> -32001
    let (_, unauth_tool) =
        mcp_call(&app, None, 5, "tools/call", json!({ "name": "tenant_get" })).await;
    assert_eq!(unauth_tool["error"]["code"], -32001);
    let (_, unauth_res) = mcp_call(
        &app,
        None,
        6,
        "resources/read",
        json!({ "uri": "accounting://tenant/current" }),
    )
    .await;
    assert_eq!(unauth_res["error"]["code"], -32001);

    // 2. Discovery: tools/list, resources/list, prompts/list, prompts/get
    let (_, tools_res) = mcp_call(&app, None, 7, "tools/list", json!({})).await;
    let tool_names: Vec<&str> = tools_res["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    for expected in [
        "tenant_get",
        "tenant_update",
        "organization_list",
        "organization_get",
        "organization_create",
        "organization_update",
        "organization_archive",
        "organization_settings_get",
        "organization_settings_update",
        "currency_list",
        "audit_log_list",
    ] {
        assert!(tool_names.contains(&expected), "Missing tool {}", expected);
    }

    let (_, res_list) = mcp_call(&app, None, 8, "resources/list", json!({})).await;
    assert_eq!(res_list["result"]["resources"].as_array().unwrap().len(), 2);

    let (_, prompt_list) = mcp_call(&app, None, 9, "prompts/list", json!({})).await;
    assert_eq!(
        prompt_list["result"]["prompts"][0]["name"],
        "onboard_organization"
    );

    let (_, prompt_get) = mcp_call(
        &app,
        None,
        10,
        "prompts/get",
        json!({ "name": "onboard_organization", "arguments": { "country_code": "AE", "functional_currency": "AED" } }),
    )
    .await;
    assert!(prompt_get["result"]["messages"][0]["content"]["text"]
        .as_str()
        .unwrap()
        .contains("AED"));

    // 3. Issue full-scope MCP token
    let (st, tok_res) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&jwt),
        Some(json!({
            "name": "Complete MCP Runner",
            "scopes": ["*"],
            "is_service_account": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let mcp_tok = tok_res["plaintext_token"].as_str().unwrap().to_string();
    let mcp_tok_id = tok_res["token"]["id"].as_str().unwrap().to_string();

    // 4. Exercise EVERY MCP tool via tools/call
    // tenant_get & tenant_update
    let (_, t_get) = mcp_call(
        &app,
        Some(&mcp_tok),
        11,
        "tools/call",
        json!({ "name": "tenant_get", "arguments": {} }),
    )
    .await;
    assert_eq!(
        t_get["result"]["structuredContent"]["name"],
        "MCP Full Tenant"
    );

    let (_, t_upd) = mcp_call(
        &app,
        Some(&mcp_tok),
        12,
        "tools/call",
        json!({ "name": "tenant_update", "arguments": { "name": "MCP Updated Tenant" } }),
    )
    .await;
    assert_eq!(
        t_upd["result"]["structuredContent"]["name"],
        "MCP Updated Tenant"
    );

    // currency_list
    let (_, ccy_list) = mcp_call(
        &app,
        Some(&mcp_tok),
        13,
        "tools/call",
        json!({ "name": "currency_list", "arguments": {} }),
    )
    .await;
    assert!(
        ccy_list["result"]["structuredContent"]
            .as_array()
            .unwrap()
            .len()
            >= 10
    );

    // organization_create
    let (_, o_create) = mcp_call(
        &app,
        Some(&mcp_tok),
        14,
        "tools/call",
        json!({
            "name": "organization_create",
            "arguments": {
                "name": "MCP UAE LLC",
                "code": "MCP-UAE",
                "legal_name": "MCP UAE Trading LLC",
                "country_code": "AE",
                "functional_currency": "AED"
            }
        }),
    )
    .await;
    let org_id = o_create["result"]["structuredContent"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // organization_list
    let (_, o_list) = mcp_call(
        &app,
        Some(&mcp_tok),
        15,
        "tools/call",
        json!({ "name": "organization_list", "arguments": { "status": "active" } }),
    )
    .await;
    assert_eq!(o_list["result"]["structuredContent"]["total"], 1);

    // organization_get
    let (_, o_get) = mcp_call(
        &app,
        Some(&mcp_tok),
        16,
        "tools/call",
        json!({ "name": "organization_get", "arguments": { "organization_id": org_id } }),
    )
    .await;
    assert_eq!(o_get["result"]["structuredContent"]["code"], "MCP-UAE");

    // organization_update
    let (_, o_upd) = mcp_call(&app, Some(&mcp_tok), 17, "tools/call", json!({ "name": "organization_update", "arguments": { "organization_id": org_id, "name": "MCP UAE Holdings" } })).await;
    assert_eq!(
        o_upd["result"]["structuredContent"]["name"],
        "MCP UAE Holdings"
    );

    // organization_settings_get & organization_settings_update
    let (_, s_get) = mcp_call(
        &app,
        Some(&mcp_tok),
        18,
        "tools/call",
        json!({ "name": "organization_settings_get", "arguments": { "organization_id": org_id } }),
    )
    .await;
    assert_eq!(
        s_get["result"]["structuredContent"]["accounting_basis"],
        "accrual"
    );

    let (_, s_upd) = mcp_call(
        &app,
        Some(&mcp_tok),
        19,
        "tools/call",
        json!({
            "name": "organization_settings_update",
            "arguments": { "organization_id": org_id, "timezone": "Asia/Dubai", "fiscal_year_start_month": 4 }
        }),
    )
    .await;
    assert_eq!(
        s_upd["result"]["structuredContent"]["timezone"],
        "Asia/Dubai"
    );

    // resources/read
    let (_, r_tenant) = mcp_call(
        &app,
        Some(&mcp_tok),
        20,
        "resources/read",
        json!({ "uri": "accounting://tenant/current" }),
    )
    .await;
    assert!(r_tenant["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains("MCP Updated Tenant"));

    let (_, r_orgs) = mcp_call(
        &app,
        Some(&mcp_tok),
        21,
        "resources/read",
        json!({ "uri": "accounting://organizations" }),
    )
    .await;
    assert!(r_orgs["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains("MCP UAE Holdings"));

    // organization_archive
    let (_, o_arch) = mcp_call(
        &app,
        Some(&mcp_tok),
        22,
        "tools/call",
        json!({ "name": "organization_archive", "arguments": { "organization_id": org_id } }),
    )
    .await;
    assert_eq!(o_arch["result"]["structuredContent"]["status"], "archived");

    // audit_log_list
    let (_, a_list) = mcp_call(
        &app,
        Some(&mcp_tok),
        23,
        "tools/call",
        json!({ "name": "audit_log_list", "arguments": { "source_interface": "mcp_http" } }),
    )
    .await;
    assert!(
        a_list["result"]["structuredContent"]["total"]
            .as_i64()
            .unwrap()
            >= 5
    );

    // 4b. Narrow-scoped MCP token: allowed_organization_ids + permission scope check
    let (_, org2_create) = mcp_call(
        &app,
        Some(&mcp_tok),
        231,
        "tools/call",
        json!({
            "name": "organization_create",
            "arguments": {
                "name": "Second Entity",
                "code": "SEC-1",
                "legal_name": "Second Entity LLC",
                "country_code": "US",
                "functional_currency": "USD"
            }
        }),
    )
    .await;
    let org2_id = org2_create["result"]["structuredContent"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (st, narrow_res) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&jwt),
        Some(json!({
            "name": "Org1 ReadOnly Scope",
            "scopes": ["organization:list", "organization:read"],
            "allowed_organization_ids": [org_id]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let narrow_tok = narrow_res["plaintext_token"].as_str().unwrap().to_string();

    let (_, ok_org1) = mcp_call(
        &app,
        Some(&narrow_tok),
        232,
        "tools/call",
        json!({ "name": "organization_get", "arguments": { "organization_id": org_id } }),
    )
    .await;
    assert!(ok_org1["error"].is_null());

    let (_, denied_org2) = mcp_call(
        &app,
        Some(&narrow_tok),
        233,
        "tools/call",
        json!({ "name": "organization_get", "arguments": { "organization_id": org2_id } }),
    )
    .await;
    assert_eq!(denied_org2["error"]["code"], -32003);

    let (_, denied_create) = mcp_call(
        &app,
        Some(&narrow_tok),
        234,
        "tools/call",
        json!({
            "name": "organization_create",
            "arguments": {
                "name": "Blocked",
                "code": "BLK",
                "legal_name": "Blocked LLC",
                "country_code": "US",
                "functional_currency": "USD"
            }
        }),
    )
    .await;
    assert_eq!(denied_create["error"]["code"], -32003);

    // 5. Expired MCP token rejected (-32001)
    let (st, exp_tok_res) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&jwt),
        Some(json!({
            "name": "Soon Expired",
            "scopes": ["tenant:read"],
            "expires_in_days": 1
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let exp_tok = exp_tok_res["plaintext_token"].as_str().unwrap().to_string();
    let exp_tok_id = uuid::Uuid::parse_str(exp_tok_res["token"]["id"].as_str().unwrap()).unwrap();
    sqlx::query("UPDATE mcp_tokens SET expires_at = NOW() - INTERVAL '1 hour' WHERE id = $1")
        .bind(exp_tok_id)
        .execute(&pool)
        .await
        .unwrap();

    let (st, exp_call) = mcp_call(
        &app,
        Some(&exp_tok),
        24,
        "tools/call",
        json!({ "name": "tenant_get", "arguments": {} }),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(exp_call["error"]["code"], -32001);

    // 6. Revoke mcp_tok & verify rejection
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/mcp-tokens/{}/revoke", mcp_tok_id),
        Some(&jwt),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);

    let (st, rev_call) = mcp_call(
        &app,
        Some(&mcp_tok),
        25,
        "tools/call",
        json!({ "name": "tenant_get", "arguments": {} }),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(rev_call["error"]["code"], -32001);
}

#[tokio::test]
async fn test_mcp_stdio_transport_end_to_end() {
    let (app, _pool) = setup_test_app().await;
    let (jwt, _, _) = register_tenant_admin(&app, "stdio_owner", "STDIO Corp").await;

    let (st, tok_res) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&jwt),
        Some(json!({
            "name": "STDIO Agent",
            "scopes": ["tenant:read", "organization:create", "organization:list"],
            "is_service_account": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let mcp_token = tok_res["plaintext_token"].as_str().unwrap().to_string();

    let bin = env!("CARGO_BIN_EXE_accounting-backend");
    let mut child = Command::new(bin)
        .arg("--stdio")
        .arg("--token")
        .arg(&mcp_token)
        .env("DATABASE_URL", test_db_url())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("Failed to spawn accounting-backend --stdio");

    {
        let mut stdin = child.stdin.take().unwrap();
        writeln!(
            stdin,
            "{}",
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} })
        )
        .unwrap();
        writeln!(stdin, "{}", json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "tenant_get", "arguments": {} } })).unwrap();
        writeln!(stdin, "{}", json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "organization_create", "arguments": { "name": "STDIO Entity", "code": "STDIO-1", "legal_name": "STDIO Entity Inc", "country_code": "US", "functional_currency": "USD" } } })).unwrap();
        stdin.flush().unwrap();
    }

    let stdout = child.stdout.take().unwrap();
    let lines: Vec<Value> = BufReader::new(stdout)
        .lines()
        .map(|l| serde_json::from_str(&l.unwrap()).unwrap())
        .collect();

    let status = child.wait().unwrap();
    assert!(status.success());
    assert_eq!(lines.len(), 3);
    assert_eq!(
        lines[0]["result"]["serverInfo"]["name"],
        "accounting-platform-mcp"
    );
    assert_eq!(
        lines[1]["result"]["structuredContent"]["name"],
        "STDIO Corp"
    );
    assert_eq!(lines[2]["result"]["structuredContent"]["code"], "STDIO-1");
}
