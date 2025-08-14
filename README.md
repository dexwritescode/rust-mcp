# Rust MCP Server

MCP server providing rust-analyzer integration for Claude Code, with multi-workspace support.

## Quick Start

```bash
# Build
cargo build --release

# Run with defaults (port 8080, localhost)
./target/release/rustmcp

# Custom port
./target/release/rustmcp --port 9000

# Bind to all interfaces (for remote access)
./target/release/rustmcp --bind 0.0.0.0 --port 8080
```

## Claude Code Configuration

Add to your Claude Code MCP config:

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

### Configuration Headers

- **`X-Workspace-Path`**: The Rust project to analyze
  - `${PWD}` - Current directory (default)
  - Or specify absolute path: `/path/to/rust/project`
  
- **`X-Rust-Analyzer-Path`**: Custom rust-analyzer binary
  - Defaults to `rust-analyzer` in PATH
  - For Nix: `export RUST_ANALYZER=$(which rust-analyzer)` in `.envrc`

## Multi-Workspace Support

The server automatically manages separate rust-analyzer instances per workspace:
- Multiple clients can connect to the same server
- Each unique workspace path gets its own rust-analyzer instance
- Clients on the same workspace share the analyzer instance

## Prerequisites

- Rust toolchain (1.70+)
- rust-analyzer installed (`rustup component add rust-analyzer`)

## Available Tools (19+)

### Code Analysis
- `find_definition` - Navigate to symbol definitions
- `find_references` - Find all symbol uses  
- `get_diagnostics` - Get compiler errors/warnings
- `workspace_symbols` - Search project symbols

### Code Generation
- `generate_struct` - Create structs with derives
- `generate_enum` - Create enums with variants
- `generate_trait_impl` - Generate trait implementations
- `generate_tests` - Create unit tests

### Refactoring
- `rename_symbol` - Rename with scope awareness
- `extract_function` - Extract code into functions
- `inline_function` - Inline function calls
- `organize_imports` - Sort and organize imports
- `format_code` - Apply rustfmt

### Quality & Project Management
- `apply_clippy_suggestions` - Apply clippy fixes
- `run_cargo_check` - Run cargo check
- `create_module` - Create new modules
- `move_items` - Move code between files

See [CLAUDE_CODE_SETUP.md](CLAUDE_CODE_SETUP.md) for complete documentation.

## Troubleshooting

### Server won't start
```bash
# Check rust-analyzer is installed
rust-analyzer --version

# Run with debug logging
RUST_LOG=debug ./target/release/rustmcp
```

### Connection issues
- Verify the URL matches your server settings
- Check firewall allows the port
- Try `127.0.0.1` instead of `localhost`