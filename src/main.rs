use anyhow::Result;
use clap::Parser;
use rmcp::{ServiceExt, transport::stdio};
use rustmcp::server::RustMcpServer;
use rustmcp::transport::{HttpServer, HttpServerConfig, HttpMcpServer, HttpMcpMultiServer};
use tokio::net::TcpListener;
use tracing::{info, debug, error};
use tracing_subscriber::{EnvFilter, fmt};

#[derive(Parser, Debug)]
#[command(author, version, about = "Rust MCP Server with rust-analyzer integration")]
struct Args {
    /// Transport type to use
    #[arg(short, long, default_value = "tcp", help = "Transport type: tcp, http, http-mcp, http-mcp-multi, or stdio")]
    transport: String,
    
    /// TCP port to listen on (only used for TCP transport)
    #[arg(short, long, default_value = "3333", help = "TCP port to listen on")]
    port: u16,
    
    /// Bind address for TCP transport
    #[arg(short, long, default_value = "127.0.0.1", help = "Bind address for TCP transport")]
    bind: String,
    
    /// Workspace directory to analyze (defaults to current directory)
    #[arg(short, long, help = "Workspace directory to analyze")]
    workspace: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Parse command line arguments
    let args = Args::parse();
    
    // Initialize tracing subscriber with environment filter
    // Use RUST_LOG environment variable to control log level (e.g., RUST_LOG=debug)
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));
    
    fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_thread_ids(true)
        .with_line_number(true)
        .init();

    info!("Starting Rust MCP Server");
    
    match args.transport.as_str() {
        "tcp" => run_tcp_server(&args.bind, args.port, args.workspace).await,
        "http" => run_http_server(&args.bind, args.port).await,
        "http-mcp" => run_http_mcp_server(&args.bind, args.port, args.workspace).await,
        "http-mcp-multi" => run_http_mcp_multi_server(&args.bind, args.port).await,
        "stdio" => run_stdio_server(args.workspace).await,
        _ => {
            error!("Unknown transport type: {}. Use 'tcp', 'http', 'http-mcp', 'http-mcp-multi', or 'stdio'", args.transport);
            std::process::exit(1);
        }
    }
}

async fn run_http_server(bind_addr: &str, port: u16) -> Result<()> {
    let config = HttpServerConfig {
        bind_addr: bind_addr.to_string(),
        port,
        ..Default::default()
    };
    
    let server = HttpServer::new(config);
    server.run().await
}

async fn run_http_mcp_server(bind_addr: &str, port: u16, workspace: Option<String>) -> Result<()> {
    info!("Starting MCP-over-HTTP server for Claude Code compatibility");
    if let Some(ws) = &workspace {
        info!("Using workspace: {}", ws);
    }
    let server = HttpMcpServer::new(bind_addr.to_string(), port, workspace);
    server.run().await
}

async fn run_http_mcp_multi_server(bind_addr: &str, port: u16) -> Result<()> {
    info!("Starting multi-workspace MCP-over-HTTP server");
    info!("Clients can specify their workspace via rootUri in the initialize request");
    let server = HttpMcpMultiServer::new(bind_addr.to_string(), port);
    server.run().await
}

async fn run_tcp_server(bind_addr: &str, port: u16, workspace: Option<String>) -> Result<()> {
    let addr = format!("{}:{}", bind_addr, port);
    let listener = TcpListener::bind(&addr).await?;
    info!("Rust MCP Server listening on tcp://{}", addr);
    info!("This server will continue running even after malformed messages!");
    info!("Clients can connect using TCP transport");

    // Accept connections in a loop
    loop {
        match listener.accept().await {
            Ok((stream, addr)) => {
                info!("New connection from {}", addr);
                
                // Spawn a task to handle this connection
                let ws = workspace.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle_tcp_connection(stream, ws).await {
                        error!("Connection error: {}", e);
                    }
                    info!("Connection from {} closed", addr);
                });
            }
            Err(e) => {
                error!("Failed to accept connection: {}", e);
                // Continue accepting other connections
            }
        }
    }
}

async fn handle_tcp_connection(stream: tokio::net::TcpStream, workspace: Option<String>) -> Result<()> {
    // Initialize a new rust-analyzer integration for this connection
    debug!("Initializing rust-analyzer integration for new connection");
    let mut rust_server = match workspace {
        Some(ref path) => {
            let workspace_path = std::path::PathBuf::from(path);
            RustMcpServer::with_workspace(workspace_path)
        }
        None => RustMcpServer::new()
    };
    
    // Try to start rust-analyzer
    match rust_server.start().await {
        Ok(()) => {
            info!("Rust-analyzer integration initialized successfully");
        }
        Err(e) => {
            error!("Failed to initialize rust-analyzer: {}. Some features may be limited.", e);
        }
    }

    // Use TCP stream as transport
    debug!("Starting MCP service for TCP connection");
    
    match rust_server.serve(stream).await {
        Ok(service) => {
            info!("MCP service started, waiting for requests");
            
            // Handle service execution
            if let Err(e) = service.waiting().await {
                let error_msg = e.to_string();
                error!("Service error: {}", e);
                
                if error_msg.contains("serde error") {
                    error!("Received malformed message - this connection will close");
                    error!("But the server continues running and can accept new connections!");
                }
            }
        }
        Err(e) => {
            error!("Failed to start MCP service: {}", e);
        }
    }
    
    Ok(())
}

async fn run_stdio_server(workspace: Option<String>) -> Result<()> {
    info!("Running in stdio mode (legacy)");
    info!("Warning: Server will exit on malformed messages in this mode");
    
    // Initialize the rust-analyzer integration
    debug!("Initializing rust-analyzer integration");
    let mut rust_server = match workspace {
        Some(ref path) => {
            let workspace_path = std::path::PathBuf::from(path);
            info!("Using workspace: {:?}", workspace_path);
            RustMcpServer::with_workspace(workspace_path)
        }
        None => RustMcpServer::new()
    };
    
    // Try to start rust-analyzer, but don't fail if it's not available
    match rust_server.start().await {
        Ok(()) => {
            info!("Rust-analyzer integration initialized successfully");
        }
        Err(e) => {
            error!("Failed to initialize rust-analyzer: {}. Some features may be limited.", e);
            // Continue anyway - the server can still handle some requests
        }
    }

    // Note: The #[tool] macros generate additional tools beyond our manual list
    info!("Server running on stdio transport...");

    // Start the MCP server using the ServiceExt trait
    debug!("Starting MCP service");
    
    match rust_server.serve(stdio()).await {
        Ok(service) => {
            info!("MCP service started, waiting for requests");
            
            // Handle service execution errors gracefully
            if let Err(e) = service.waiting().await {
                let error_msg = e.to_string();
                error!("Service error: {}", e);
                
                // Determine if this is a recoverable error
                if error_msg.contains("initialize notification") || error_msg.contains("initialized request") {
                    error!("Client did not follow proper initialization sequence");
                } else if error_msg.contains("connection closed") && !error_msg.contains("serde error") {
                    info!("Client disconnected normally");
                } else if error_msg.contains("serde error") {
                    error!("Received malformed message - connection terminated");
                    error!("Note: MCP servers using stdio transport cannot recover from protocol errors");
                    error!("The client must restart the connection");
                } else {
                    error!("Unexpected error during service execution");
                }
            }
        }
        Err(e) => {
            error!("Failed to start MCP service: {}", e);
            return Err(anyhow::anyhow!("Failed to start MCP service: {}", e));
        }
    }
    
    info!("MCP server shutting down");
    Ok(())
}