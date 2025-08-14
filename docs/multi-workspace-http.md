# Multi-Workspace HTTP MCP Server

This server supports multiple Rust workspaces through a single HTTP endpoint, with workspace-specific rust-analyzer binaries.

## Features

- **Stateless HTTP requests** - Each request includes workspace information in headers
- **Custom rust-analyzer paths** - Support for Nix and other environments where rust-analyzer is workspace-specific
- **Automatic instance pooling** - Reuses rust-analyzer instances for the same workspace+binary combination

## Starting the Server

```bash
cargo run -- --transport http-mcp-multi --port 3001
```

## Client Configuration

Create a `.mcp.json` file in your project directory:

```json
{
  "mcpServers": {
    "rust-analyzer": {
      "type": "http",
      "url": "http://localhost:3001",
      "headers": {
        "X-Workspace-Path": "${PWD}",
        "X-Rust-Analyzer-Path": "${RUST_ANALYZER:-rust-analyzer}"
      }
    }
  }
}
```

### Headers

- **X-Workspace-Path** (required): The path to the Rust workspace. Usually `${PWD}` to use the current directory.
- **X-Rust-Analyzer-Path** (optional): Path to the rust-analyzer binary. Defaults to `rust-analyzer` in PATH.

### Environment Variables

The configuration supports environment variable expansion:
- `${VAR}` - Expands to the value of VAR
- `${VAR:-default}` - Expands to VAR if set, otherwise uses default

### Nix Example

For Nix environments, rust-analyzer is often provided by the nix-shell:

```json
{
  "mcpServers": {
    "rust-analyzer": {
      "type": "http", 
      "url": "http://localhost:3001",
      "headers": {
        "X-Workspace-Path": "${PWD}",
        "X-Rust-Analyzer-Path": "rust-analyzer"
      }
    }
  }
}
```

When you enter a nix-shell, the PATH is automatically updated to include the workspace-specific rust-analyzer, so you don't need to set any special environment variables.

## How It Works

1. Client sends requests with workspace and rust-analyzer path in headers
2. Server creates or reuses a rust-analyzer instance for that specific combination
3. Each unique (workspace, rust-analyzer) pair gets its own instance
4. Instances are kept alive for reuse across requests

This design allows:
- Multiple projects to share one server
- Each project to use its own rust-analyzer version
- Nix environments to work seamlessly
- No connection state tracking (purely request-based)