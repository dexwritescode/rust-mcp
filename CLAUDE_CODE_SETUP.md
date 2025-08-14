# Setting up Rust MCP Server with Claude Code

## Quick Start

The Rust MCP Server provides a multi-workspace HTTP server that allows different clients to work with different Rust projects simultaneously.

### 1. Start the Server

```bash
# Build the project
cargo build --release

# Start the HTTP MCP server (default port 8080)
./target/release/rustmcp

# Or specify a custom port
./target/release/rustmcp --port 3000

# Or bind to all interfaces
./target/release/rustmcp --bind 0.0.0.0 --port 8080

# Or use short options
./target/release/rustmcp -b 0.0.0.0 -p 8080
```

### 2. Configure Claude Code

Add the rust-mcp server to your Claude Code configuration (`example-mcp-config.json`):

```json
{
  "mcpServers": {
    "rust-analyzer": {
      "type": "http",
      "url": "http://localhost:8080",
      "headers": {
        "X-Workspace-Path": "${PWD}",
        "X-Rust-Analyzer-Path": "${RUST_ANALYZER:-rust-analyzer}"
      }
    }
  }
}
```

#### Configuration Headers

- **`X-Workspace-Path`**: Specifies the workspace directory for rust-analyzer
  - `${PWD}` - Uses the current working directory
  - You can also specify an absolute path: `/path/to/your/rust/project`

- **`X-Rust-Analyzer-Path`**: Specifies the rust-analyzer binary location
  - Defaults to `rust-analyzer` (searches in PATH)
  - For Nix users: Add `export RUST_ANALYZER=$(which rust-analyzer)` to your `.envrc` file
  - You can specify a custom path: `/home/user/.cargo/bin/rust-analyzer`

### 3. Multi-Workspace Support

The server automatically manages separate rust-analyzer instances for each unique workspace path. This means:

- Multiple clients can connect to the same server
- Each workspace gets its own rust-analyzer instance
- Clients working on the same workspace share the same rust-analyzer instance
- No need to run multiple servers for different projects

## Features

When connected via Claude Code, you'll have access to all 19+ rust-analyzer tools:
- Code analysis (find definitions, references, diagnostics)
- Code generation (structs, enums, traits, tests)
- Refactoring (rename, extract, inline, organize imports)
- Project management (create modules, move items between files)
- And more!

## Claude.md

Maybe add some variation of the snippet below to your Claude.md file. If you're lucky, claude-code might actually use the tools.

```
# Tool Preferences

## Rust Development

When working with Rust code, always use the Rust-Analyzer MCP tools first before falling back to general tools. You will often want to start with `mcp__rust-analyzer__workspace_symbols`:

### Code Analysis & Navigation:
  - mcp__rust-analyzer__find_definition - Find symbol definitions
  - mcp__rust-analyzer__find_references - Find all references to a symbol
  - mcp__rust-analyzer__workspace_symbols - Search for symbols across the workspace
  - mcp__rust-analyzer__get_type_hierarchy - Get type hierarchy information

### Code Quality & Diagnostics:
  - mcp__rust-analyzer__get_diagnostics - Get compiler diagnostics
  - mcp__rust-analyzer__run_cargo_check - Run cargo check and parse errors
  - mcp__rust-analyzer__apply_clippy_suggestions - Apply clippy lint suggestions

### Refactoring & Code Generation:
  - mcp__rust-analyzer__rename_symbol - Rename symbols with scope awareness
  - mcp__rust-analyzer__extract_function - Extract code into new functions
  - mcp__rust-analyzer__inline_function - Inline function calls
  - mcp__rust-analyzer__generate_struct - Generate structs with fields and derives
  - mcp__rust-analyzer__generate_enum - Generate enums with variants
  - mcp__rust-analyzer__generate_trait_impl - Generate trait implementations
  - mcp__rust-analyzer__generate_tests - Generate unit tests for functions

### Project Management:
  - mcp__rust-analyzer__create_module - Create new modules
  - mcp__rust-analyzer__move_items - Move code items between files
  - mcp__rust-analyzer__organize_imports - Organize and sort imports
  - mcp__rust-analyzer__format_code - Apply rustfmt formatting

Only fall back to general file reading/editing tools if the Rust-Analyzer tools can't handle the specific task.
```
