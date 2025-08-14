use anyhow::Result;
use rmcp::ServerHandler;
use rmcp::model::{ServerInfo, ServerCapabilities, ProtocolVersion, Implementation};
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, error};

use crate::tools::{ToolDefinition, execute_tool};
use crate::workspace::WorkspaceManager;

/// Multi-workspace MCP server that manages multiple rust-analyzer instances
#[derive(Clone)]
pub struct MultiWorkspaceServer {
    workspace_manager: Arc<RwLock<WorkspaceManager>>,
}

impl MultiWorkspaceServer {
    pub fn new() -> Self {
        debug!("Creating new MultiWorkspaceServer instance");
        Self {
            workspace_manager: Arc::new(RwLock::new(WorkspaceManager::new())),
        }
    }

    /// Get list of available tools
    pub async fn list_tools(&self) -> Vec<ToolDefinition> {
        crate::tools::get_tools()
    }

    /// Call a tool with specific workspace and rust-analyzer path (stateless)
    pub async fn call_tool_stateless(
        &self,
        workspace_path: std::path::PathBuf,
        rust_analyzer_path: Option<String>,
        tool_name: &str,
        args: Value,
    ) -> Result<Value> {
        let mut manager = self.workspace_manager.write().await;
        
        let analyzer = manager
            .get_or_create_analyzer(workspace_path, rust_analyzer_path)
            .await?;
        
        let mut analyzer_guard = analyzer.write().await;
        
        match execute_tool(tool_name, args, &mut analyzer_guard).await {
            Ok(result) => {
                // Convert ToolResult to Value for response
                let response = serde_json::json!({
                    "content": result.content,
                });
                Ok(response)
            }
            Err(e) => {
                error!("Tool {} failed: {}", tool_name, e);
                Err(e)
            }
        }
    }
    
    /// Get workspace information
    pub async fn get_workspace_info(&self) -> Vec<crate::workspace::WorkspaceInfo> {
        let manager = self.workspace_manager.read().await;
        manager.get_workspace_info()
    }
}

impl Default for MultiWorkspaceServer {
    fn default() -> Self {
        Self::new()
    }
}

impl ServerHandler for MultiWorkspaceServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::V_2024_11_05,
            capabilities: ServerCapabilities::builder()
                .enable_tools()
                .build(),
            server_info: Implementation::from_build_env(),
            instructions: Some("Multi-workspace Rust MCP Server providing rust-analyzer integration. Specify your workspace in the rootUri during initialization.".to_string()),
        }
    }
}