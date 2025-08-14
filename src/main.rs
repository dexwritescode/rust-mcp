use anyhow::Result;
use clap::Parser;
use rustmcp::http::HttpServer;
use tracing::info;
use tracing_subscriber::{EnvFilter, fmt};

#[derive(Parser, Debug)]
#[command(author, version, about = "Rust MCP Server with rust-analyzer integration")]
struct Args {
    /// Port to listen on
    #[arg(short, long, default_value = "8080", help = "Port to listen on")]
    port: u16,
    
    /// Bind address
    #[arg(short, long, default_value = "127.0.0.1", help = "Bind address")]
    bind: String,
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

    info!("Starting Rust MCP Server (HTTP Multi-Workspace)");
    run_http_mcp_multi_server(&args.bind, args.port).await
}

async fn run_http_mcp_multi_server(bind_addr: &str, port: u16) -> Result<()> {
    info!("Starting multi-workspace MCP-over-HTTP server");
    info!("Clients can specify their workspace via rootUri in the initialize request");
    let server = HttpServer::new(bind_addr.to_string(), port);
    server.run().await
}