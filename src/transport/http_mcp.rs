use anyhow::{Result, Context};
use axum::{
    body::Bytes,
    http::{StatusCode, HeaderMap},
    response::IntoResponse,
    routing::post,
    Router,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::{
    cors::CorsLayer,
    trace::TraceLayer,
};
use tracing::{debug, info, warn, error};

use crate::server::RustMcpServer;
use rmcp::ServerHandler;

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    jsonrpc: String,
    method: String,
    params: Option<Value>,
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
    server: Arc<RwLock<RustMcpServer>>,
    initialized: Arc<RwLock<bool>>,
}

/// HTTP transport adapter for MCP protocol
/// This provides a simple HTTP endpoint that Claude Code can use
pub struct HttpMcpServer {
    bind_addr: String,
    port: u16,
    workspace_path: Option<String>,
}

impl HttpMcpServer {
    pub fn new(bind_addr: String, port: u16, workspace_path: Option<String>) -> Self {
        Self { bind_addr, port, workspace_path }
    }

    pub async fn run(self) -> Result<()> {
        let addr: SocketAddr = format!("{}:{}", self.bind_addr, self.port)
            .parse()
            .context("Invalid bind address")?;

        info!("HTTP MCP Server listening on http://{}", addr);
        info!("This server provides MCP-over-HTTP for Claude Code");
        info!("Configure Claude Code to use: http://{}", addr);

        // Create server state with optional workspace
        let mut server = match self.workspace_path {
            Some(ref path) => {
                let workspace_path = std::path::PathBuf::from(path);
                info!("Creating server with workspace: {:?}", workspace_path);
                RustMcpServer::with_workspace(workspace_path)
            }
            None => {
                info!("Creating server with current directory as workspace");
                RustMcpServer::new()
            }
        };
        
        // Try to start rust-analyzer
        match server.start().await {
            Ok(()) => {
                info!("Rust-analyzer integration initialized successfully");
            }
            Err(e) => {
                warn!("Failed to initialize rust-analyzer: {}. Some features may be limited.", e);
            }
        }
        
        let state = ServerState {
            server: Arc::new(RwLock::new(server)),
            initialized: Arc::new(RwLock::new(false)),
        };

        let app = Router::new()
            .route("/", post(handle_mcp_request))
            .layer(CorsLayer::permissive())
            .layer(TraceLayer::new_for_http())
            .with_state(state);

        axum::serve(
            tokio::net::TcpListener::bind(addr).await?,
            app,
        )
        .await
        .context("Failed to run HTTP MCP server")?;

        Ok(())
    }
}

async fn handle_mcp_request(
    axum::extract::State(state): axum::extract::State<ServerState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, StatusCode> {
    debug!("Received HTTP request, body size: {}", body.len());
    debug!("Headers: {:?}", headers);
    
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
    
    // Handle the request based on method
    let response = match request.method.as_str() {
        "initialize" => handle_initialize(state, request).await,
        "initialized" => handle_initialized(state, request).await,
        "tools/list" => handle_tools_list(state, request).await,
        "tools/call" => handle_tools_call(state, request).await,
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
    request: JsonRpcRequest,
) -> JsonRpcResponse {
    info!("Handling initialize request");
    
    let server = state.server.read().await;
    let server_info = server.get_info();
    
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
    
    // Mark as initialized
    *state.initialized.write().await = true;
    
    JsonRpcResponse {
        jsonrpc: "2.0".to_string(),
        result: Some(result),
        error: None,
        id: request.id,
    }
}

async fn handle_initialized(
    _state: ServerState,
    request: JsonRpcRequest,
) -> JsonRpcResponse {
    info!("Handling initialized notification");
    
    // This is a notification, no response needed
    JsonRpcResponse {
        jsonrpc: "2.0".to_string(),
        result: Some(Value::Null),
        error: None,
        id: request.id,
    }
}

async fn handle_tools_list(
    state: ServerState,
    request: JsonRpcRequest,
) -> JsonRpcResponse {
    debug!("Handling tools/list request");
    
    let server = state.server.read().await;
    let tools = server.list_tools();
    
    let tools_json: Vec<Value> = tools.into_iter().map(|tool| {
        json!({
            "name": tool.name,
            "description": tool.description,
            "inputSchema": tool.input_schema.as_ref()
        })
    }).collect();
    
    JsonRpcResponse {
        jsonrpc: "2.0".to_string(),
        result: Some(json!({ "tools": tools_json })),
        error: None,
        id: request.id,
    }
}

async fn handle_tools_call(
    state: ServerState,
    request: JsonRpcRequest,
) -> JsonRpcResponse {
    debug!("Handling tools/call request");
    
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
    
    // Call the tool using the public HTTP method
    let server = state.server.read().await;
    match server.call_tool_http(tool_name, tool_args).await {
        Ok(result) => {
            JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                result: Some(result),
                error: None,
                id: request.id,
            }
        }
        Err(e) => {
            error!("Tool execution failed: {}", e);
            JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                result: None,
                error: Some(JsonRpcError {
                    code: -32603,
                    message: format!("Tool execution failed: {}", e),
                    data: None,
                }),
                id: request.id,
            }
        }
    }
}