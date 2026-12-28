use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::auth::service::AuthService;
use crate::common::{
    context::{AuthContext, SourceInterface},
    error::AppError,
};
use crate::config::AppConfig;
use crate::mcp::{
    permissions::required_permission_for_tool,
    prompts,
    protocol::{JsonRpcRequest, JsonRpcResponse, MCP_PROTOCOL_VERSION},
    resources, tools,
};
use crate::middleware::auth::AppState;
use crate::modules::{
    error_logs::{model::NewErrorLog, service::ErrorLogService},
    rbac::service::RbacService,
};

/// Handles Streamable HTTP MCP requests at `POST /mcp`.
pub async fn handle_http_mcp(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<JsonRpcRequest>,
) -> impl IntoResponse {
    // Allow unauthenticated discovery (`initialize`, `ping`, `tools/list`, `resources/list`, `prompts/*`);
    // require valid Bearer / X-MCP-Token / X-API-Key credentials for `tools/call` and `resources/read`.
    let auth_ctx = match extract_bearer(&headers) {
        Some(token) => {
            let client_name = headers
                .get("x-mcp-client")
                .and_then(|v| v.to_str().ok())
                .map(ToString::to_string);
            let request_id = headers
                .get("x-request-id")
                .and_then(|v| v.to_str().ok())
                .map(ToString::to_string);

            match AuthService::authenticate_bearer(
                &state.pool,
                &state.config,
                &token,
                SourceInterface::McpHttp,
                client_name,
                None,
                request_id,
            )
            .await
            {
                Ok(ctx) => Some(ctx),
                Err(e) => {
                    return (
                        StatusCode::UNAUTHORIZED,
                        Json(JsonRpcResponse::error(
                            req.id,
                            e.mcp_error_code(),
                            e.to_string(),
                        )),
                    );
                }
            }
        }
        None => None,
    };

    let response = dispatch_rpc(&state.pool, auth_ctx.as_ref(), req).await;
    (StatusCode::OK, Json(response))
}

/// Runs the MCP server over STDIO using newline-delimited JSON-RPC 2.0.
pub async fn run_stdio_server(
    pool: PgPool,
    config: AppConfig,
    token: Option<String>,
) -> anyhow::Result<()> {
    let ctx = match token {
        Some(t) => Some(
            AuthService::authenticate_bearer(
                &pool,
                &config,
                &t,
                SourceInterface::McpStdio,
                Some("stdio-client".to_string()),
                None,
                None,
            )
            .await?,
        ),
        None => None,
    };

    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut lines = BufReader::new(stdin).lines();

    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<JsonRpcRequest>(trimmed) {
            Ok(req) => {
                let is_notification = req.id.is_none() && req.method.starts_with("notifications/");
                let res = dispatch_rpc(&pool, ctx.as_ref(), req).await;
                if is_notification {
                    continue;
                }
                res
            }
            Err(e) => JsonRpcResponse::error(None, -32700, format!("Parse error: {}", e)),
        };

        let out = serde_json::to_string(&response)?;
        stdout.write_all(out.as_bytes()).await?;
        stdout.write_all(b"\n").await?;
        stdout.flush().await?;
    }

    Ok(())
}

#[derive(Deserialize)]
struct ToolCallParams {
    name: String,
    #[serde(default)]
    arguments: Value,
}

#[derive(Deserialize)]
struct ResourceReadParams {
    uri: String,
}

#[derive(Deserialize)]
struct PromptGetParams {
    name: String,
    #[serde(default)]
    arguments: Option<Value>,
}

/// Dispatches a JSON-RPC 2.0 MCP request against the shared application services,
/// persisting any JSON-RPC/tool errors into `error_logs`.
pub async fn dispatch_rpc(
    pool: &PgPool,
    ctx: Option<&AuthContext>,
    req: JsonRpcRequest,
) -> JsonRpcResponse {
    let method = req.method.clone();
    let response = dispatch_rpc_inner(pool, ctx, req).await;

    if let Some(ref err) = response.error {
        let severity = if err.code == -32603 { "error" } else { "warn" };
        let _ = ErrorLogService::record(
            pool,
            NewErrorLog {
                tenant_id: ctx.map(|c| c.tenant_id),
                organization_id: None,
                user_id: ctx.map(|c| c.user_id),
                severity,
                source: "backend_mcp",
                error_code: format!("MCP_{}", err.code),
                http_status: None,
                method: Some("MCP".to_string()),
                path: Some(method),
                request_id: ctx.and_then(|c| c.request_id.clone()),
                message: err.message.clone(),
                details: json!({
                    "mcp_client_name": ctx.and_then(|c| c.mcp_client_name.clone()),
                    "rpc_code": err.code
                }),
                user_agent: None,
                ip_address: ctx.and_then(|c| c.ip_address.clone()),
            },
        )
        .await;
    }

    response
}

async fn dispatch_rpc_inner(
    pool: &PgPool,
    ctx: Option<&AuthContext>,
    req: JsonRpcRequest,
) -> JsonRpcResponse {
    if req.jsonrpc != "2.0" {
        return JsonRpcResponse::error(req.id, -32600, "Invalid JSON-RPC version; expected '2.0'");
    }

    match req.method.as_str() {
        "initialize" => JsonRpcResponse::success(
            req.id,
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false },
                    "prompts": { "listChanged": false }
                },
                "serverInfo": {
                    "name": "accounting-platform-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }),
        ),
        "notifications/initialized" | "ping" => JsonRpcResponse::success(req.id, json!({})),
        "tools/list" => {
            let mut tool_list = tools::list_tool_definitions();
            if let Some(auth) = ctx {
                match RbacService::get_effective_permissions(pool, auth, None).await {
                    Ok(perms) => {
                        tool_list.retain(|t| {
                            required_permission_for_tool(t.name)
                                .map(|p| {
                                    auth.token_allows_scope(p)
                                        && (auth.is_super_admin || perms.iter().any(|ep| ep == p))
                                })
                                .unwrap_or(false)
                        });
                    }
                    Err(e) => {
                        return JsonRpcResponse::error(req.id, e.mcp_error_code(), e.to_string());
                    }
                }
            }
            JsonRpcResponse::success(req.id, json!({ "tools": tool_list }))
        }
        "tools/call" => {
            let Some(auth) = ctx else {
                return JsonRpcResponse::error(
                    req.id,
                    -32001,
                    "Authentication required for tools/call",
                );
            };
            let params: ToolCallParams = match req.params {
                Some(p) => match serde_json::from_value(p) {
                    Ok(v) => v,
                    Err(e) => {
                        return JsonRpcResponse::error(
                            req.id,
                            -32602,
                            format!("Invalid tools/call params: {}", e),
                        )
                    }
                },
                None => return JsonRpcResponse::error(req.id, -32602, "Missing params"),
            };

            let args = if params.arguments.is_null() {
                json!({})
            } else {
                params.arguments
            };

            match tools::call_tool(pool, auth, &params.name, args).await {
                Ok(structured) => {
                    let pretty = serde_json::to_string_pretty(&structured).unwrap_or_default();
                    JsonRpcResponse::success(
                        req.id,
                        json!({
                            "content": [{ "type": "text", "text": pretty }],
                            "structuredContent": structured,
                            "isError": false
                        }),
                    )
                }
                Err(app_err) => {
                    JsonRpcResponse::error(req.id, app_err.mcp_error_code(), app_err.to_string())
                }
            }
        }
        "resources/list" => {
            JsonRpcResponse::success(req.id, json!({ "resources": resources::list_resources() }))
        }
        "resources/read" => {
            let Some(auth) = ctx else {
                return JsonRpcResponse::error(
                    req.id,
                    -32001,
                    "Authentication required for resources/read",
                );
            };
            let params: ResourceReadParams = match req
                .params
                .and_then(|p| serde_json::from_value(p).ok())
            {
                Some(v) => v,
                None => {
                    return JsonRpcResponse::error(req.id, -32602, "Invalid resources/read params")
                }
            };
            match resources::read_resource(pool, auth, &params.uri).await {
                Ok(result) => JsonRpcResponse::success(req.id, result),
                Err(e) => JsonRpcResponse::error(req.id, e.mcp_error_code(), e.to_string()),
            }
        }
        "prompts/list" => {
            JsonRpcResponse::success(req.id, json!({ "prompts": prompts::list_prompts() }))
        }
        "prompts/get" => {
            let params: PromptGetParams =
                match req.params.and_then(|p| serde_json::from_value(p).ok()) {
                    Some(v) => v,
                    None => {
                        return JsonRpcResponse::error(req.id, -32602, "Invalid prompts/get params")
                    }
                };
            match prompts::get_prompt(&params.name, params.arguments) {
                Ok(result) => JsonRpcResponse::success(req.id, result),
                Err(e) => JsonRpcResponse::error(req.id, e.mcp_error_code(), e.to_string()),
            }
        }
        other => JsonRpcResponse::error(req.id, -32601, format!("Method not found: {}", other)),
    }
}

fn extract_bearer(headers: &HeaderMap) -> Option<String> {
    if let Some(raw) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(tok) = raw
            .strip_prefix("Bearer ")
            .or_else(|| raw.strip_prefix("bearer "))
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Some(tok.to_string());
        }
    }

    for header_name in ["x-mcp-token", "x-api-key"] {
        if let Some(tok) = headers
            .get(header_name)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Some(tok.to_string());
        }
    }

    None
}

#[allow(dead_code)]
fn _assert_error_usage(_: AppError) {}
