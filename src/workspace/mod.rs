use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error};

use crate::analyzer::RustAnalyzerClient;

/// Unique identifier for a client connection
#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct ConnectionId(pub String);

/// Manages multiple rust-analyzer instances for different workspaces
pub struct WorkspaceManager {
    /// Maps workspace paths (or workspace:analyzer combinations) to their rust-analyzer instances
    instances: HashMap<PathBuf, Arc<RwLock<RustAnalyzerClient>>>,
}

impl WorkspaceManager {
    pub fn new() -> Self {
        info!("Creating new WorkspaceManager");
        Self {
            instances: HashMap::new(),
        }
    }
    
    
    /// Get or create a rust-analyzer instance for a workspace (stateless approach)
    pub async fn get_or_create_analyzer(
        &mut self,
        workspace_path: PathBuf,
        rust_analyzer_path: Option<String>,
    ) -> Result<Arc<RwLock<RustAnalyzerClient>>> {
        // For stateless approach, we use a key that combines workspace and analyzer path
        let key = if let Some(ref ra_path) = rust_analyzer_path {
            // Include rust-analyzer path in the key so different paths get different instances
            format!("{}:{}", workspace_path.display(), ra_path)
        } else {
            workspace_path.display().to_string()
        };
        let key_path = PathBuf::from(&key);
        
        // Check if we already have an instance for this combination
        if let Some(existing) = self.instances.get(&key_path) {
            info!("Reusing existing rust-analyzer instance for key: {}", key);
            return Ok(existing.clone());
        }
        
        info!("Creating new rust-analyzer instance for workspace: {:?}, analyzer: {:?}", workspace_path, rust_analyzer_path);
        
        // Create new rust-analyzer client
        let mut client = if let Some(ra_path) = rust_analyzer_path {
            RustAnalyzerClient::with_workspace_and_path(workspace_path.clone(), ra_path)
        } else {
            RustAnalyzerClient::with_workspace(workspace_path.clone())
        };
        
        // Try to start it
        match client.start().await {
            Ok(()) => {
                info!("Successfully started rust-analyzer for workspace {:?}", workspace_path);
            }
            Err(e) => {
                error!("Failed to start rust-analyzer for workspace {:?}: {}", workspace_path, e);
                // Continue anyway - some functionality may still work
            }
        }
        
        let analyzer = Arc::new(RwLock::new(client));
        self.instances.insert(key_path, analyzer.clone());
        
        Ok(analyzer)
    }
    
    
    /// Get information about active workspaces
    pub fn get_workspace_info(&self) -> Vec<WorkspaceInfo> {
        self.instances
            .keys()
            .map(|path| {
                WorkspaceInfo {
                    path: path.clone(),
                    connection_count: 0, // No longer tracking connections
                }
            })
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct WorkspaceInfo {
    pub path: PathBuf,
    pub connection_count: usize,
}

impl Default for WorkspaceManager {
    fn default() -> Self {
        Self::new()
    }
}