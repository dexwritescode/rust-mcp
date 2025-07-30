# Setting up Rust MCP Server with Claude Code

## Quick Start for Claude Code with HTTP

Since Claude Code supports HTTP transport, you can use rust-mcp as follows:

### 1. Start the Server

```bash
# Build the project
cargo build --release

# Start the HTTP MCP server (default port 8080, current directory)
./target/release/rustmcp --transport http-mcp

# Or specify a custom port
./target/release/rustmcp --transport http-mcp --port 3000

# Or bind to all interfaces
./target/release/rustmcp --transport http-mcp --bind 0.0.0.0 --port 8080

# Specify a different workspace to analyze
./target/release/rustmcp --transport http-mcp --workspace /path/to/rust/project

# Or use short options
./target/release/rustmcp -t http-mcp -w /path/to/rust/project -p 8080
```

### 2. Configure Claude Code

Add the rust-mcp server to your Claude Code configuration:

```json
{
  "mcpServers": {
    "rust-analyzer": {
      "url": "http://localhost:8080"
    }
  }
}
```

The server will be available at the URL you specify, providing all rust-analyzer tools through the MCP protocol over HTTP.

## Available Transports

The rust-mcp server supports multiple transport options:

1. **`--transport http-mcp`** - MCP-over-HTTP for Claude Code (recommended)
2. **`--transport stdio`** - Standard I/O (for subprocess mode)
3. **`--transport tcp`** - TCP socket (for network connections)
4. **`--transport http`** - REST API (for web applications)

## Features

When connected via Claude Code, you'll have access to all 19+ rust-analyzer tools:
- Code analysis (find definitions, references, diagnostics)
- Code generation (structs, enums, traits, tests)
- Refactoring (rename, extract, inline, organize imports)
- And more!

## Troubleshooting

If you have issues connecting:

1. Check the server is running:
   ```bash
   curl -X POST http://localhost:8080/ -H "Content-Type: application/json" -d '{}'
   ```

2. Check server logs for connection attempts
3. Ensure firewall allows connections to the port
4. Try using `127.0.0.1` instead of `localhost` in the URL