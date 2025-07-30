use anyhow::Result;
use rustmcp::transport::{HttpServer, HttpServerConfig};
use serde_json::{Value, json};
use std::net::TcpListener;
use std::time::Duration;
use tokio::time::sleep;

// Helper to find an available port
fn find_available_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[tokio::test]
async fn test_full_http_server_e2e() -> Result<()> {
    // Start server on random port
    let port = find_available_port();
    let config = HttpServerConfig {
        bind_addr: "127.0.0.1".to_string(),
        port,
        ..Default::default()
    };

    // Start server in background
    let server_handle = tokio::spawn(async move {
        let server = HttpServer::new(config);
        let _ = server.run().await;
    });

    // Wait for server to start
    sleep(Duration::from_secs(1)).await;

    let client = reqwest::Client::new();
    let base_url = format!("http://127.0.0.1:{}", port);

    // Test 1: Health check
    println!("Testing health endpoint...");
    let health_response = client.get(format!("{}/health", base_url)).send().await?;

    assert_eq!(health_response.status(), 200);
    let health_json: Value = health_response.json().await?;
    assert_eq!(health_json["status"], "healthy");
    println!("✓ Health check passed");

    // Test 2: List tools
    println!("Testing list tools endpoint...");
    let tools_response = client.get(format!("{}/tools", base_url)).send().await?;

    assert_eq!(tools_response.status(), 200);
    let tools: Vec<Value> = tools_response.json().await?;
    assert!(!tools.is_empty());
    println!("✓ Found {} tools", tools.len());

    // Test 3: Execute a simple tool
    println!("Testing tool execution...");
    let tool_response = client
        .post(format!("{}/tools/get_analysis_stats", base_url))
        .json(&json!({
            "params": {}
        }))
        .send()
        .await?;

    assert_eq!(tool_response.status(), 200);
    let tool_result: Value = tool_response.json().await?;
    assert_eq!(tool_result["success"], true);
    println!("✓ Tool execution passed");

    // Test 4: Error handling - invalid tool
    println!("Testing error handling...");
    let error_response = client
        .post(format!("{}/tools/invalid_tool", base_url))
        .json(&json!({
            "params": {}
        }))
        .send()
        .await?;

    assert_eq!(error_response.status(), 200);
    let error_result: Value = error_response.json().await?;
    assert_eq!(error_result["success"], false);
    assert!(
        error_result["error"]
            .as_str()
            .unwrap()
            .contains("Unknown tool")
    );
    println!("✓ Error handling passed");

    // Test 5: Malformed JSON
    println!("Testing malformed JSON handling...");
    let malformed_response = client
        .post(format!("{}/tools/get_analysis_stats", base_url))
        .header("content-type", "application/json")
        .body("invalid json")
        .send()
        .await?;

    assert_eq!(malformed_response.status(), 400);
    println!("✓ Malformed JSON handling passed");

    // Test 6: Concurrent requests
    println!("Testing concurrent requests...");
    let mut handles = vec![];
    for _i in 0..5 {
        let client = client.clone();
        let url = format!("{}/tools/get_analysis_stats", base_url);
        let handle =
            tokio::spawn(
                async move { client.post(url).json(&json!({ "params": {} })).send().await },
            );
        handles.push(handle);
    }

    let mut success_count = 0;
    for handle in handles {
        if let Ok(Ok(response)) = handle.await {
            if response.status() == 200 {
                success_count += 1;
            }
        }
    }

    assert!(success_count >= 3); // At least some should succeed
    println!(
        "✓ Concurrent requests handled ({}/5 succeeded)",
        success_count
    );

    // Cleanup
    server_handle.abort();

    println!("\n✅ All E2E tests passed!");

    Ok(())
}

#[tokio::test]
async fn test_resilience_server_continues_after_errors() -> Result<()> {
    // This test verifies the server continues running after various errors
    let port = find_available_port();
    let config = HttpServerConfig {
        bind_addr: "127.0.0.1".to_string(),
        port,
        max_concurrent_requests: 2, // Low limit for testing
        ..Default::default()
    };

    let server_handle = tokio::spawn(async move {
        let server = HttpServer::new(config);
        let _ = server.run().await;
    });

    sleep(Duration::from_secs(1)).await;

    let client = reqwest::Client::new();
    let base_url = format!("http://127.0.0.1:{}", port);

    // Send various problematic requests
    let test_cases = vec![
        ("Malformed JSON", "not json", 400),
        ("Empty body", "", 400),
        ("Wrong content type", "test", 415),
    ];

    for (test_name, body, _expected_status) in test_cases {
        println!("Testing resilience: {}", test_name);
        let _ = client
            .post(format!("{}/tools/test", base_url))
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await;
    }

    // Server should still be responsive
    let health_response = client.get(format!("{}/health", base_url)).send().await?;

    assert_eq!(health_response.status(), 200);
    println!("✓ Server still healthy after errors");

    server_handle.abort();

    Ok(())
}
