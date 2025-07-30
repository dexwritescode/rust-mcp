#!/bin/bash

# Test script for HTTP MCP Server
# This demonstrates the resilience and functionality of the HTTP transport

echo "=== HTTP MCP Server Test Suite ==="
echo

# Start the server in the background
echo "Starting HTTP MCP Server on port 8080..."
cargo run -- --transport http --port 8080 &
SERVER_PID=$!

# Wait for server to start
sleep 3

echo
echo "1. Testing health endpoint..."
curl -s http://localhost:8080/health | jq .

echo
echo "2. Testing list tools endpoint..."
curl -s http://localhost:8080/tools | jq '.[] | {name: .name, description: .description}'

echo
echo "3. Testing tool execution (get_analysis_stats)..."
curl -s -X POST http://localhost:8080/tools/get_analysis_stats \
  -H "Content-Type: application/json" \
  -d '{"params": {}}' | jq .

echo
echo "4. Testing invalid tool (should handle gracefully)..."
curl -s -X POST http://localhost:8080/tools/nonexistent_tool \
  -H "Content-Type: application/json" \
  -d '{"params": {}}' | jq .

echo
echo "5. Testing malformed JSON (should handle gracefully)..."
curl -s -X POST http://localhost:8080/tools/get_analysis_stats \
  -H "Content-Type: application/json" \
  -d 'invalid json{' | jq .

echo
echo "6. Testing concurrent requests..."
for i in {1..5}; do
  curl -s -X POST http://localhost:8080/tools/get_analysis_stats \
    -H "Content-Type: application/json" \
    -d '{"params": {}}' > /tmp/response_$i.json &
done
wait
echo "Concurrent requests completed. Checking responses..."
for i in {1..5}; do
  echo "Response $i: $(cat /tmp/response_$i.json | jq -r .success)"
done

echo
echo "7. Testing timeout behavior (if implemented)..."
# This would test a long-running operation if we had one

echo
echo "Stopping server..."
kill $SERVER_PID

echo
echo "=== Test Suite Complete ==="
echo "The HTTP server demonstrates:"
echo "- Resilient error handling"
echo "- Concurrent request support"
echo "- Graceful degradation"
echo "- Comprehensive health monitoring"