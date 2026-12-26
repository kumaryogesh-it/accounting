use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use accounting_backend::{
    api::build_router,
    config::AppConfig,
    database::{create_pool, run_migrations},
    middleware::auth::AppState,
};

async fn setup_test_app() -> (axum::Router, PgPool) {
    let db_url = std::env::var("TEST_DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres@localhost:5432/accounting_test".to_string());
    let config = AppConfig {
        app_env: "test".to_string(),
        host: "127.0.0.1".to_string(),
        port: 0,
        database_url: db_url.clone(),
        database_max_connections: 5,
        jwt_secret: "integration-test-jwt-secret-key-min-32-chars".to_string(),
        jwt_access_ttl_seconds: 900,
        jwt_refresh_ttl_seconds: 604800,
        cors_allowed_origins: vec![],
    };

    let pool = create_pool(&db_url, 5)
        .await
        .expect("Failed to connect to test database");
    run_migrations(&pool)
        .await
        .expect("Failed to run test migrations");

    let app = build_router(
        AppState {
            pool: pool.clone(),
            config: config.clone(),
        },
        &config,
    );

    (app, pool)
}

async fn send_json(
    app: &axum::Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    builder = builder.header(header::CONTENT_TYPE, "application/json");
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {}", t));
    }

    let req_body = match body {
        Some(v) => Body::from(serde_json::to_vec(&v).unwrap()),
        None => Body::empty(),
    };

    let response = app
        .clone()
        .oneshot(builder.body(req_body).unwrap())
        .await
        .unwrap();

    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, json)
}

fn unique_email(prefix: &str) -> String {
    format!("{}_{}@example.com", prefix, Uuid::new_v4().simple())
}

#[tokio::test]
async fn test_health_and_readiness() {
    let (app, _pool) = setup_test_app().await;

    let (status, body) = send_json(&app, "GET", "/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");

    let (status, body) = send_json(&app, "GET", "/ready", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ready");
}

#[tokio::test]
async fn test_auth_tenant_isolation_rbac_and_audit_immutability() {
    let (app, pool) = setup_test_app().await;

    // 1. Register Tenant A Admin
    let email_a = unique_email("admin_a");
    let (status, reg_a) = send_json(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": email_a,
            "password": "Password123!",
            "full_name": "Alice Admin",
            "tenant_name": "Alpha Holdings"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let token_a = reg_a["access_token"].as_str().unwrap().to_string();
    let refresh_a = reg_a["refresh_token"].as_str().unwrap().to_string();

    // Refresh token rotation check
    let (status, refreshed) = send_json(
        &app,
        "POST",
        "/api/v1/auth/refresh",
        None,
        Some(json!({ "refresh_token": refresh_a })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(refreshed["refresh_token"], refresh_a);

    // Reusing old refresh token must fail
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/auth/refresh",
        None,
        Some(json!({ "refresh_token": refresh_a })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 2. Tenant A creates an organization
    let (status, org_a) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "Alpha US Corp",
            "code": "ALPHA-US",
            "legal_name": "Alpha US Corporation",
            "country_code": "US",
            "functional_currency": "USD",
            "accounting_framework": "us_gaap"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let org_a_id = org_a["id"].as_str().unwrap().to_string();

    // 3. Register Tenant B Admin and ensure Tenant B cannot access Tenant A's org
    let email_b = unique_email("admin_b");
    let (status, reg_b) = send_json(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": email_b,
            "password": "Password123!",
            "full_name": "Bob Admin",
            "tenant_name": "Beta Group"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let token_b = reg_b["access_token"].as_str().unwrap().to_string();

    let (status, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}", org_a_id),
        Some(&token_b),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/archive", org_a_id),
        Some(&token_b),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // 4. Add a Read-Only user to Tenant A and verify RBAC denies create/update/audit
    let ro_email = unique_email("reader_a");
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/tenants/current/users",
        Some(&token_a),
        Some(json!({
            "email": ro_email,
            "full_name": "Rita Reader",
            "password": "Password123!",
            "role_slug": "read_only"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, ro_login) = send_json(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": ro_email, "password": "Password123!" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let token_ro = ro_login["access_token"].as_str().unwrap().to_string();

    // Read-only user CAN list & view organizations
    let (status, list_res) =
        send_json(&app, "GET", "/api/v1/organizations", Some(&token_ro), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list_res["total"], 1);

    // Read-only user CANNOT create organizations or read audit logs
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_ro),
        Some(json!({
            "name": "Unauthorized Org",
            "code": "NOPE",
            "legal_name": "Nope LLC",
            "country_code": "US",
            "functional_currency": "USD"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send_json(&app, "GET", "/api/v1/audit-logs", Some(&token_ro), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 5. Verify audit_logs immutability trigger in PostgreSQL
    let update_res =
        sqlx::query("UPDATE audit_logs SET action = 'tampered' WHERE resource_id = $1")
            .bind(Uuid::parse_str(&org_a_id).unwrap())
            .execute(&pool)
            .await;
    assert!(
        update_res.is_err(),
        "audit_logs UPDATE must be blocked by DB trigger"
    );

    let delete_res = sqlx::query("DELETE FROM audit_logs WHERE resource_id = $1")
        .bind(Uuid::parse_str(&org_a_id).unwrap())
        .execute(&pool)
        .await;
    assert!(
        delete_res.is_err(),
        "audit_logs DELETE must be blocked by DB trigger"
    );
}

#[tokio::test]
async fn test_mcp_discovery_lifecycle_and_scoped_tokens() {
    let (app, _pool) = setup_test_app().await;

    // Register tenant admin
    let email = unique_email("mcp_owner");
    let (status, reg) = send_json(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": email,
            "password": "Password123!",
            "full_name": "MCP Owner",
            "tenant_name": "MCP Corp"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let jwt = reg["access_token"].as_str().unwrap().to_string();

    // 1. MCP initialize & tools/list
    let (status, init_res) = send_json(
        &app,
        "POST",
        "/mcp",
        None,
        Some(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        init_res["result"]["serverInfo"]["name"],
        "accounting-platform-mcp"
    );

    let (status, list_res) = send_json(
        &app,
        "POST",
        "/mcp",
        None,
        Some(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tools = list_res["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "organization_create"));
    assert!(tools
        .iter()
        .any(|t| t["name"] == "organization_settings_update"));

    // 2. Create a full-scope MCP token
    let (status, full_tok_res) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&jwt),
        Some(json!({
            "name": "Full Agent Token",
            "scopes": ["*"],
            "is_service_account": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let full_mcp_token = full_tok_res["plaintext_token"]
        .as_str()
        .unwrap()
        .to_string();
    let full_token_id = full_tok_res["token"]["id"].as_str().unwrap().to_string();
    assert!(full_mcp_token.starts_with("mcp_"));

    // 3. Call organization_create via MCP
    let (status, create_res) = send_json(
        &app,
        "POST",
        "/mcp",
        Some(&full_mcp_token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "organization_create",
                "arguments": {
                    "name": "MCP UK Ltd",
                    "code": "MCP-UK",
                    "legal_name": "MCP UK Limited",
                    "country_code": "GB",
                    "functional_currency": "GBP",
                    "accounting_framework": "ifrs"
                }
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let org1_id = create_res["result"]["structuredContent"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Create second org to test allowed_organization_ids scoping
    let (status, create_res2) = send_json(
        &app,
        "POST",
        "/mcp",
        Some(&full_mcp_token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "organization_create",
                "arguments": {
                    "name": "MCP IN Pvt",
                    "code": "MCP-IN",
                    "legal_name": "MCP India Pvt Ltd",
                    "country_code": "IN",
                    "functional_currency": "INR"
                }
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let org2_id = create_res2["result"]["structuredContent"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 4. Create a restricted MCP token (read-only + scoped to org1 only)
    let (status, scoped_tok_res) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&jwt),
        Some(json!({
            "name": "Org1 Read Only Agent",
            "scopes": ["organization:list", "organization:read"],
            "allowed_organization_ids": [org1_id],
            "is_service_account": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let scoped_token = scoped_tok_res["plaintext_token"]
        .as_str()
        .unwrap()
        .to_string();

    // Scoped token CAN read org1
    let (status, get_org1) = send_json(
        &app,
        "POST",
        "/mcp",
        Some(&scoped_token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": { "name": "organization_get", "arguments": { "organization_id": org1_id } }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(get_org1["error"].is_null());

    // Scoped token CANNOT read org2 (-32003 Forbidden)
    let (status, get_org2) = send_json(
        &app,
        "POST",
        "/mcp",
        Some(&scoped_token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": { "name": "organization_get", "arguments": { "organization_id": org2_id } }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(get_org2["error"]["code"], -32003);

    // Scoped token CANNOT create organizations (-32003 Forbidden)
    let (status, create_denied) = send_json(
        &app,
        "POST",
        "/mcp",
        Some(&scoped_token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "organization_create",
                "arguments": {
                    "name": "Blocked",
                    "code": "BLK",
                    "legal_name": "Blocked LLC",
                    "country_code": "US",
                    "functional_currency": "USD"
                }
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(create_denied["error"]["code"], -32003);

    // 5. Verify audit logs recorded `mcp_http` source interface
    let (status, audit_res) = send_json(
        &app,
        "POST",
        "/mcp",
        Some(&full_mcp_token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": {
                "name": "audit_log_list",
                "arguments": { "source_interface": "mcp_http", "action": "organization.created" }
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(audit_res["result"]["structuredContent"]["total"], 2);

    // 6. Revoke full_mcp_token and verify subsequent MCP calls fail with Unauthorized
    let (status, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/mcp-tokens/{}/revoke", full_token_id),
        Some(&jwt),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, revoked_call) = send_json(
        &app,
        "POST",
        "/mcp",
        Some(&full_mcp_token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": { "name": "tenant_get", "arguments": {} }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(revoked_call["error"]["code"], -32001);
}
