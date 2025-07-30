#[cfg(test)]
mod tests {
    use super::super::http::*;
    use crate::server::RustMcpServer;
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
        routing::{get, post},
        Router,
    };
    use serde_json::json;
    use std::sync::Arc;
    use tokio::sync::{Mutex, RwLock};
    use tower::ServiceExt;
    
    // Helper to create a test app
    async fn create_test_app() -> Router {
        let mut server = RustMcpServer::new();
        // Don't fail tests if rust-analyzer isn't available
        let _ = server.start().await;
        
        let state = AppState {
            server: Arc::new(RwLock::new(server)),
            config: HttpServerConfig::default(),
            active_requests: Arc::new(Mutex::new(0)),
        };
        
        Router::new()
            .route("/health", get(health_check))
            .route("/tools", get(list_tools))
            .route("/tools/:tool_name", post(execute_tool))
            .with_state(state)
    }
    
    #[tokio::test]
    async fn test_health_endpoint() {
        let app = create_test_app().await;
        
        let response = app
            .oneshot(Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap())
            .await
            .unwrap();
        
        assert_eq!(response.status(), StatusCode::OK);
        
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        
        assert_eq!(json["status"], "healthy");
        assert!(json["active_requests"].is_number());
        assert!(json["available_tools"].is_array());
    }
    
    #[tokio::test]
    async fn test_list_tools_endpoint() {
        let app = create_test_app().await;
        
        let response = app
            .oneshot(Request::builder()
                .uri("/tools")
                .body(Body::empty())
                .unwrap())
            .await
            .unwrap();
        
        assert_eq!(response.status(), StatusCode::OK);
        
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let tools: Vec<serde_json::Value> = serde_json::from_slice(&body).unwrap();
        
        assert!(!tools.is_empty());
        assert!(tools.iter().all(|t| t["name"].is_string()));
        assert!(tools.iter().all(|t| t["description"].is_string()));
    }
    
    #[tokio::test]
    async fn test_execute_tool_success() {
        let app = create_test_app().await;
        
        let request = json!({
            "params": {}
        });
        
        let response = app
            .oneshot(Request::builder()
                .method("POST")
                .uri("/tools/get_analysis_stats")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap())
            .await
            .unwrap();
        
        assert_eq!(response.status(), StatusCode::OK);
        
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let result: ToolResponse = serde_json::from_slice(&body).unwrap();
        
        assert!(result.success);
        assert!(result.result.is_some());
        assert!(result.error.is_none());
    }
    
    #[tokio::test]
    async fn test_execute_nonexistent_tool() {
        let app = create_test_app().await;
        
        let request = json!({
            "params": {}
        });
        
        let response = app
            .oneshot(Request::builder()
                .method("POST")
                .uri("/tools/nonexistent_tool")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap())
            .await
            .unwrap();
        
        assert_eq!(response.status(), StatusCode::OK);
        
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let result: ToolResponse = serde_json::from_slice(&body).unwrap();
        
        assert!(!result.success);
        assert!(result.result.is_none());
        assert!(result.error.is_some());
        assert!(result.error.unwrap().contains("Unknown tool"));
    }
    
    #[tokio::test]
    async fn test_malformed_json_request() {
        let app = create_test_app().await;
        
        let response = app
            .oneshot(Request::builder()
                .method("POST")
                .uri("/tools/get_analysis_stats")
                .header("content-type", "application/json")
                .body(Body::from("invalid json"))
                .unwrap())
            .await
            .unwrap();
        
        // Axum should handle JSON parsing errors
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
    
    #[tokio::test]
    async fn test_concurrent_request_limit() {
        let mut server = RustMcpServer::new();
        let _ = server.start().await;
        
        let config = HttpServerConfig {
            max_concurrent_requests: 2,
            ..Default::default()
        };
        
        let state = AppState {
            server: Arc::new(RwLock::new(server)),
            config,
            active_requests: Arc::new(Mutex::new(2)), // Already at limit
        };
        
        let app = Router::new()
            .route("/tools/:tool_name", post(execute_tool))
            .with_state(state);
        
        let request = json!({
            "params": {}
        });
        
        let response = app
            .oneshot(Request::builder()
                .method("POST")
                .uri("/tools/get_analysis_stats")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap())
            .await
            .unwrap();
        
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let error: ErrorResponse = serde_json::from_slice(&body).unwrap();
        
        assert_eq!(error.error, "Too many concurrent requests");
    }
    
    #[tokio::test]
    async fn test_error_response_serialization() {
        let error = ErrorResponse {
            error: "Test error".to_string(),
            code: 500,
        };
        
        let json = serde_json::to_value(&error).unwrap();
        assert_eq!(json["error"], "Test error");
        assert_eq!(json["code"], 500);
    }
    
    #[tokio::test]
    async fn test_tool_response_serialization() {
        let response = ToolResponse {
            success: true,
            result: Some(json!({"data": "test"})),
            error: None,
        };
        
        let json = serde_json::to_value(&response).unwrap();
        assert_eq!(json["success"], true);
        assert_eq!(json["result"]["data"], "test");
        assert!(json["error"].is_null());
    }
}