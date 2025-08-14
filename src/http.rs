use anyhow::{Context, Result};
use axum::{
    Json, Router,
    body::Bytes,
    extract::ConnectInfo,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::post,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing::{debug, error, info, warn};

use crate::server::Server;
use crate::workspace::ConnectionId;
use rmcp::ServerHandler;

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    #[allow(dead_code)]
    jsonrpc: String,
    method: String,
    params: Option<Value>,
    #[serde(default)]
    id: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcError>,
    id: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcError {
    code: i32,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Value>,
}

#[derive(Clone)]
struct ServerState {
    server: Arc<Server>,
}

/// Multi-workspace HTTP MCP Server
pub struct HttpServer {
    bind_addr: String,
    port: u16,
}

impl HttpServer {
    pub fn new(bind_addr: String, port: u16) -> Self {
        Self { bind_addr, port }
    }

    pub async fn run(self) -> Result<()> {
        let addr: SocketAddr = format!("{}:{}", self.bind_addr, self.port)
            .parse()
            .context("Invalid bind address")?;

        info!(
            "Multi-workspace HTTP MCP Server listening on http://{}",
            addr
        );
        info!("Stateless server: workspace determined by X-Workspace-Path header on each request");
        info!("Custom rust-analyzer supported via X-Rust-Analyzer-Path header");

        let state = ServerState {
            server: Arc::new(Server::new()),
        };

        let app = Router::new()
            .route("/", post(handle_mcp_request))
            .layer(CorsLayer::permissive())
            .layer(TraceLayer::new_for_http())
            .with_state(state);

        axum::serve(
            tokio::net::TcpListener::bind(addr).await?,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .context("Failed to run HTTP MCP server")?;

        Ok(())
    }
}

async fn handle_mcp_request(
    axum::extract::State(state): axum::extract::State<ServerState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, StatusCode> {
    debug!(
        "Received HTTP request from {}, body size: {}",
        addr,
        body.len()
    );

    // Log headers for debugging
    for (name, value) in headers.iter() {
        if let Ok(v) = value.to_str() {
            debug!("Header {}: {}", name, v);
        }
    }

    // For HTTP, we need a stable connection ID across requests
    // Use a session header if available, otherwise use the client address
    let connection_id = if let Some(session) = headers.get("x-session-id") {
        ConnectionId(session.to_str().unwrap_or(&addr.to_string()).to_string())
    } else {
        // For now, just use the client address as the connection ID
        // This means all requests from the same client will share the same connection
        ConnectionId(addr.to_string())
    };

    // Check for workspace path in headers (for HTTP transport)
    let workspace_from_header = headers
        .get("x-workspace-path")
        .and_then(|v| v.to_str().ok())
        .map(std::path::PathBuf::from);

    // Check for custom rust-analyzer path in headers
    let rust_analyzer_from_header = headers
        .get("x-rust-analyzer-path")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    // Parse JSON-RPC request
    let request: JsonRpcRequest = match serde_json::from_slice(&body) {
        Ok(req) => req,
        Err(e) => {
            error!("Failed to parse JSON-RPC request: {}", e);
            return Ok(Json(JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                result: None,
                error: Some(JsonRpcError {
                    code: -32700,
                    message: "Parse error".to_string(),
                    data: None,
                }),
                id: Value::Null,
            }));
        }
    };

    debug!("JSON-RPC method: {}, id: {}", request.method, request.id);
    if let Some(params) = &request.params {
        debug!(
            "Request params: {}",
            serde_json::to_string_pretty(params).unwrap_or_default()
        );
    }

    // Handle the request based on method
    let response = match request.method.as_str() {
        "initialize" => {
            handle_initialize(state, connection_id, workspace_from_header, request).await
        }
        "initialized" => handle_initialized(state, connection_id, request).await,
        "notifications/initialized" => handle_initialized(state, connection_id, request).await,
        "notifications/cancelled" => {
            // Just acknowledge the cancellation
            JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                result: Some(Value::Null),
                error: None,
                id: request.id,
            }
        }
        "tools/list" => handle_tools_list(state, connection_id, request).await,
        "tools/call" => {
            handle_tools_call_stateless(
                state,
                workspace_from_header,
                rust_analyzer_from_header,
                request,
            )
            .await
        }
        _ => {
            warn!("Unknown method: {}", request.method);
            JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                result: None,
                error: Some(JsonRpcError {
                    code: -32601,
                    message: "Method not found".to_string(),
                    data: None,
                }),
                id: request.id,
            }
        }
    };

    Ok(Json(response))
}

async fn handle_initialize(
    state: ServerState,
    _connection_id: ConnectionId,
    workspace_from_header: Option<std::path::PathBuf>,
    request: JsonRpcRequest,
) -> JsonRpcResponse {
    info!("Handling initialize request (stateless)");

    // For stateless operation, we just acknowledge the initialization
    // The actual workspace will be determined from headers on each request

    if let Some(ref workspace) = workspace_from_header {
        info!("Client indicates workspace: {:?}", workspace);
    } else {
        info!("No workspace indicated in initialization");
    }

    let server_info = state.server.get_info();

    let result = json!({
        "protocolVersion": "2024-11-05",
        "capabilities": {
            "tools": {
                "listTools": true,
                "executeTool": true
            }
        },
        "serverInfo": {
            "name": server_info.server_info.name,
            "version": server_info.server_info.version
        }
    });

    JsonRpcResponse {
        jsonrpc: "2.0".to_string(),
        result: Some(result),
        error: None,
        id: request.id,
    }
}

async fn handle_initialized(
    _state: ServerState,
    connection_id: ConnectionId,
    request: JsonRpcRequest,
) -> JsonRpcResponse {
    info!(
        "Handling initialized notification for connection {:?}",
        connection_id
    );

    JsonRpcResponse {
        jsonrpc: "2.0".to_string(),
        result: Some(Value::Null),
        error: None,
        id: request.id,
    }
}

async fn handle_tools_list(
    state: ServerState,
    connection_id: ConnectionId,
    request: JsonRpcRequest,
) -> JsonRpcResponse {
    debug!(
        "Handling tools/list request for connection {:?}",
        connection_id
    );

    let tools = state.server.list_tools().await;

    let tools_json: Vec<Value> = tools
        .into_iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "description": tool.description,
                "inputSchema": tool.input_schema.as_ref()
            })
        })
        .collect();

    JsonRpcResponse {
        jsonrpc: "2.0".to_string(),
        result: Some(json!({ "tools": tools_json })),
        error: None,
        id: request.id,
    }
}

async fn handle_tools_call_stateless(
    state: ServerState,
    workspace_path: Option<std::path::PathBuf>,
    rust_analyzer_path: Option<String>,
    request: JsonRpcRequest,
) -> JsonRpcResponse {
    debug!(
        "Handling tools/call request (stateless) with workspace: {:?}, rust-analyzer: {:?}",
        workspace_path, rust_analyzer_path
    );

    // Check if workspace path was provided
    let workspace_path = match workspace_path {
        Some(path) => path,
        None => {
            return JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                result: None,
                error: Some(JsonRpcError {
                    code: -32603,
                    message: "No workspace path provided in X-Workspace-Path header".to_string(),
                    data: None,
                }),
                id: request.id,
            };
        }
    };

    let params = match request.params {
        Some(p) => p,
        None => {
            return JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                result: None,
                error: Some(JsonRpcError {
                    code: -32602,
                    message: "Invalid params".to_string(),
                    data: None,
                }),
                id: request.id,
            };
        }
    };

    let tool_name = match params.get("name").and_then(|n| n.as_str()) {
        Some(name) => name,
        None => {
            return JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                result: None,
                error: Some(JsonRpcError {
                    code: -32602,
                    message: "Missing tool name".to_string(),
                    data: None,
                }),
                id: request.id,
            };
        }
    };

    let tool_args = params.get("arguments").cloned().unwrap_or(json!({}));

    // Call the tool using stateless method
    match state
        .server
        .call_tool_stateless(workspace_path, rust_analyzer_path, tool_name, tool_args)
        .await
    {
        Ok(result) => JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            result: Some(result),
            error: None,
            id: request.id,
        },
        Err(e) => {
            error!("Tool execution failed: {}", e);
            JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                result: None,
                error: Some(JsonRpcError {
                    code: -32603,
                    message: format!("Tool execution failed: {e}"),
                    data: None,
                }),
                id: request.id,
            }
        }
    }
}
