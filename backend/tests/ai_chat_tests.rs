mod common;

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    routing::post,
    Json, Router,
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use tokio::net::TcpListener;
use tower::ServiceExt;

use accounting_backend::{
    api::build_router,
    config::AppConfig,
    database::{create_pool, run_migrations},
    middleware::auth::AppState,
};
use common::{register_tenant_admin, send_json, test_db_url};

async fn spawn_mock_openrouter_server() -> (String, Arc<AtomicUsize>, Arc<tokio::sync::Mutex<Vec<Value>>>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let captured_bodies = Arc::new(tokio::sync::Mutex::new(Vec::<Value>::new()));
    let calls_ref = calls.clone();
    let bodies_ref = captured_bodies.clone();

    let app = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(body): Json<Value>| {
            let calls_inner = calls_ref.clone();
            let bodies_inner = bodies_ref.clone();
            async move {
                let n = calls_inner.fetch_add(1, Ordering::SeqCst);
                bodies_inner.lock().await.push(body.clone());
                if n == 0 {
                    Json(json!({
                        "id": "chatcmpl-mock-1",
                        "choices": [{
                            "index": 0,
                            "message": {
                                "role": "assistant",
                                "content": "",
                                "tool_calls": [{
                                    "id": "call_cust_1",
                                    "type": "function",
                                    "function": {
                                        "name": "customer_create",
                                        "arguments": "{\"code\":\"AI-CUST-1\",\"name\":\"OpenRouter AI Labs\",\"email\":\"ai@labs.example.com\",\"currency_code\":\"USD\"}"
                                    }
                                }]
                            }
                        }],
                        "usage": { "prompt_tokens": 120, "completion_tokens": 25, "total_tokens": 145 }
                    }))
                } else {
                    Json(json!({
                        "id": "chatcmpl-mock-2",
                        "choices": [{
                            "index": 0,
                            "message": {
                                "role": "assistant",
                                "content": "Created customer **OpenRouter AI Labs** (`AI-CUST-1`) in USD."
                            }
                        }],
                        "usage": { "prompt_tokens": 180, "completion_tokens": 18, "total_tokens": 198 }
                    }))
                }
            }
        }),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    (format!("http://{}/v1", addr), calls, captured_bodies)
}

#[tokio::test]
async fn test_openrouter_ai_chat_tool_execution_config_encryption_and_isolation() {
    let (mock_base, call_count, captured_bodies) = spawn_mock_openrouter_server().await;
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
        openrouter_api_key: Some("sk-or-v1-test-server-secret-9988".to_string()),
        openrouter_base_url: mock_base,
        openrouter_default_model: "openai/gpt-4o".to_string(),
        openrouter_site_url: "http://localhost:5173".to_string(),
        openrouter_site_name: "LedgerAI Test".to_string(),
    };

    let pool = create_pool(&db_url, 5).await.unwrap();
    run_migrations(&pool).await.unwrap();
    let app = build_router(
        AppState {
            pool: pool.clone(),
            config: config.clone(),
        },
        &config,
    );

    let (token_a, _, _) = register_tenant_admin(&app, "ai_owner", "AI Tenant A").await;
    let (st_org, org_body) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "AI Corp",
            "code": "AICORP",
            "legal_name": "AI Corp LLC",
            "country_code": "US",
            "functional_currency": "USD",
            "coa_template": "us_gaap_standard",
            "fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st_org, StatusCode::CREATED);
    let org_id = org_body["id"].as_str().unwrap().to_string();

    // 1. Inspect AI config: masked key hint shown, raw secret never leaked
    let (st, cfg_body) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/ai/config", org_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cfg_body["assistant_ready"], true);
    assert!(cfg_body.get("key_hint").is_none());
    assert!(cfg_body.get("key_source").is_none());
    assert!(cfg_body.get("provider").is_none());
    assert!(!cfg_body["starter_prompts"].as_array().unwrap().is_empty());
    assert_eq!(cfg_body["default_model"], "openai/gpt-4o");
    assert!(!cfg_body.to_string().contains("sk-or-"));
    assert!(!cfg_body.to_string().contains("test-server-secret"));

    // 2. Save encrypted organization-level API key override & model preference
    let (st, updated_cfg) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/organizations/{}/ai/config", org_id),
        Some(&token_a),
        Some(json!({
            "default_model": "openai/gpt-4o",
            "api_key": "sk-or-v1-org-override-key-4321",
            "temperature": "0.15",
            "allow_tool_execution": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(updated_cfg["assistant_ready"], true);
    assert!(updated_cfg.get("key_hint").is_none());
    assert!(updated_cfg.get("key_source").is_none());
    assert!(!updated_cfg.to_string().contains("sk-or-"));
    assert!(!updated_cfg.to_string().contains("org-override-key-4321"));

    // 3. Send chat message requiring task execution -> invokes MCP customer_create -> persists in DB
    //    Response returns sanitized actions_summary only (no internal tool_name, arguments, or raw DB preview).
    let (st, chat_res) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/ai/chat", org_id),
        Some(&token_a),
        Some(json!({
            "message": "Create customer OpenRouter AI Labs with code AI-CUST-1",
            "execute_actions": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(call_count.load(Ordering::SeqCst) >= 2);
    assert!(chat_res["assistant_message"]["content"]
        .as_str()
        .unwrap()
        .contains("OpenRouter AI Labs"));
    assert_eq!(chat_res["mutations_performed"], true);
    assert!(chat_res.get("actions_executed").is_none());
    assert!(chat_res.get("token_usage").is_none());
    let actions = chat_res["actions_summary"].as_array().unwrap();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0]["action"], "Created Customer Record");
    assert_eq!(actions[0]["success"], true);
    assert!(!chat_res.to_string().contains("customer_create"));

    // Verify customer truly created in PostgreSQL
    let (st, cust_list) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/customers", org_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(cust_list["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["code"] == "AI-CUST-1"));

    // 4. Verify Read-Only mode excludes write tools from OpenRouter tools schema
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/ai/chat", org_id),
        Some(&token_a),
        Some(json!({
            "session_id": chat_res["session"]["id"],
            "message": "Just answer read-only about our accounts",
            "execute_actions": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    {
        let bodies = captured_bodies.lock().await;
        let last_tools = bodies.last().unwrap()["tools"].as_array().unwrap();
        assert!(!last_tools
            .iter()
            .any(|t| t["function"]["name"] == "customer_create"));
        assert!(last_tools
            .iter()
            .any(|t| t["function"]["name"] == "report_balance_sheet"));
    }

    // 5. Verify tenant isolation: Tenant B cannot access Tenant A sessions/config
    let (token_b, _, _) = register_tenant_admin(&app, "ai_other", "AI Tenant B").await;
    let (st_iso, _) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/ai/sessions", org_id),
        Some(&token_b),
        None,
    )
    .await;
    assert_eq!(st_iso, StatusCode::NOT_FOUND);

    // 6. Verify session deletion
    let sess_id = chat_res["session"]["id"].as_str().unwrap();
    let (st_del, _) = send_json(
        &app,
        "DELETE",
        &format!("/api/v1/organizations/{}/ai/sessions/{}", org_id, sess_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(st_del, StatusCode::NO_CONTENT);

    // 7. Verify MCP tool discovery exposes ai_chat_sessions_list
    let mcp_res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {}", token_a))
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "method": "tools/call",
                        "params": {
                            "name": "ai_chat_sessions_list",
                            "arguments": { "organization_id": org_id }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mcp_res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_ai_chat_attachment_ocr_qa_and_push_to_bill_e2e() {
    let bodies_log = Arc::new(tokio::sync::Mutex::new(Vec::<Value>::new()));
    let bodies_ref = bodies_log.clone();
    let app_mock = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(body): Json<Value>| {
            let bodies_inner = bodies_ref.clone();
            async move {
                bodies_inner.lock().await.push(body.clone());
                let msgs = body["messages"].as_array().unwrap();
                let last_user = msgs
                    .iter()
                    .rev()
                    .find(|m| m["role"] == "user")
                    .and_then(|m| m["content"].as_str())
                    .unwrap_or("");
                let last_is_tool = msgs.last().map(|m| m["role"] == "tool").unwrap_or(false);

                if last_is_tool {
                    Json(json!({
                        "id": "att-mock-final",
                        "choices": [{
                            "index": 0,
                            "message": {
                                "role": "assistant",
                                "content": "Pushed the attached supplier invoice into Accounts Payable as draft bill."
                            }
                        }]
                    }))
                } else if last_user.contains("Push this attached bill") {
                    // Extract attached document_id from the backend-injected ATTACHED DOCUMENTS CONTEXT block
                    let doc_id = last_user
                        .lines()
                        .find_map(|l| l.strip_prefix("document_id: "))
                        .unwrap()
                        .trim()
                        .to_string();
                    let args_str = json!({
                        "document_id": doc_id,
                        "auto_create_supplier": true
                    })
                    .to_string();
                    Json(json!({
                        "id": "att-mock-push",
                        "choices": [{
                            "index": 0,
                            "message": {
                                "role": "assistant",
                                "content": "",
                                "tool_calls": [{
                                    "id": "call_push_bill",
                                    "type": "function",
                                    "function": {
                                        "name": "document_create_bill",
                                        "arguments": args_str
                                    }
                                }]
                            }
                        }]
                    }))
                } else {
                    Json(json!({
                        "id": "att-mock-qa",
                        "choices": [{
                            "index": 0,
                            "message": {
                                "role": "assistant",
                                "content": "This invoice from **Northstar Cloud Hosting** (`INV-2026-AT1`) totals **$660.00 USD** including $60.00 tax."
                            }
                        }]
                    }))
                }
            }
        }),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app_mock).await.unwrap();
    });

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
            .join("accounting_test_chat_att_storage")
            .to_string_lossy()
            .to_string(),
        openrouter_api_key: Some("sk-or-v1-test-server-secret-att".to_string()),
        openrouter_base_url: format!("http://{}/v1", addr),
        openrouter_default_model: "openai/gpt-4o".to_string(),
        openrouter_site_url: "http://localhost:5173".to_string(),
        openrouter_site_name: "LedgerAI Test".to_string(),
    };

    let pool = create_pool(&db_url, 5).await.unwrap();
    run_migrations(&pool).await.unwrap();
    let app = build_router(
        AppState {
            pool: pool.clone(),
            config: config.clone(),
        },
        &config,
    );

    let (token, _, _) = register_tenant_admin(&app, "chat_att", "Chat Attachment Tenant").await;
    let (st_org, org_body) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token),
        Some(json!({
            "name": "Attachment Corp",
            "code": "ATTCORP",
            "legal_name": "Attachment Corp LLC",
            "country_code": "US",
            "functional_currency": "USD",
            "coa_template": "us_gaap_standard",
            "fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st_org, StatusCode::CREATED);
    let org_id = org_body["id"].as_str().unwrap().to_string();

    let invoice_txt = "\
Vendor: Northstar Cloud Hosting
Tax ID: US-EIN-77-1920441
Invoice #: INV-2026-AT1
Invoice Date: 2026-12-15
Due Date: 2027-01-14
Currency: USD
Dedicated Ledger Cluster | 2 | 300.00 | 600.00
Subtotal: 600.00
Sales Tax (10%): 60.00
Total Due: $660.00
";
    let b64 = accounting_backend::common::export::encode_base64(invoice_txt.as_bytes());

    // Turn 1: Attach invoice and ask about it
    let (st1, res1) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/ai/chat", org_id),
        Some(&token),
        Some(json!({
            "message": "What is the vendor and total on this attachment?",
            "attachment": {
                "file_name": "northstar_bill.txt",
                "mime_type": "text/plain",
                "content_base64": b64,
                "category": "supplier_invoice"
            }
        })),
    )
    .await;
    assert_eq!(st1, StatusCode::OK);
    let session_id = res1["session"]["id"].as_str().unwrap();
    let atts1 = res1["user_message"]["attachments"].as_array().unwrap();
    assert_eq!(atts1.len(), 1);
    assert_eq!(atts1[0]["file_name"], "northstar_bill.txt");
    assert_eq!(atts1[0]["ocr_status"], "extracted");
    assert_eq!(atts1[0]["supplier_name"], "Northstar Cloud Hosting");
    assert_eq!(atts1[0]["invoice_number"], "INV-2026-AT1");
    assert_eq!(atts1[0]["total_amount"], "660.0000");
    assert!(res1["assistant_message"]["content"]
        .as_str()
        .unwrap()
        .contains("Northstar Cloud Hosting"));

    // Turn 2: Ask assistant to push that session attachment into AP
    let (st2, res2) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/ai/chat", org_id),
        Some(&token),
        Some(json!({
            "session_id": session_id,
            "message": "Push this attached bill into our system",
            "execute_actions": true
        })),
    )
    .await;
    assert_eq!(st2, StatusCode::OK);
    assert_eq!(res2["mutations_performed"], true);
    let actions2 = res2["actions_summary"].as_array().unwrap();
    assert_eq!(actions2[0]["action"], "Created Draft Supplier Bill from Attachment");
    assert_eq!(actions2[0]["success"], true);

    // Verify bill really created in Accounts Payable & linked to the chat attachment
    let (st_bills, bills_res) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/bills", org_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st_bills, StatusCode::OK);
    let bill_items = bills_res["items"].as_array().unwrap();
    assert_eq!(bill_items.len(), 1);
    assert_eq!(bill_items[0]["supplier_invoice_number"], "INV-2026-AT1");
    assert_eq!(bill_items[0]["total_amount"], "660.0000");

    let (st_sess, sess_detail) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/ai/sessions/{}", org_id, session_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st_sess, StatusCode::OK);
    let persisted_att = &sess_detail["messages"][0]["attachments"][0];
    assert_eq!(persisted_att["ocr_status"], "converted_to_bill");
    assert_eq!(persisted_att["linked_bill_id"], bill_items[0]["id"]);
    assert!(!bodies_log.lock().await.is_empty());
}
