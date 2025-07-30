use anyhow::{Result, Context};
use axum::{
    extract::{Path, State, WebSocketUpgrade},
    http::StatusCode,
    response::{IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use std::{
    net::SocketAddr,
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::{Mutex, RwLock},
    time::timeout,
};
use tower_http::{
    cors::CorsLayer,
    compression::CompressionLayer,
    trace::TraceLayer,
};
use tracing::{debug, error, info, warn};

use crate::server::RustMcpServer;

#[derive(Debug, Clone)]
pub struct HttpServerConfig {
    pub bind_addr: String,
    pub port: u16,
    pub request_timeout: Duration,
    pub max_concurrent_requests: usize,
}

impl Default for HttpServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: "127.0.0.1".to_string(),
            port: 8080,
            request_timeout: Duration::from_secs(30),
            max_concurrent_requests: 100,
        }
    }
}

#[derive(Clone)]
pub(crate) struct AppState {
    pub server: Arc<RwLock<RustMcpServer>>,
    pub config: HttpServerConfig,
    pub active_requests: Arc<Mutex<usize>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ToolRequest {
    pub params: serde_json::Value,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ToolResponse {
    pub success: bool,
    pub result: Option<serde_json::Value>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct HealthResponse {
    pub status: String,
    pub rust_analyzer_available: bool,
    pub active_requests: usize,
    pub available_tools: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ErrorResponse {
    pub error: String,
    pub code: u16,
}

pub struct HttpServer {
    config: HttpServerConfig,
}

impl HttpServer {
    pub fn new(config: HttpServerConfig) -> Self {
        Self { config }
    }

    pub async fn run(self) -> Result<()> {
        let mut server = RustMcpServer::new();
        
        // Try to start rust-analyzer, but don't fail if it's not available
        match server.start().await {
            Ok(()) => {
                info!("Rust-analyzer integration initialized successfully");
            }
            Err(e) => {
                warn!("Failed to initialize rust-analyzer: {}. Some features may be limited.", e);
            }
        }

        let state = AppState {
            server: Arc::new(RwLock::new(server)),
            config: self.config.clone(),
            active_requests: Arc::new(Mutex::new(0)),
        };

        let app = Router::new()
            .route("/health", get(health_check))
            .route("/tools", get(list_tools))
            .route("/tools/:tool_name", post(execute_tool))
            .route("/ws", get(websocket_handler))
            .layer(CorsLayer::permissive())
            .layer(CompressionLayer::new())
            .layer(TraceLayer::new_for_http())
            .with_state(state);

        let addr: SocketAddr = format!("{}:{}", self.config.bind_addr, self.config.port)
            .parse()
            .context("Invalid bind address")?;

        info!("HTTP MCP Server listening on http://{}", addr);
        info!("This server is designed for maximum resilience:");
        info!("- Continues running even after errors");
        info!("- Validates all requests before processing");
        info!("- Provides detailed error responses");
        info!("- Supports concurrent requests with limits");

        axum::serve(
            tokio::net::TcpListener::bind(addr).await?,
            app,
        )
        .await
        .context("Failed to run HTTP server")?;

        Ok(())
    }
}

pub(crate) async fn health_check(State(state): State<AppState>) -> impl IntoResponse {
    let server = state.server.read().await;
    let active_requests = *state.active_requests.lock().await;
    
    // Get available tools
    let tools = match server.list_tools_http().await {
        Ok(tools) => tools.into_iter().map(|t| t.name.into_owned()).collect(),
        Err(_) => vec![],
    };
    
    // Check if rust-analyzer is responsive
    let rust_analyzer_available = server.is_rust_analyzer_running();
    
    Json(HealthResponse {
        status: "healthy".to_string(),
        rust_analyzer_available,
        active_requests,
        available_tools: tools,
    })
}

pub(crate) async fn list_tools(State(state): State<AppState>) -> Result<impl IntoResponse, ErrorResponse> {
    let server = state.server.read().await;
    
    match server.list_tools_http().await {
        Ok(tools) => Ok(Json(tools)),
        Err(e) => {
            error!("Failed to list tools: {}", e);
            Err(ErrorResponse {
                error: format!("Failed to list tools: {}", e),
                code: 500,
            })
        }
    }
}

pub(crate) async fn execute_tool(
    State(state): State<AppState>,
    Path(tool_name): Path<String>,
    Json(request): Json<ToolRequest>,
) -> Result<impl IntoResponse, ErrorResponse> {
    // Check concurrent request limit
    {
        let mut active = state.active_requests.lock().await;
        if *active >= state.config.max_concurrent_requests {
            return Err(ErrorResponse {
                error: "Too many concurrent requests".to_string(),
                code: 503,
            });
        }
        *active += 1;
    }
    
    // Ensure we decrement the counter when done
    let _guard = RequestGuard {
        active_requests: state.active_requests.clone(),
    };
    
    debug!("Executing tool: {} with params: {:?}", tool_name, request.params);
    
    // Execute with timeout
    let server = state.server.read().await;
    let result = timeout(
        state.config.request_timeout,
        server.call_tool_http(&tool_name, request.params),
    )
    .await;
    
    match result {
        Ok(Ok(response)) => {
            Ok(Json(ToolResponse {
                success: true,
                result: Some(response),
                error: None,
            }))
        }
        Ok(Err(e)) => {
            error!("Tool execution failed: {}", e);
            Ok(Json(ToolResponse {
                success: false,
                result: None,
                error: Some(format!("Tool execution failed: {}", e)),
            }))
        }
        Err(_) => {
            error!("Tool execution timed out");
            Err(ErrorResponse {
                error: "Request timed out".to_string(),
                code: 504,
            })
        }
    }
}

async fn websocket_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_websocket(socket, state))
}

async fn handle_websocket(
    socket: axum::extract::ws::WebSocket,
    _state: AppState,
) -> () {
    // TODO: Implement WebSocket handling for bidirectional communication
    // This will be used for notifications and real-time updates
    warn!("WebSocket connection established but not yet implemented");
    drop(socket);
}

// Helper to ensure we always decrement active request counter
struct RequestGuard {
    active_requests: Arc<Mutex<usize>>,
}

impl Drop for RequestGuard {
    fn drop(&mut self) {
        let active_requests = self.active_requests.clone();
        tokio::spawn(async move {
            let mut count = active_requests.lock().await;
            *count = count.saturating_sub(1);
        });
    }
}

impl IntoResponse for ErrorResponse {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        (status, Json(self)).into_response()
    }
}