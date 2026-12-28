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

pub fn test_db_url() -> String {
    std::env::var("TEST_DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres@localhost:5432/accounting_test".to_string())
}

#[allow(dead_code)]
pub async fn setup_test_app() -> (axum::Router, PgPool) {
    let db_url = test_db_url();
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
        object_storage_dir: std::env::temp_dir()
            .join("accounting_test_storage")
            .to_string_lossy()
            .to_string(),
        openrouter_api_key: None,
        openrouter_base_url: "https://openrouter.ai/api/v1".to_string(),
        openrouter_default_model: "openai/gpt-4o".to_string(),
        openrouter_site_url: "http://localhost:5173".to_string(),
        openrouter_site_name: "LedgerAI Accounting Platform".to_string(),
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

#[allow(dead_code)]
pub async fn send_json(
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

#[allow(dead_code)]
pub fn unique_email(prefix: &str) -> String {
    format!("{}_{}@example.com", prefix, Uuid::new_v4().simple())
}

#[allow(dead_code)]
pub async fn register_tenant_admin(
    app: &axum::Router,
    prefix: &str,
    tenant_name: &str,
) -> (String, String, Value) {
    let email = unique_email(prefix);
    let (status, body) = send_json(
        app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": email,
            "password": "Password123!",
            "full_name": format!("{} Admin", prefix),
            "tenant_name": tenant_name
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "register failed: {}", body);
    let access = body["access_token"].as_str().unwrap().to_string();
    let refresh = body["refresh_token"].as_str().unwrap().to_string();
    (access, refresh, body)
}
