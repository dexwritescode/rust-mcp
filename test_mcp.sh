#!/bin/bash

# Test MCP server with proper handshake
(
echo '{"jsonrpc": "2.0", "method": "initialize", "params": {"protocolVersion": "0.1.0", "capabilities": {"tools": {}}, "clientInfo": {"name": "test-client", "version": "1.0.0"}}, "id": 1}'
sleep 0.1
echo '{"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}}'
sleep 0.1
echo '{"jsonrpc": "2.0", "method": "tools/list", "id": 2}'
sleep 0.1
) | ./target/release/rustmcp --transport stdio