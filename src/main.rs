use anyhow::Result;
use rmcp::{ServiceExt, transport::stdio};
use rustmcp::server::RustMcpServer;
use tracing::{info, debug};
use tracing_subscriber::{EnvFilter, fmt};

#[tokio::main]
async fn main() -> Result<()> {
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
    
    // Initialize the rust-analyzer integration
    debug!("Initializing rust-analyzer integration");
    let mut rust_server = RustMcpServer::new();
    rust_server.start().await?;
    info!("Rust-analyzer integration initialized successfully");

    // Note: The #[tool] macros generate additional tools beyond our manual list
    info!("Server running on stdio transport...");

    // Start the MCP server using the ServiceExt trait
    debug!("Starting MCP service");
    let service = rust_server.serve(stdio()).await?;
    info!("MCP service started, waiting for requests");
    service.waiting().await?;

    Ok(())
}
