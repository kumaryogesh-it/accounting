mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use common::{register_tenant_admin, send_json, setup_test_app, test_db_url};

async fn mcp_call_with_header(
    app: &axum::Router,
    header_name: &str,
    header_value: &str,
    id: i64,
    method: &str,
    params: Value,
) -> (StatusCode, Value) {
    let body = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params
    });
    let req = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("content-type", "application/json")
        .header(header_name, header_value)
        .body(Body::from(body.to_string()))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let parsed = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, parsed)
}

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
    assert_eq!(res_list["result"]["resources"].as_array().unwrap().len(), 4);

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

#[tokio::test]
async fn test_mcp_full_platform_parity_header_auth_and_scoped_discovery() {
    let (app, _pool) = setup_test_app().await;
    let (jwt, _, _) = register_tenant_admin(&app, "mcp_parity", "MCP Parity Corp").await;

    // Issue a master full-scope MCP token via REST first, then control everything else purely via MCP
    let (st, master_res) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&jwt),
        Some(json!({
            "name": "External Integration Master",
            "scopes": ["*"],
            "is_service_account": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let master_tok = master_res["plaintext_token"].as_str().unwrap().to_string();

    async fn call_ok(app: &axum::Router, tok: &str, id: i64, tool: &str, args: Value) -> Value {
        let (st, res) = mcp_call(
            app,
            Some(tok),
            id,
            "tools/call",
            json!({ "name": tool, "arguments": args }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "tool {} HTTP status: {:?}", tool, res);
        assert!(
            res.get("error").is_none(),
            "tool {} returned MCP error: {:?}",
            tool,
            res["error"]
        );
        res["result"]["structuredContent"].clone()
    }

    // 1. Header authentication compatibility (`X-MCP-Token` & `X-API-Key`) + invalid rejection
    let (st, x_tok_res) = mcp_call_with_header(
        &app,
        "X-MCP-Token",
        &master_tok,
        101,
        "tools/call",
        json!({ "name": "auth_me", "arguments": {} }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        x_tok_res["result"]["structuredContent"]["tenant"]["name"],
        "MCP Parity Corp"
    );

    let (st, x_api_res) = mcp_call_with_header(
        &app,
        "X-API-Key",
        &master_tok,
        102,
        "tools/call",
        json!({ "name": "rbac_role_list", "arguments": {} }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(!x_api_res["result"]["structuredContent"]
        .as_array()
        .unwrap()
        .is_empty());

    let (st, bad_key) = mcp_call_with_header(
        &app,
        "X-API-Key",
        "mcp_invalid_secret_key",
        103,
        "tools/call",
        json!({ "name": "auth_me", "arguments": {} }),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(bad_key["error"]["code"], -32001);

    // 2. Identity, User Preferences, Tenant Members, RBAC & MCP Token lifecycle over MCP
    let upd_pref = call_ok(
        &app,
        &master_tok,
        104,
        "user_preferences_update",
        json!({ "preferred_language": "fr" }),
    )
    .await;
    assert_eq!(upd_pref["preferred_language"], "fr");

    let perms = call_ok(&app, &master_tok, 105, "rbac_permission_list", json!({})).await;
    assert!(perms.as_array().unwrap().len() >= 30);

    let new_member = call_ok(
        &app,
        &master_tok,
        106,
        "tenant_member_add",
        json!({
            "email": "ext_auditor@mcpparity.com",
            "full_name": "External Auditor",
            "password": "Password123!",
            "role_slug": "auditor"
        }),
    )
    .await;
    assert_eq!(new_member["role_slug"], "auditor");

    let members = call_ok(&app, &master_tok, 107, "tenant_member_list", json!({})).await;
    assert_eq!(members.as_array().unwrap().len(), 2);

    // Create two orgs via MCP so we can verify org-restricted token isolation
    let org_a = call_ok(
        &app,
        &master_tok,
        108,
        "organization_create",
        json!({
            "name": "India Unit",
            "code": "IND-A",
            "legal_name": "India Unit Pvt Ltd",
            "country_code": "IN",
            "functional_currency": "INR",
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        }),
    )
    .await;
    let org_a_id = org_a["id"].as_str().unwrap().to_string();

    let org_b = call_ok(
        &app,
        &master_tok,
        109,
        "organization_create",
        json!({
            "name": "US Unit",
            "code": "US-B",
            "legal_name": "US Unit Inc",
            "country_code": "US",
            "functional_currency": "USD",
            "coa_template": "us_gaap_standard",
            "generate_fiscal_year": 2026
        }),
    )
    .await;
    let org_b_id = org_b["id"].as_str().unwrap().to_string();

    // Issue a narrow, org-A-locked MCP token USING MCP ITSELF!
    let scoped_create = call_ok(
        &app,
        &master_tok,
        110,
        "mcp_token_create",
        json!({
            "name": "OrgA Ledger Reader",
            "scopes": ["tenant:read", "ledger:read"],
            "allowed_organization_ids": [org_a_id],
            "is_service_account": true,
            "expires_in_days": 30
        }),
    )
    .await;
    let scoped_tok = scoped_create["plaintext_token"]
        .as_str()
        .unwrap()
        .to_string();
    let scoped_id = scoped_create["token"]["id"].as_str().unwrap().to_string();

    let listed_tokens = call_ok(&app, &master_tok, 111, "mcp_token_list", json!({})).await;
    assert_eq!(listed_tokens.as_array().unwrap().len(), 2);

    // Authenticated tools/list MUST filter to ONLY tools matching ["tenant:read", "ledger:read"]
    let (st, scoped_tools) = mcp_call(&app, Some(&scoped_tok), 112, "tools/list", json!({})).await;
    assert_eq!(st, StatusCode::OK);
    let scoped_names: Vec<&str> = scoped_tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(scoped_names.contains(&"ledger_summary"));
    assert!(scoped_names.contains(&"auth_me"));
    assert!(!scoped_names.contains(&"journal_post"));
    assert!(!scoped_names.contains(&"mcp_token_create"));

    // Read new MCP resources cleanly
    let (st, sess_res) = mcp_call(
        &app,
        Some(&scoped_tok),
        113,
        "resources/read",
        json!({ "uri": "accounting://session/permissions" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(sess_res["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains("OrgA Ledger Reader"));

    // Allowed org succeeds; disallowed org & out-of-scope tool blocked with -32003 before dispatch
    let summary_a = call_ok(
        &app,
        &scoped_tok,
        114,
        "ledger_summary",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    assert_eq!(summary_a["currency_code"], "INR");

    let (st, denied_org) = mcp_call(
        &app,
        Some(&scoped_tok),
        115,
        "tools/call",
        json!({ "name": "ledger_summary", "arguments": { "organization_id": org_b_id } }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(denied_org["error"]["code"], -32003);

    let (st, denied_scope) = mcp_call(
        &app,
        Some(&scoped_tok),
        116,
        "tools/call",
        json!({ "name": "organization_create", "arguments": {
            "name": "Nope", "code": "NOPE", "legal_name": "Nope", "country_code": "US", "functional_currency": "USD"
        } }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(denied_scope["error"]["code"], -32003);

    // Revoke scoped token via MCP tool & verify rejection
    let rev = call_ok(
        &app,
        &master_tok,
        117,
        "mcp_token_revoke",
        json!({ "token_id": scoped_id }),
    )
    .await;
    assert_eq!(rev["revoked"], true);
    let (st, rev_err) = mcp_call(
        &app,
        Some(&scoped_tok),
        118,
        "tools/call",
        json!({ "name": "auth_me", "arguments": {} }),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(rev_err["error"]["code"], -32001);

    // 3. Exercise all newly added parity MCP tools end-to-end on Org A
    let accounts = call_ok(
        &app,
        &master_tok,
        119,
        "account_list",
        json!({ "organization_id": org_a_id, "per_page": 100 }),
    )
    .await;
    let acct_arr = accounts["items"].as_array().unwrap();
    let find_acct = |code: &str| {
        acct_arr.iter().find(|a| a["code"] == code).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let cash_id = find_acct("1010");
    let inv_acct_id = find_acct("1200");
    let ar_id = find_acct("1100");
    let rev_id = find_acct("4010");
    let cogs_id = find_acct("5010");
    let exp_id = find_acct("6020");

    let rates = call_ok(
        &app,
        &master_tok,
        120,
        "currency_exchange_rate_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    assert!(rates.is_array());
    let revals = call_ok(
        &app,
        &master_tok,
        121,
        "currency_revaluation_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    assert!(revals.is_array());

    // Customer + Supplier + Inventory Item
    let cust = call_ok(
        &app,
        &master_tok,
        122,
        "customer_create",
        json!({ "organization_id": org_a_id, "code": "MCP-C1", "name": "Acme India", "receivable_account_id": ar_id }),
    )
    .await;
    let cust_id = cust["id"].as_str().unwrap().to_string();

    let sup = call_ok(
        &app,
        &master_tok,
        123,
        "supplier_create",
        json!({ "organization_id": org_a_id, "code": "MCP-S1", "name": "Vendor India", "tax_id": "27AABCU9603R1ZM" }),
    )
    .await;
    let sup_id = sup["id"].as_str().unwrap().to_string();

    let item = call_ok(
        &app,
        &master_tok,
        124,
        "inventory_item_create",
        json!({
            "organization_id": org_a_id,
            "sku": "SKU-MCP-1",
            "name": "Server Unit",
            "sale_price": "500.00",
            "inventory_account_id": inv_acct_id,
            "cogs_account_id": cogs_id
        }),
    )
    .await;
    let item_id = item["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        125,
        "inventory_movement_record",
        json!({
            "organization_id": org_a_id,
            "item_id": item_id,
            "movement_type": "opening_balance",
            "movement_date": "2026-09-01",
            "quantity": "10",
            "unit_cost": "100.00"
        }),
    )
    .await;

    // Quote get, Purchase Order get & cancel, Credit Note get & void
    let quote = call_ok(
        &app,
        &master_tok,
        126,
        "quote_create",
        json!({
            "organization_id": org_a_id,
            "payload": {
                "customer_id": cust_id,
                "issue_date": "2026-09-05",
                "lines": [{ "description": "Consulting", "revenue_account_id": rev_id, "quantity": "1", "unit_price": "1000.00", "tax_rate": "0" }]
            }
        }),
    )
    .await;
    let quote_id = quote["quote"]["id"].as_str().unwrap().to_string();
    let quote_fetched = call_ok(
        &app,
        &master_tok,
        127,
        "quote_get",
        json!({ "organization_id": org_a_id, "quote_id": quote_id }),
    )
    .await;
    assert_eq!(quote_fetched["quote"]["id"], quote_id);

    let po = call_ok(
        &app,
        &master_tok,
        128,
        "purchase_order_create",
        json!({
            "organization_id": org_a_id,
            "payload": {
                "supplier_id": sup_id,
                "issue_date": "2026-09-05",
                "lines": [{ "description": "Hardware", "expense_account_id": exp_id, "quantity": "1", "unit_price": "500.00", "tax_rate": "0" }]
            }
        }),
    )
    .await;
    let po_id = po["purchase_order"]["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        129,
        "purchase_order_get",
        json!({ "organization_id": org_a_id, "purchase_order_id": po_id }),
    )
    .await;
    let po_cancelled = call_ok(
        &app,
        &master_tok,
        130,
        "purchase_order_cancel",
        json!({ "organization_id": org_a_id, "purchase_order_id": po_id }),
    )
    .await;
    assert_eq!(po_cancelled["purchase_order"]["status"], "cancelled");

    let cn = call_ok(
        &app,
        &master_tok,
        131,
        "credit_note_create",
        json!({
            "organization_id": org_a_id,
            "payload": {
                "credit_type": "sales_credit",
                "customer_id": cust_id,
                "issue_date": "2026-09-06",
                "lines": [{ "description": "Allowance", "account_id": rev_id, "quantity": "1", "unit_price": "50.00", "tax_rate": "0" }]
            }
        }),
    )
    .await;
    let cn_id = cn["credit_note"]["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        132,
        "credit_note_get",
        json!({ "organization_id": org_a_id, "credit_note_id": cn_id }),
    )
    .await;
    let cn_voided = call_ok(
        &app,
        &master_tok,
        133,
        "credit_note_void",
        json!({ "organization_id": org_a_id, "credit_note_id": cn_id }),
    )
    .await;
    assert_eq!(cn_voided["credit_note"]["status"], "void");

    // Bank rule create/list/delete + Recurring template delete
    let rule = call_ok(
        &app,
        &master_tok,
        134,
        "bank_rule_create",
        json!({
            "organization_id": org_a_id,
            "name": "Temp Rule",
            "match_value": "AWS",
            "target_account_id": exp_id
        }),
    )
    .await;
    let rule_id = rule["id"].as_str().unwrap().to_string();
    let del_rule = call_ok(
        &app,
        &master_tok,
        135,
        "bank_rule_delete",
        json!({ "organization_id": org_a_id, "rule_id": rule_id }),
    )
    .await;
    assert_eq!(del_rule["deleted"], true);

    let rtmpl = call_ok(
        &app,
        &master_tok,
        136,
        "recurring_template_create",
        json!({
            "organization_id": org_a_id,
            "payload": {
                "name": "Temp Sub",
                "template_type": "invoice",
                "customer_id": cust_id,
                "frequency": "monthly",
                "start_date": "2026-09-01",
                "lines": [{ "description": "Hosting", "account_id": rev_id, "quantity": "1", "unit_price": "100.00" }]
            }
        }),
    )
    .await;
    let rtmpl_id = rtmpl["id"].as_str().unwrap().to_string();
    let del_rtmpl = call_ok(
        &app,
        &master_tok,
        137,
        "recurring_template_delete",
        json!({ "organization_id": org_a_id, "template_id": rtmpl_id }),
    )
    .await;
    assert_eq!(del_rtmpl["deleted"], true);

    // Fixed Asset get, Budget get, Tax code get, Tax return get, Audit pack export
    let asset = call_ok(
        &app,
        &master_tok,
        138,
        "fixed_asset_register",
        json!({
            "organization_id": org_a_id,
            "payload": {
                "asset_code": "FA-MCP-1",
                "name": "Workstation",
                "category": "IT Equipment",
                "purchase_date": "2026-09-01",
                "purchase_cost": "1200.00",
                "salvage_value": "0",
                "useful_life_months": 12
            }
        }),
    )
    .await;
    let asset_id = asset["asset"]["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        139,
        "fixed_asset_get",
        json!({ "organization_id": org_a_id, "asset_id": asset_id }),
    )
    .await;

    let budget = call_ok(
        &app,
        &master_tok,
        140,
        "budget_create",
        json!({
            "organization_id": org_a_id,
            "payload": {
                "name": "FY2026 Ops",
                "fiscal_year": 2026,
                "lines": [{ "account_id": exp_id, "month_index": 1, "budget_amount": "1000.00" }]
            }
        }),
    )
    .await;
    let budget_id = budget["budget"]["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        141,
        "budget_get",
        json!({ "organization_id": org_a_id, "budget_id": budget_id }),
    )
    .await;

    let _ = call_ok(
        &app,
        &master_tok,
        142,
        "tax_bootstrap_country",
        json!({ "organization_id": org_a_id, "country_code": "IN" }),
    )
    .await;
    let listed_taxes = call_ok(
        &app,
        &master_tok,
        1420,
        "tax_code_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    let tax_id = listed_taxes["codes"][0]["tax_code"]["id"]
        .as_str()
        .or_else(|| listed_taxes["codes"][0]["id"].as_str())
        .unwrap()
        .to_string();
    call_ok(
        &app,
        &master_tok,
        143,
        "tax_code_get",
        json!({ "organization_id": org_a_id, "tax_id": tax_id }),
    )
    .await;
    let tret = call_ok(
        &app,
        &master_tok,
        144,
        "tax_return_generate",
        json!({ "organization_id": org_a_id, "period_start": "2026-09-01", "period_end": "2026-09-30" }),
    )
    .await;
    let ret_id = tret["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        145,
        "tax_return_get",
        json!({ "organization_id": org_a_id, "return_id": ret_id }),
    )
    .await;

    let audit_pack = call_ok(
        &app,
        &master_tok,
        146,
        "audit_pack_export",
        json!({ "organization_id": org_a_id, "format": "json" }),
    )
    .await;
    assert_eq!(audit_pack["encoding"], "utf-8");

    // Controls & Operations parity: Tags, CSV preview, Price Lists, Inventory Adj list, Expense Claims list & reimburse
    let tag = call_ok(
        &app,
        &master_tok,
        147,
        "reporting_tag_create",
        json!({ "organization_id": org_a_id, "payload": { "name": "Branch", "initial_values": [{ "code": "BLR", "label": "Bengaluru" }] } }),
    )
    .await;
    let tag_id = tag["tag"]["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        148,
        "reporting_tag_value_add",
        json!({ "organization_id": org_a_id, "tag_id": tag_id, "payload": { "code": "MUM", "label": "Mumbai" } }),
    )
    .await;

    let csv_prev = call_ok(
        &app,
        &master_tok,
        149,
        "csv_import_preview",
        json!({ "organization_id": org_a_id, "payload": { "entity_type": "customers", "csv_content": "code,name\nCSV-1,Sample Co" } }),
    )
    .await;
    assert_eq!(csv_prev["ready_count"], 1);

    let pl = call_ok(
        &app,
        &master_tok,
        150,
        "price_list_create",
        json!({ "organization_id": org_a_id, "payload": { "name": "VIP 10%", "pricing_mode": "percentage", "markup_percent": "-10", "items": [] } }),
    )
    .await;
    let pl_id = pl["price_list"]["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        151,
        "price_list_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    let resolved = call_ok(
        &app,
        &master_tok,
        152,
        "price_list_item_resolve",
        json!({ "organization_id": org_a_id, "price_list_id": pl_id, "item_id": item_id }),
    )
    .await;
    assert!(resolved["effective_rate"]
        .as_str()
        .unwrap()
        .starts_with("450."));

    call_ok(
        &app,
        &master_tok,
        153,
        "inventory_adjustment_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;

    let exp = call_ok(
        &app,
        &master_tok,
        154,
        "expense_claim_create",
        json!({
            "organization_id": org_a_id,
            "payload": {
                "employee_name": "Neha",
                "expense_date": "2026-09-10",
                "lines": [{ "description": "Travel", "amount": "250.00", "expense_account_id": exp_id }]
            }
        }),
    )
    .await;
    let claim_id = exp["claim"]["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        155,
        "expense_claim_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    call_ok(
        &app,
        &master_tok,
        156,
        "expense_claim_approve",
        json!({ "organization_id": org_a_id, "claim_id": claim_id }),
    )
    .await;
    let reimb = call_ok(
        &app,
        &master_tok,
        157,
        "expense_claim_reimburse",
        json!({ "organization_id": org_a_id, "claim_id": claim_id, "payload": { "payment_date": "2026-09-12", "cash_account_id": cash_id } }),
    )
    .await;
    assert_eq!(reimb["claim"]["status"], "reimbursed");

    // Projects, Sales Orders, Delivery Challans, Retainers, Portals, Scheduled Reports, India TDS/GSTR2B/eInvoice
    let proj = call_ok(
        &app,
        &master_tok,
        158,
        "project_create",
        json!({ "organization_id": org_a_id, "payload": { "code": "PRJ-MCP", "name": "ERP Rollout", "customer_id": cust_id, "hourly_rate": "100.00" } }),
    )
    .await;
    let proj_id = proj["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        159,
        "project_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    call_ok(
        &app,
        &master_tok,
        160,
        "time_entry_log",
        json!({ "organization_id": org_a_id, "project_id": proj_id, "payload": { "task_name": "Setup", "staff_name": "Dev", "work_date": "2026-09-11", "hours": "3" } }),
    )
    .await;
    call_ok(
        &app,
        &master_tok,
        161,
        "time_entry_list",
        json!({ "organization_id": org_a_id, "project_id": proj_id }),
    )
    .await;
    call_ok(
        &app,
        &master_tok,
        162,
        "project_profitability_get",
        json!({ "organization_id": org_a_id, "project_id": proj_id }),
    )
    .await;

    let so = call_ok(
        &app,
        &master_tok,
        163,
        "sales_order_create",
        json!({ "organization_id": org_a_id, "payload": { "customer_id": cust_id, "order_date": "2026-09-11", "lines": [{ "description": "Server", "revenue_account_id": rev_id, "quantity": "2", "unit_price": "500.00", "tax_rate": "0" }] } }),
    )
    .await;
    let so_id = so["sales_order"]["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        164,
        "sales_order_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    let so_conf = call_ok(
        &app,
        &master_tok,
        165,
        "sales_order_confirm",
        json!({ "organization_id": org_a_id, "sales_order_id": so_id }),
    )
    .await;
    assert_eq!(so_conf["sales_order"]["status"], "confirmed");

    let ch = call_ok(
        &app,
        &master_tok,
        166,
        "delivery_challan_create",
        json!({ "organization_id": org_a_id, "payload": { "customer_id": cust_id, "challan_date": "2026-09-11", "lines": [{ "inventory_item_id": item_id, "description": "Server", "quantity": "2", "unit_rate": "500.00", "revenue_account_id": rev_id }] } }),
    )
    .await;
    let ch_id = ch["challan"]["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        167,
        "delivery_challan_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    let ch_disp = call_ok(
        &app,
        &master_tok,
        168,
        "delivery_challan_dispatch",
        json!({ "organization_id": org_a_id, "challan_id": ch_id }),
    )
    .await;
    assert_eq!(ch_disp["challan"]["status"], "dispatched");
    let ch_inv = call_ok(
        &app,
        &master_tok,
        169,
        "delivery_challan_convert",
        json!({ "organization_id": org_a_id, "challan_id": ch_id }),
    )
    .await;
    assert!(!ch_inv["id"].as_str().unwrap().is_empty());

    call_ok(
        &app,
        &master_tok,
        170,
        "retainer_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    call_ok(
        &app,
        &master_tok,
        171,
        "workflow_rule_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    call_ok(
        &app,
        &master_tok,
        172,
        "scheduled_report_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    call_ok(
        &app,
        &master_tok,
        173,
        "scheduled_report_run_due",
        json!({ "organization_id": org_a_id, "as_of_date": "2026-09-30" }),
    )
    .await;

    let pt = call_ok(
        &app,
        &master_tok,
        174,
        "portal_token_create",
        json!({ "organization_id": org_a_id, "payload": { "portal_type": "customer", "customer_id": cust_id, "label": "Acme Portal" } }),
    )
    .await;
    let pt_id = pt["record"]["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        175,
        "portal_token_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    let pt_rev = call_ok(
        &app,
        &master_tok,
        176,
        "portal_token_revoke",
        json!({ "organization_id": org_a_id, "token_id": pt_id }),
    )
    .await;
    assert_eq!(pt_rev["revoked"], true);

    let tds_secs = call_ok(&app, &master_tok, 177, "india_tds_section_list", json!({})).await;
    assert!(!tds_secs.as_array().unwrap().is_empty());
    let tds = call_ok(
        &app,
        &master_tok,
        178,
        "india_tds_deduct",
        json!({ "organization_id": org_a_id, "payload": { "section_code": "194J", "supplier_id": sup_id, "deduction_date": "2026-09-14", "gross_amount": "10000.00", "tds_rate": "10" } }),
    )
    .await;
    let tds_id = tds["id"].as_str().unwrap().to_string();
    call_ok(
        &app,
        &master_tok,
        179,
        "india_tds_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    let tds_dep = call_ok(
        &app,
        &master_tok,
        180,
        "india_tds_challan_deposit",
        json!({ "organization_id": org_a_id, "tds_id": tds_id, "payload": { "challan_number": "ITNS-MCP-1", "deposit_date": "2026-09-15", "cash_account_id": cash_id } }),
    )
    .await;
    assert_eq!(tds_dep["status"], "deposited");
    call_ok(
        &app,
        &master_tok,
        181,
        "india_gstr2b_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
    call_ok(
        &app,
        &master_tok,
        182,
        "india_einvoice_list",
        json!({ "organization_id": org_a_id }),
    )
    .await;
}
