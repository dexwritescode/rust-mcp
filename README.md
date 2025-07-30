[![CI](https://github.com/dexwritescode/rust-mcp/actions/workflows/ci.yml/badge.svg)](https://github.com/dexwritescode/rust-mcp/actions/workflows/ci.yml)

# Rust MCP Server

A comprehensive Model Context Protocol (MCP) server that provides rust-analyzer integration for LLM-assisted Rust development. This server enables AI tools like Claude to work with Rust code idiomatically through rust-analyzer's Language Server Protocol capabilities, avoiding string manipulation and providing intelligent code analysis and refactoring.

## Quick Start

1. **Build**: `cargo build --release`
2. **Run**: `./target/release/rustmcp` (starts TCP server on port 3333 by default)
3. **Configure** your MCP client to connect to `tcp://localhost:3333`
4. **Use** through AI assistants with natural language prompts like "Generate a User struct with Debug and Clone derives"

### Transport Options

The server supports three transport modes:

- **TCP (default)**: Resilient to errors, supports multiple clients
  ```bash
  ./target/release/rustmcp                    # TCP on localhost:3333
  ./target/release/rustmcp -p 8080           # TCP on localhost:8080
  ./target/release/rustmcp -b 0.0.0.0 -p 8080  # TCP on all interfaces
  ```

- **HTTP**: RESTful API with maximum resilience and monitoring
  ```bash
  ./target/release/rustmcp --transport http              # HTTP on localhost:8080
  ./target/release/rustmcp --transport http -p 9000      # HTTP on localhost:9000
  ./target/release/rustmcp --transport http -b 0.0.0.0   # HTTP on all interfaces
  ```
  See [HTTP_TRANSPORT.md](HTTP_TRANSPORT.md) for detailed HTTP API documentation.

- **Stdio (legacy)**: For backward compatibility
  ```bash
  ./target/release/rustmcp --transport stdio
  ```

## Features - Complete Tool Suite (19 Tools)

### Code Analysis (4 tools)
- `find_definition` - Navigate to symbol definitions
- `find_references` - Find all symbol uses  
- `get_diagnostics` - Get compiler errors/warnings with fixes
- `workspace_symbols` - Search project symbols

### Code Generation (4 tools)
- `generate_struct` - Create structs with derives and constructors
- `generate_enum` - Create enums with variants
- `generate_trait_impl` - Generate trait implementations with stubs
- `generate_tests` - Create unit or integration test templates

### Refactoring (5 tools)
- `rename_symbol` - Rename with scope awareness
- `extract_function` - Extract code into functions
- `inline_function` - Inline function calls
- `organize_imports` - Sort and organize use statements
- `format_code` - Apply rustfmt formatting

### Quality Assurance (2 tools)
- `apply_clippy_suggestions` - Apply clippy automatic fixes
- `validate_lifetimes` - Check lifetime and borrow checker issues

### Project Management (2 tools)
- `analyze_manifest` - Parse and analyze Cargo.toml
- `run_cargo_check` - Execute cargo check with error parsing

### Advanced Features (4 tools)
- `get_type_hierarchy` - Get type relationships for symbols
- `suggest_dependencies` - Recommend crates based on code patterns
- `create_module` - Create new Rust modules with visibility control
- `move_items` - Move code items between files

### Additional Advanced Tools
- `change_signature` - Modify function signatures safely

## Prerequisites

- Rust toolchain (1.70+)
- rust-analyzer installed (defaults to `~/.cargo/bin/rust-analyzer`)
- An MCP-compatible client (Claude, Roo, etc.)

## Installation

1. Clone this repository:
```bash
git clone <repository-url>
cd rust-mcp
```

2. Build the server:
```bash
cargo build --release
```

3. The server binary will be available at `target/release/rustmcp`

## Configuration

### Environment Variables

The server supports the following environment variables:

- `RUST_ANALYZER_PATH` - Path to rust-analyzer binary (default: `~/.cargo/bin/rust-analyzer`)

You can set this when running the server:
```bash
RUST_ANALYZER_PATH=/usr/local/bin/rust-analyzer ./target/release/rustmcp
```

Or set it in your MCP client configuration (see examples below).

### Claude Desktop

Add the following to your Claude Desktop MCP configuration file:

**macOS**: `~/Library/Application Support/Claude/claude_desktop_config.json`
**Windows**: `%APPDATA%\Claude\claude_desktop_config.json`

#### Option 1: TCP Transport (Recommended - Resilient to errors)
```json
{
  "mcpServers": {
    "rust-analyzer": {
      "command": "/path/to/rust-mcp/target/release/rustmcp",
      "args": ["--transport", "tcp", "--port", "3333"],
      "env": {
        "RUST_ANALYZER_PATH": "/custom/path/to/rust-analyzer"
      }
    }
  }
}
```

Note: Since TCP is the default transport, you can omit the transport argument:
```json
{
  "mcpServers": {
    "rust-analyzer": {
      "command": "/path/to/rust-mcp/target/release/rustmcp",
      "args": []
    }
  }
}
```

#### Option 2: Stdio Transport (Legacy)
```json
{
  "mcpServers": {
    "rust-analyzer": {
      "command": "/path/to/rust-mcp/target/release/rustmcp",
      "args": ["--transport", "stdio"]
    }
  }
}
```

### Roo Configuration

Add to your Roo configuration file (typically `~/.roo/config.json`):

#### TCP Transport (Recommended)
```json
{
  "mcp_servers": [
    {
      "name": "rust-analyzer",
      "command": "/path/to/rust-mcp/target/release/rustmcp",
      "args": ["--port", "3333"],
      "env": {
        "RUST_ANALYZER_PATH": "/custom/path/to/rust-analyzer"
      }
    }
  ]
}
```

#### Stdio Transport (Legacy)
```json
{
  "mcp_servers": [
    {
      "name": "rust-analyzer",
      "command": "/path/to/rust-mcp/target/release/rustmcp",
      "args": ["--transport", "stdio"],
      "env": {}
    }
  ]
}
```

### Other MCP Clients

For any MCP-compatible client:

#### TCP Transport (Recommended)
1. Start the server: `/path/to/rust-mcp/target/release/rustmcp`
2. Configure your client to connect to `tcp://localhost:3333`

#### Stdio Transport
Configure your client to run:
```bash
/path/to/rust-mcp/target/release/rustmcp --transport stdio
```

## Usage Examples

Once configured, you can use the tools through your AI assistant. Here are some example prompts:

### Code Analysis
```
"Find all references to the `Config` struct in this Rust project"
"Show me the definition of the `parse_args` function"
"Check for compiler errors in src/main.rs"
"Search for all symbols matching 'user' in the workspace"
```

### Code Generation
```
"Generate a struct called `User` with fields: name (String), age (u32), email (String), with Debug and Clone derives"
"Create an enum called `HttpStatus` with variants: Ok, NotFound, ServerError"
"Generate unit tests for the `calculate_total` function"
"Generate a Display trait implementation for the User struct"
```

### Refactoring
```
"Rename the variable `data` to `user_input` throughout the codebase"
"Extract this code block into a separate function called `validate_input`"
"Inline the `helper_function` call on line 42"
"Organize all import statements in src/lib.rs"
"Format all the code in src/lib.rs"
```

### Quality Assurance
```
"Run clippy and apply all automatic fixes to improve code quality"
"Check for any lifetime or borrow checker issues in src/auth.rs"
```

### Project Management
```
"Analyze the Cargo.toml file and show dependency information"
"Run cargo check and report any compilation errors"
```

### Advanced Features
```
"Show me the type hierarchy for the symbol at line 15, character 8 in src/main.rs"
"Suggest crate dependencies for HTTP client functionality in this workspace"
"Create a new public module called 'auth' in src/auth.rs"
"Move the User struct and validate_user function from src/main.rs to src/user.rs"
"Change the signature of the process_data function to accept a reference instead of ownership"
```

## Architecture

The server is built with a modular architecture:

- **`src/main.rs`** - Entry point and server initialization
- **`src/lib.rs`** - Module declarations
- **`src/server/`** - MCP server implementation
  - `handler.rs` - Tool handlers and MCP server logic using rmcp crate
  - `parameters.rs` - Parameter type definitions for all tools
- **`src/analyzer/`** - rust-analyzer LSP client integration
  - `client.rs` - LSP client implementation and protocol handling
- **`src/tools/`** - Modular tool implementations
  - `types.rs` - Tool dispatcher and definitions
  - `analysis.rs` - Code analysis tools (find_definition, find_references, etc.)
  - `generation.rs` - Code generation tools (generate_struct, generate_enum, etc.)
  - `refactoring.rs` - Refactoring tools (rename_symbol, extract_function, etc.)
  - `formatting.rs` - Code formatting tools
  - `quality.rs` - Quality assurance tools (clippy, lifetimes)
  - `cargo.rs` - Project management tools
  - `navigation.rs` - Navigation tools (workspace_symbols)
  - `advanced.rs` - Advanced features (type hierarchy, dependencies, modules)

## Development

### Running in Development
```bash
cargo run
```

### Testing Individual Tools
The server exposes all tools through the MCP protocol. For debugging, you can:

1. Run the server: `cargo run`
2. Send MCP messages via stdin (JSON-RPC format)
3. Check server logs and responses

### Adding New Tools

1. Create the tool implementation function in the appropriate `src/tools/*.rs` file
2. Add parameter struct to `src/server/parameters.rs`
3. Add the tool to the `execute_tool` match statement in `src/tools/types.rs`
4. Add tool definition to `get_tools()` function in `src/tools/types.rs`
5. Add the corresponding `#[tool]` method to `RustMcpServer` in `src/server/handler.rs`
6. Add analyzer client method to `src/analyzer/client.rs` if needed

## Troubleshooting

### rust-analyzer Not Found
Ensure rust-analyzer is installed and accessible. The server will look for rust-analyzer in the following order:

1. The path specified by the `RUST_ANALYZER_PATH` environment variable
2. Default location: `~/.cargo/bin/rust-analyzer`

To use a custom path, set the environment variable:
```bash
export RUST_ANALYZER_PATH=/custom/path/to/rust-analyzer
```

Or configure it in your MCP client configuration (see Configuration section above).

### MCP Connection Issues
- Verify the server binary path in your MCP client configuration
- Check that the binary has execute permissions: `chmod +x target/release/rustmcp`
- Ensure no other processes are using the same MCP server name

### LSP Communication Errors
- Verify rust-analyzer works independently: `rust-analyzer --version`
- Check that your Rust project has a valid `Cargo.toml`
- Ensure the workspace path is correct when calling tools

### Debugging with Logging
The server uses the `tracing` crate for structured logging. Control log levels using the `RUST_LOG` environment variable:

```bash
# Run with info level (default)
cargo run

# Run with debug level for detailed logs
RUST_LOG=debug cargo run

# Debug specific modules
RUST_LOG=rustmcp::analyzer=debug cargo run

# Debug everything from rustmcp
RUST_LOG=rustmcp=debug cargo run
```

Logs include:
- Server initialization and tool execution
- rust-analyzer process management and stderr output
- LSP message exchange with detailed headers and content
- Timeout information for hanging operations

## Error Handling

The server includes comprehensive error handling:
- Timeouts for rust-analyzer initialization (30 seconds)
- Timeouts for LSP requests (10 seconds)  
- Graceful handling when rust-analyzer is not available
- Detailed error messages for debugging

### Malformed Message Handling

The server follows the MCP protocol specification for error handling:

1. **During Initialization**: If a client sends malformed JSON or doesn't follow the proper initialization sequence, the server will log the error and shut down. This is intentional - MCP requires proper initialization before any other communication.

2. **Protocol Compliance**: The server expects clients to follow the MCP protocol:
   - Send an `initialize` request first
   - Wait for the response
   - Send an `initialized` notification
   - Only then send tool calls or other requests

3. **TCP Transport (Default)**: The server now uses TCP transport by default, which provides excellent error resilience:
   - The server continues running even after malformed messages
   - Each connection is isolated - one bad client doesn't affect others
   - New connections can be established after errors
   - Perfect for production environments where resilience is important

4. **Stdio Transport Limitation**: When using stdio transport (`--transport stdio`), the server has limitations:
   - The rmcp library treats JSON parse errors as connection termination
   - With stdio transport, once the connection is broken, it cannot be re-established
   - The client must restart the server process to reconnect
   - This mode is maintained for backward compatibility only

Example of proper initialization:
```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"0.1.0","capabilities":{},"clientInfo":{"name":"my-client","version":"1.0.0"}}}
{"jsonrpc":"2.0","method":"initialized"}
```

## Contributing

1. Fork the repository
2. Create a feature branch
3. Implement your changes with tests
4. Submit a pull request

