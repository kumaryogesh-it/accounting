mod common;

use axum::http::StatusCode;
use serde_json::json;
use uuid::Uuid;

use common::{register_tenant_admin, send_json, setup_test_app, unique_email};

#[tokio::test]
async fn test_http_mcp_and_client_error_logging_redaction_and_resolution() {
    let (app, pool) = setup_test_app().await;

    let (token_a, _, _) = register_tenant_admin(&app, "err_a", "Error Alpha").await;
    let (token_b, _, _) = register_tenant_admin(&app, "err_b", "Error Beta").await;

    // 1. Trigger a 404 Not Found via authenticated HTTP request -> captured automatically
    let missing_id = Uuid::new_v4();
    let (st, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}", missing_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 2. Trigger a client error report containing sensitive fields -> must be redacted
    let (st, client_res) = send_json(
        &app,
        "POST",
        "/api/v1/error-logs/client",
        Some(&token_a),
        Some(json!({
            "severity": "error",
            "source": "proxy",
            "error_code": "HTTP_500",
            "http_status": 500,
            "method": "POST",
            "path": "/api/v1/auth/login",
            "message": "Proxy ECONNREFUSED",
            "details": {
                "password": "my-secret-password",
                "nested": { "access_token": "tok-123" },
                "target": "127.0.0.1:8080"
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let client_err_id = client_res["id"].as_str().unwrap().to_string();

    // 3. Tenant A lists error logs and sees both the 404 and the redacted proxy 500
    let (st, list_res) = send_json(
        &app,
        "GET",
        "/api/v1/error-logs?resolved=false",
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let items = list_res["items"].as_array().unwrap();
    assert!(items.iter().any(|e| e["error_code"] == "NOT_FOUND"));
    let proxy_err = items
        .iter()
        .find(|e| e["id"] == client_err_id)
        .expect("Client error must be listed");
    assert_eq!(proxy_err["details"]["password"], "[REDACTED]");
    assert_eq!(proxy_err["details"]["nested"]["access_token"], "[REDACTED]");
    assert_eq!(proxy_err["details"]["target"], "127.0.0.1:8080");

    // 4. Tenant B cannot see or resolve Tenant A's error log
    let (st, list_b) = send_json(&app, "GET", "/api/v1/error-logs", Some(&token_b), None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(!list_b["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["id"] == client_err_id));

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/error-logs/{}/resolve", client_err_id),
        Some(&token_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 5. Read-only member cannot view or resolve error logs
    let ro_email = unique_email("ro_err");
    let (st, _) = send_json(
        &app,
        "POST",
        "/api/v1/tenants/current/users",
        Some(&token_a),
        Some(json!({
            "email": ro_email,
            "full_name": "RO Error Viewer",
            "password": "Password123!",
            "role_slug": "read_only"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let (_, ro_login) = send_json(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": ro_email, "password": "Password123!" })),
    )
    .await;
    let token_ro = ro_login["access_token"].as_str().unwrap();

    let (st, _) = send_json(&app, "GET", "/api/v1/error-logs", Some(token_ro), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 6. Trigger an MCP error and verify MCP error logging + error_log_list / error_log_resolve tools
    let (st, _) = send_json(
        &app,
        "POST",
        "/mcp",
        Some(&token_a),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "organization_get", "arguments": { "organization_id": missing_id } }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, mcp_errs) = send_json(
        &app,
        "POST",
        "/mcp",
        Some(&token_a),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "error_log_list", "arguments": { "source": "backend_mcp" } }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        mcp_errs["result"]["structuredContent"]["total"]
            .as_i64()
            .unwrap()
            >= 1
    );

    // Resolve the proxy error via MCP tool
    let (st, resolved) = send_json(
        &app,
        "POST",
        "/mcp",
        Some(&token_a),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": { "name": "error_log_resolve", "arguments": { "error_log_id": client_err_id } }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(resolved["result"]["structuredContent"]["resolved"], true);

    let db_resolved: bool = sqlx::query_scalar("SELECT resolved FROM error_logs WHERE id = $1")
        .bind(Uuid::parse_str(&client_err_id).unwrap())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(db_resolved);
}
