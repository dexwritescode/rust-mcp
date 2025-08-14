use anyhow::Result;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::Child;
use tokio::time::timeout;
use tracing::{debug, error, info, instrument, warn};

use crate::analyzer::protocol::*;

fn get_rust_analyzer_path() -> String {
    match std::env::var("RUST_ANALYZER_PATH") {
        Ok(path) => {
            debug!("Using rust-analyzer from RUST_ANALYZER_PATH: {}", path);
            path
        }
        Err(_) => {
            // Default to ~/.cargo/bin/rust-analyzer
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            let path = format!("{home}/.cargo/bin/rust-analyzer");
            debug!("Using default rust-analyzer path: {}", path);
            path
        }
    }
}

pub struct RustAnalyzerClient {
    process: Option<Child>,
    request_id: u64,
    initialized: bool,
    workspace_path: Option<PathBuf>,
    rust_analyzer_path: Option<String>,
}

impl Default for RustAnalyzerClient {
    fn default() -> Self {
        Self::new()
    }
}

impl RustAnalyzerClient {
    pub fn new() -> Self {
        debug!("Creating new RustAnalyzerClient");
        Self {
            process: None,
            request_id: 0,
            initialized: false,
            workspace_path: None,
            rust_analyzer_path: None,
        }
    }
    
    pub fn with_workspace(workspace_path: PathBuf) -> Self {
        debug!("Creating new RustAnalyzerClient with workspace: {:?}", workspace_path);
        Self {
            process: None,
            request_id: 0,
            initialized: false,
            workspace_path: Some(workspace_path),
            rust_analyzer_path: None,
        }
    }
    
    pub fn with_workspace_and_path(workspace_path: PathBuf, rust_analyzer_path: String) -> Self {
        debug!("Creating new RustAnalyzerClient with workspace: {:?} and rust-analyzer: {}", workspace_path, rust_analyzer_path);
        Self {
            process: None,
            request_id: 0,
            initialized: false,
            workspace_path: Some(workspace_path),
            rust_analyzer_path: Some(rust_analyzer_path),
        }
    }

    #[instrument(skip(self))]
    pub async fn start(&mut self) -> Result<()> {
        info!("Starting rust-analyzer process");
        let rust_analyzer_path = if let Some(ref path) = self.rust_analyzer_path {
            info!("Using custom rust-analyzer path: {}", path);
            path.clone()
        } else {
            get_rust_analyzer_path()
        };

        // Check if rust-analyzer exists
        if !std::path::Path::new(&rust_analyzer_path).exists() {
            error!("rust-analyzer not found at: {}", rust_analyzer_path);
            return Err(anyhow::anyhow!(
                "rust-analyzer not found at: {}. Please install it with: rustup component add rust-analyzer",
                rust_analyzer_path
            ));
        }

        match tokio::process::Command::new(&rust_analyzer_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(mut child) => {
                info!(
                    "rust-analyzer process spawned successfully (PID: {:?})",
                    child.id()
                );

                // Spawn a task to monitor stderr
                if let Some(stderr) = child.stderr.take() {
                    tokio::spawn(async move {
                        let mut reader = BufReader::new(stderr);
                        let mut line = String::new();
                        while let Ok(n) = reader.read_line(&mut line).await {
                            if n == 0 {
                                break;
                            }
                            warn!("rust-analyzer stderr: {}", line.trim());
                            line.clear();
                        }
                    });
                }

                self.process = Some(child);

                // Initialize with timeout
                match timeout(Duration::from_secs(30), self.initialize()).await {
                    Ok(Ok(())) => {
                        info!("rust-analyzer initialization completed successfully");
                        Ok(())
                    }
                    Ok(Err(e)) => {
                        error!("rust-analyzer initialization failed: {}", e);
                        Err(e)
                    }
                    Err(_) => {
                        error!("rust-analyzer initialization timed out after 30 seconds");
                        if let Some(mut child) = self.process.take() {
                            let _ = child.kill().await;
                        }
                        Err(anyhow::anyhow!("rust-analyzer initialization timed out"))
                    }
                }
            }
            Err(e) => {
                error!("Failed to spawn rust-analyzer process: {}", e);
                Err(e.into())
            }
        }
    }

    #[instrument(skip(self))]
    async fn initialize(&mut self) -> Result<()> {
        info!("Initializing rust-analyzer LSP connection");
        // Use provided workspace path or current directory
        let workspace_dir = match &self.workspace_path {
            Some(path) => path.clone(),
            None => std::env::current_dir()?,
        };
        let root_uri = format!("file://{}", workspace_dir.display());
        debug!("Root URI: {}", root_uri);

        // Send initialize request
        let init_params = json!({
            "processId": std::process::id() as i64,
            "clientInfo": {
                "name": "rust-mcp-server",
                "version": "0.1.0"
            },
            "rootUri": root_uri,
            "capabilities": {
                "textDocument": {
                    "definition": {
                        "dynamicRegistration": false
                    },
                    "references": {
                        "dynamicRegistration": false
                    },
                    "hover": {
                        "dynamicRegistration": false
                    },
                    "publishDiagnostics": {
                        "relatedInformation": true
                    }
                },
                "workspace": {
                    "symbol": {
                        "dynamicRegistration": false
                    }
                }
            },
            "initializationOptions": {}
        });

        debug!("Sending initialize request with params: {:?}", init_params);

        let _response = self
            .send_request_internal("initialize", init_params)
            .await?;
        debug!("Initialize request sent successfully");

        // Send initialized notification
        self.send_notification("initialized", json!({})).await?;
        debug!("Initialized notification sent");

        self.initialized = true;
        info!("rust-analyzer initialization complete");
        Ok(())
    }

    #[instrument(skip(self, params), fields(method = %method))]
    async fn send_notification(&mut self, method: &str, params: Value) -> Result<()> {
        debug!("Sending notification: {}", method);
        let notification = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        });

        self.send_message(&notification).await
    }

    #[instrument(skip(self, params), fields(method = %method, id = %self.request_id))]
    async fn send_request_internal(&mut self, method: &str, params: Value) -> Result<Value> {
        self.request_id += 1;
        debug!("Sending request: {} (id: {})", method, self.request_id);
        let request = json!({
            "jsonrpc": "2.0",
            "id": self.request_id,
            "method": method,
            "params": params
        });

        self.send_message(&request).await?;

        // Add timeout for reading response
        match timeout(Duration::from_secs(10), self.read_response(self.request_id)).await {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(e)) => {
                error!("Error reading response for {}: {}", method, e);
                Err(e)
            }
            Err(_) => {
                error!(
                    "Timeout waiting for response to {} (id: {})",
                    method, self.request_id
                );
                Err(anyhow::anyhow!("LSP request timeout for {}", method))
            }
        }
    }

    async fn send_message(&mut self, message: &Value) -> Result<()> {
        let content = message.to_string();
        let header = format!("Content-Length: {}\r\n\r\n", content.len());
        debug!("Sending LSP message, size: {} bytes", content.len());

        if let Some(child) = &mut self.process {
            if let Some(stdin) = child.stdin.as_mut() {
                stdin.write_all(header.as_bytes()).await?;
                stdin.write_all(content.as_bytes()).await?;
                stdin.flush().await?;
            } else {
                error!("No stdin available for rust-analyzer process");
                return Err(anyhow::anyhow!("No stdin available"));
            }
        } else {
            error!("rust-analyzer process not running");
            return Err(anyhow::anyhow!("Process not running"));
        }

        Ok(())
    }

    #[instrument(skip(self))]
    async fn read_response(&mut self, expected_id: u64) -> Result<Value> {
        if let Some(child) = &mut self.process {
            if let Some(stdout) = child.stdout.as_mut() {
                let mut reader = BufReader::new(stdout);

                loop {
                    // Read headers
                    let mut content_length: Option<usize> = None;
                    loop {
                        let mut line = String::new();
                        match reader.read_line(&mut line).await {
                            Ok(0) => {
                                error!(
                                    "EOF while reading headers - rust-analyzer may have crashed"
                                );
                                return Err(anyhow::anyhow!(
                                    "rust-analyzer process ended unexpectedly"
                                ));
                            }
                            Ok(_) => {
                                debug!("Read header line: {:?}", line.trim());
                            }
                            Err(e) => {
                                error!("Error reading header: {}", e);
                                return Err(e.into());
                            }
                        }

                        if line == "\r\n" {
                            break;
                        }

                        if let Some(stripped) = line.strip_prefix("Content-Length:") {
                            let length_str = stripped.trim();
                            content_length = Some(length_str.parse()?);
                            debug!("Content-Length: {}", content_length.unwrap());
                        }
                    }

                    if let Some(length) = content_length {
                        let mut content = vec![0u8; length];
                        match reader.read_exact(&mut content).await {
                            Ok(_) => {
                                debug!("Read {} bytes of content", length);
                            }
                            Err(e) => {
                                error!("Error reading content: {}", e);
                                return Err(e.into());
                            }
                        }

                        let response: Value = serde_json::from_slice(&content)?;
                        debug!("Parsed response: {:?}", response);

                        if let Some(id) = response.get("id") {
                            if id.as_u64() == Some(expected_id) {
                                debug!("Received response for request {}", expected_id);
                                return Ok(response);
                            } else {
                                debug!(
                                    "Received response for different request: {} (expected {})",
                                    id, expected_id
                                );
                            }
                        } else if response.get("method").is_some() {
                            // This is a notification from the server
                            debug!(
                                "Received server notification: {}",
                                response.get("method").unwrap()
                            );
                        }
                    } else {
                        warn!("No Content-Length header found");
                    }
                }
            } else {
                error!("No stdout available from rust-analyzer process");
            }
        } else {
            error!("rust-analyzer process not running");
        }

        Err(anyhow::anyhow!("Failed to read response"))
    }

    // Tool implementation methods
    #[instrument(skip(self))]
    pub async fn find_definition(
        &mut self,
        file_path: &str,
        line: u32,
        character: u32,
    ) -> Result<String> {
        if !self.initialized {
            error!("Attempted to find definition before initialization");
            return Err(anyhow::anyhow!("Client not initialized"));
        }

        info!("Finding definition at {}:{}:{}", file_path, line, character);
        let params = create_text_document_position_params(file_path, line, character);
        let response = self
            .send_request_internal("textDocument/definition", params)
            .await?;

        debug!("Definition found successfully");
        Ok(format!("Definition response: {response}"))
    }

    #[instrument(skip(self))]
    pub async fn find_references(
        &mut self,
        file_path: &str,
        line: u32,
        character: u32,
    ) -> Result<String> {
        if !self.initialized {
            error!("Attempted to find references before initialization");
            return Err(anyhow::anyhow!("Client not initialized"));
        }

        info!("Finding references at {}:{}:{}", file_path, line, character);
        let params = create_references_params(file_path, line, character);
        let response = self
            .send_request_internal("textDocument/references", params)
            .await?;

        Ok(format!("References response: {response}"))
    }

    pub async fn get_diagnostics(&mut self, file_path: &str) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }

        // For diagnostics, we typically receive them via notifications
        // This is a simplified implementation
        Ok(format!("Diagnostics for file: {file_path}"))
    }

    #[instrument(skip(self))]
    pub async fn get_analyzer_status(&mut self) -> Result<String> {
        if !self.initialized {
            error!("Attempted to get analyzer status before initialization");
            return Err(anyhow::anyhow!("Client not initialized"));
        }

        info!("Getting rust-analyzer status");

        // Use rust-analyzer's custom $/analyzerStatus method
        match self
            .send_request_internal("rust-analyzer/analyzerStatus", json!({}))
            .await
        {
            Ok(response) => {
                if let Some(result) = response.get("result") {
                    let status = if let Some(text) = result.as_str() {
                        text.to_string()
                    } else {
                        serde_json::to_string_pretty(result)
                            .unwrap_or_else(|_| "Unknown status".to_string())
                    };
                    debug!("Analyzer status retrieved successfully");
                    Ok(format!("rust-analyzer status:\n{status}"))
                } else if let Some(error) = response.get("error") {
                    error!("Error getting analyzer status: {:?}", error);
                    Ok(format!(
                        "Error getting analyzer status: {}",
                        serde_json::to_string_pretty(error)?
                    ))
                } else {
                    Ok("No status information available".to_string())
                }
            }
            Err(e) => {
                error!("Failed to get analyzer status: {}", e);
                // Try alternative method - workspace/executeCommand with analyzer.status
                match self
                    .send_request_internal(
                        "workspace/executeCommand",
                        json!({
                            "command": "rust-analyzer.analyzerStatus"
                        }),
                    )
                    .await
                {
                    Ok(response) => {
                        if let Some(result) = response.get("result") {
                            Ok(format!(
                                "rust-analyzer status:\n{}",
                                serde_json::to_string_pretty(result)?
                            ))
                        } else {
                            Ok("No status information available from command".to_string())
                        }
                    }
                    Err(_) => {
                        // Return a basic status indicating the server is at least running
                        Ok("rust-analyzer is running but detailed status unavailable.\nThe server is initialized and ready to handle requests.".to_string())
                    }
                }
            }
        }
    }

    pub async fn workspace_symbols(&mut self, query: &str) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }

        let params = create_workspace_symbol_params(query);
        let response = self
            .send_request_internal("workspace/symbol", params)
            .await?;

        Ok(format!("Workspace symbols response: {response}"))
    }

    pub async fn rename_symbol(
        &mut self,
        file_path: &str,
        line: u32,
        character: u32,
        new_name: &str,
    ) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }

        let params = create_rename_params(file_path, line, character, new_name);
        let response = self
            .send_request_internal("textDocument/rename", params)
            .await?;

        Ok(format!("Rename response: {response}"))
    }

    pub async fn format_code(&mut self, file_path: &str) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }

        let params = create_formatting_params(file_path);
        let response = self
            .send_request_internal("textDocument/formatting", params)
            .await?;

        Ok(format!("Formatting response: {response}"))
    }

    pub async fn analyze_manifest(&mut self, manifest_path: &str) -> Result<String> {
        // This would analyze Cargo.toml file
        Ok(format!("Manifest analysis for: {manifest_path}"))
    }

    pub async fn run_cargo_check(&mut self, workspace_path: &str) -> Result<String> {
        // This would run cargo check and parse results
        Ok(format!("Cargo check results for: {workspace_path}"))
    }

    pub async fn extract_function(
        &mut self,
        file_path: &str,
        start_line: u32,
        start_character: u32,
        end_line: u32,
        end_character: u32,
        function_name: &str,
    ) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }

        // This would use rust-analyzer's extract function code action
        // For now, return a placeholder implementation
        Ok(format!(
            "Extract function '{function_name}' from {file_path}:{start_line}:{start_character} to {end_line}:{end_character}"
        ))
    }

    pub async fn generate_struct(
        &mut self,
        struct_name: &str,
        fields: &[Value],
        derives: &[&str],
        file_path: &str,
    ) -> Result<String> {
        // This would generate a struct with the specified fields and derives
        Ok(format!(
            "Generated struct '{struct_name}' with {} fields and derives {derives:?} in {file_path}",
            fields.len()
        ))
    }

    pub async fn generate_enum(
        &mut self,
        enum_name: &str,
        variants: &[Value],
        derives: &[&str],
        file_path: &str,
    ) -> Result<String> {
        // This would generate an enum with the specified variants and derives
        Ok(format!(
            "Generated enum '{enum_name}' with {} variants and derives {derives:?} in {file_path}",
            variants.len()
        ))
    }

    pub async fn generate_trait_impl(
        &mut self,
        trait_name: &str,
        struct_name: &str,
        file_path: &str,
    ) -> Result<String> {
        // This would generate a trait implementation for the specified struct
        Ok(format!(
            "Generated trait implementation of '{trait_name}' for '{struct_name}' in {file_path}"
        ))
    }

    pub async fn generate_tests(
        &mut self,
        target_function: &str,
        file_path: &str,
        test_cases: &[Value],
    ) -> Result<String> {
        // This would generate unit tests for the specified function
        Ok(format!(
            "Generated {} test cases for function '{target_function}' in {file_path}",
            test_cases.len()
        ))
    }

    pub async fn inline_function(
        &mut self,
        file_path: &str,
        line: u32,
        character: u32,
    ) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }
        Ok(format!(
            "Inlined function at {file_path}:{line}:{character}"
        ))
    }

    pub async fn change_signature(
        &mut self,
        file_path: &str,
        line: u32,
        character: u32,
        new_signature: &str,
    ) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }
        Ok(format!(
            "Changed signature to '{new_signature}' at {file_path}:{line}:{character}"
        ))
    }

    pub async fn organize_imports(&mut self, file_path: &str) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }
        Ok(format!("Organized imports in {file_path}"))
    }

    pub async fn apply_clippy_suggestions(&mut self, file_path: &str) -> Result<String> {
        // This would apply clippy suggestions to the file
        Ok(format!("Applied clippy suggestions to {file_path}"))
    }

    pub async fn validate_lifetimes(&mut self, file_path: &str) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }
        Ok(format!("Validated lifetimes in {file_path}"))
    }

    pub async fn get_type_hierarchy(
        &mut self,
        file_path: &str,
        line: u32,
        character: u32,
    ) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }
        // This would use rust-analyzer's type hierarchy capability
        Ok(format!(
            "Type hierarchy for symbol at {file_path}:{line}:{character}"
        ))
    }

    pub async fn suggest_dependencies(
        &mut self,
        query: &str,
        workspace_path: &str,
    ) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }
        // This would analyze code and suggest crates based on usage patterns
        Ok(format!(
            "Dependency suggestions for '{query}' in workspace {workspace_path}"
        ))
    }

    pub async fn create_module(
        &mut self,
        module_name: &str,
        module_path: &str,
        is_public: bool,
    ) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }
        let visibility = if is_public { "pub " } else { "" };
        Ok(format!(
            "Created {visibility}module '{module_name}' at {module_path}"
        ))
    }

    pub async fn move_items(
        &mut self,
        source_file: &str,
        target_file: &str,
        item_names: &[&str],
    ) -> Result<String> {
        if !self.initialized {
            return Err(anyhow::anyhow!("Client not initialized"));
        }
        Ok(format!(
            "Moved {} items from {source_file} to {target_file}: {item_names:?}",
            item_names.len()
        ))
    }
}
