# HTTP Transport for Rust MCP Server

## Overview

The HTTP transport provides a resilient, REST-based interface to the Rust MCP server. Unlike stdio transport, the HTTP server continues running even when encountering malformed requests or errors, making it ideal for production environments.

## Features

- **Maximum Resilience**: Server continues running regardless of client errors
- **RESTful API**: Simple HTTP endpoints for all MCP operations
- **Health Monitoring**: Built-in health check endpoint with server status
- **Concurrent Requests**: Supports multiple simultaneous clients
- **Request Timeouts**: Configurable timeouts prevent hanging operations
- **Error Recovery**: Graceful error handling with detailed responses
- **WebSocket Support**: Future support for bidirectional communication

## Running the HTTP Server

```bash
# Default configuration (port 8080)
cargo run -- --transport http

# Custom port and bind address
cargo run -- --transport http --port 9000 --bind 0.0.0.0
```

## API Endpoints

### Health Check
```bash
GET /health

Response:
{
  "status": "healthy",
  "rust_analyzer_available": true,
  "active_requests": 0,
  "available_tools": ["find_definition", "get_diagnostics", ...]
}
```

### List Tools
```bash
GET /tools

Response:
[
  {
    "name": "find_definition",
    "description": "Find the definition of a symbol at a given position",
    "input_schema": { ... }
  },
  ...
]
```

### Execute Tool
```bash
POST /tools/{tool_name}
Content-Type: application/json

Request:
{
  "params": {
    "file_path": "src/main.rs",
    "line": 10,
    "character": 5
  }
}

Response:
{
  "success": true,
  "result": {
    "content": [ ... ]
  },
  "error": null
}
```

### WebSocket (Future)
```bash
GET /ws
Upgrade: websocket
```

## Error Handling

The HTTP server provides comprehensive error handling:

1. **Invalid Tool Name**: Returns 200 with error in response body
2. **Malformed JSON**: Returns 400 Bad Request
3. **Request Timeout**: Returns 504 Gateway Timeout
4. **Too Many Requests**: Returns 503 Service Unavailable
5. **Internal Errors**: Returns 500 with error details

## Configuration

The HTTP server can be configured through `HttpServerConfig`:

```rust
HttpServerConfig {
    bind_addr: "127.0.0.1",
    port: 8080,
    request_timeout: Duration::from_secs(30),
    max_concurrent_requests: 100,
}
```

## Testing

Run the test script to verify HTTP server functionality:

```bash
./test_http_server.sh
```

## Advantages over Other Transports

- **Resilience**: Unlike stdio, doesn't exit on protocol errors
- **Scalability**: Supports multiple concurrent clients
- **Monitoring**: Built-in health checks and metrics
- **Standard Protocol**: Works with any HTTP client
- **Network Ready**: Can be deployed behind load balancers

## Future Enhancements

- WebSocket implementation for real-time notifications
- Authentication and authorization
- Rate limiting per client
- Metrics endpoint for Prometheus
- Request/response logging middleware
- HTTPS support with TLS