//! Stdio transport for MCP server communication.
//!
//! Provides stdio-based transport for MCP servers with JSON-RPC
//! message framing, process startup/shutdown handling, and error recovery.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};

/// A JSON-RPC request message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    /// JSON-RPC version (must be "2.0").
    pub jsonrpc: String,
    /// Request ID.
    pub id: serde_json::Value,
    /// Method name.
    pub method: String,
    /// Parameters (can be null, array, or object).
    #[serde(default)]
    pub params: serde_json::Value,
}

impl JsonRpcRequest {
    /// Create a new JSON-RPC request.
    pub fn new(method: impl Into<String>, params: serde_json::Value) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static REQUEST_ID: AtomicU64 = AtomicU64::new(0);

        Self {
            jsonrpc: "2.0".to_string(),
            id: serde_json::Value::Number(REQUEST_ID.fetch_add(1, Ordering::Relaxed).into()),
            method: method.into(),
            params,
        }
    }

    /// Create a notification (no ID).
    pub fn notification(method: impl Into<String>) -> serde_json::Value {
        serde_json::json!({
            "jsonrpc": "2.0",
            "method": method.into(),
        })
    }
}

/// A JSON-RPC response message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    /// JSON-RPC version.
    pub jsonrpc: String,
    /// Response ID (null for errors).
    pub id: serde_json::Value,
    /// Result (if successful).
    #[serde(default)]
    pub result: Option<serde_json::Value>,
    /// Error (if failed).
    #[serde(default)]
    pub error: Option<JsonRpcError>,
}

impl JsonRpcResponse {
    /// Check if this is an error response.
    pub fn is_error(&self) -> bool {
        self.error.is_some()
    }

    /// Get the result or panic.
    pub fn unwrap_result(self) -> serde_json::Value {
        self.result.expect("Expected result in JSON-RPC response")
    }
}

/// A JSON-RPC error.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcError {
    /// Error code.
    pub code: i32,
    /// Error message.
    pub message: String,
    /// Additional data.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
}

impl JsonRpcError {
    /// Create a parse error (-32700).
    pub fn parse_error(msg: &str) -> Self {
        Self {
            code: -32700,
            message: msg.to_string(),
            data: None,
        }
    }

    /// Create an invalid request error (-32600).
    pub fn invalid_request(msg: &str) -> Self {
        Self {
            code: -32600,
            message: msg.to_string(),
            data: None,
        }
    }

    /// Create a method not found error (-32601).
    pub fn method_not_found(method: &str) -> Self {
        Self {
            code: -32601,
            message: format!("Method not found: {}", method),
            data: None,
        }
    }

    /// Create an internal error (-32603).
    pub fn internal_error(msg: &str) -> Self {
        Self {
            code: -32603,
            message: msg.to_string(),
            data: None,
        }
    }
}

/// Stdio server transport configuration.
#[derive(Debug, Clone)]
pub struct StdioServerTransportConfig {
    /// Command to execute.
    pub command: String,
    /// Command arguments.
    pub args: Vec<String>,
    /// Environment variables.
    pub env: HashMap<String, String>,
    /// Working directory.
    pub cwd: Option<String>,
    /// Startup timeout in seconds.
    pub startup_timeout_secs: u64,
}

impl Default for StdioServerTransportConfig {
    fn default() -> Self {
        Self {
            command: String::new(),
            args: Vec::new(),
            env: HashMap::new(),
            cwd: None,
            startup_timeout_secs: 30,
        }
    }
}

impl StdioServerTransportConfig {
    /// Create a new config.
    pub fn new(command: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            ..Default::default()
        }
    }

    /// Add an argument.
    pub fn with_arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    /// Add environment variable.
    pub fn with_env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.insert(key.into(), value.into());
        self
    }

    /// Set working directory.
    pub fn with_cwd(mut self, cwd: impl Into<String>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    /// Set startup timeout.
    pub fn with_timeout(mut self, secs: u64) -> Self {
        self.startup_timeout_secs = secs;
        self
    }
}

/// Stdio server transport state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportState {
    /// Not started.
    Idle,
    /// Starting up.
    Starting,
    /// Connected and ready.
    Connected,
    /// Shutting down.
    ShuttingDown,
    /// Disconnected.
    Disconnected,
}

impl std::fmt::Display for TransportState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransportState::Idle => write!(f, "Idle"),
            TransportState::Starting => write!(f, "Starting"),
            TransportState::Connected => write!(f, "Connected"),
            TransportState::ShuttingDown => write!(f, "ShuttingDown"),
            TransportState::Disconnected => write!(f, "Disconnected"),
        }
    }
}

/// Stdio server transport for MCP communication.
pub struct StdioServerTransport {
    /// Transport configuration.
    config: StdioServerTransportConfig,
    /// Child process.
    child: Option<Child>,
    /// Current state.
    state: TransportState,
    /// Request counter.
    #[allow(dead_code)]
    request_id: u64,
    /// Server capabilities (received during initialize).
    server_capabilities: Option<serde_json::Value>,
}

impl StdioServerTransport {
    /// Create a new stdio transport.
    pub fn new(config: StdioServerTransportConfig) -> Self {
        Self {
            config,
            child: None,
            state: TransportState::Idle,
            request_id: 0,
            server_capabilities: None,
        }
    }

    /// Create with default config.
    pub fn with_command(command: impl Into<String>) -> Self {
        Self::new(StdioServerTransportConfig::new(command))
    }

    /// Start the transport and spawn the server process.
    pub async fn start(&mut self) -> Result<(), TransportError> {
        if self.state != TransportState::Idle {
            return Err(TransportError::InvalidState("Already started".to_string()));
        }

        self.state = TransportState::Starting;

        let mut cmd = Command::new(&self.config.command);
        cmd.args(&self.config.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // Set environment
        for (key, value) in &self.config.env {
            cmd.env(key, value);
        }

        // Set working directory
        if let Some(ref cwd) = self.config.cwd {
            cmd.current_dir(cwd);
        }

        // Spawn the process
        let child = cmd.spawn().map_err(|e| {
            self.state = TransportState::Idle;
            TransportError::ProcessStart(format!("Failed to spawn: {}", e))
        })?;

        self.child = Some(child);
        self.state = TransportState::Connected;

        Ok(())
    }

    /// Shutdown the transport.
    pub async fn shutdown(&mut self) -> Result<(), TransportError> {
        if self.state == TransportState::Idle {
            return Ok(());
        }

        self.state = TransportState::ShuttingDown;

        if let Some(mut child) = self.child.take() {
            // Send terminate signal
            if let Err(e) = child.kill().await {
                tracing::warn!("Error killing process: {}", e);
            }

            // Wait for process to exit
            match child.wait().await {
                Ok(status) => {
                    tracing::debug!("Process exited with status: {:?}", status);
                }
                Err(e) => {
                    tracing::warn!("Error waiting for process: {}", e);
                }
            }
        }

        self.state = TransportState::Disconnected;
        Ok(())
    }

    /// Send a JSON-RPC request and wait for response.
    pub async fn send_request(
        &mut self,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, TransportError> {
        if self.state != TransportState::Connected {
            return Err(TransportError::InvalidState("Not connected".to_string()));
        }

        let request = JsonRpcRequest::new(method, params);
        let _request_id = request.id.clone();

        let request_str = serde_json::to_string(&request)
            .map_err(|e| TransportError::Serialization(format!("{}", e)))?;

        // Write to stdin
        let child_stdin = self
            .child
            .as_mut()
            .ok_or(TransportError::NotConnected)?
            .stdin
            .as_mut()
            .ok_or(TransportError::NotConnected)?;

        child_stdin
            .write_all(format!("{}\n", request_str).as_bytes())
            .await
            .map_err(|e| TransportError::Write(format!("Write failed: {}", e)))?;

        child_stdin
            .flush()
            .await
            .map_err(|e| TransportError::Write(format!("Flush failed: {}", e)))?;

        // Read from stdout
        let child_stdout = self
            .child
            .as_mut()
            .ok_or(TransportError::NotConnected)?
            .stdout
            .as_mut()
            .ok_or(TransportError::NotConnected)?;

        let mut reader = BufReader::new(child_stdout);
        let mut line = String::new();

        reader
            .read_line(&mut line)
            .await
            .map_err(|e| TransportError::Read(format!("Read failed: {}", e)))?;

        let response: JsonRpcResponse = serde_json::from_str(&line)
            .map_err(|e| TransportError::Parse(format!("Parse failed: {}", e)))?;

        // Check if error
        if let Some(error) = response.error {
            return Err(TransportError::RpcError(error.code, error.message));
        }

        response.result.ok_or(TransportError::NoResult)
    }

    /// Send a JSON-RPC notification (no response).
    pub async fn send_notification(
        &mut self,
        method: &str,
        params: serde_json::Value,
    ) -> Result<(), TransportError> {
        if self.state != TransportState::Connected {
            return Err(TransportError::InvalidState("Not connected".to_string()));
        }

        let notification = serde_json::json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });

        let notification_str = serde_json::to_string(&notification)
            .map_err(|e| TransportError::Serialization(format!("{}", e)))?;

        let child_stdin = self
            .child
            .as_mut()
            .ok_or(TransportError::NotConnected)?
            .stdin
            .as_mut()
            .ok_or(TransportError::NotConnected)?;

        child_stdin
            .write_all(format!("{}\n", notification_str).as_bytes())
            .await
            .map_err(|e| TransportError::Write(format!("Write failed: {}", e)))?;

        child_stdin
            .flush()
            .await
            .map_err(|e| TransportError::Write(format!("Flush failed: {}", e)))?;

        Ok(())
    }

    /// Get current state.
    pub fn state(&self) -> TransportState {
        self.state
    }

    /// Check if connected.
    pub fn is_connected(&self) -> bool {
        self.state == TransportState::Connected
    }

    /// Get server capabilities.
    pub fn server_capabilities(&self) -> Option<&serde_json::Value> {
        self.server_capabilities.as_ref()
    }

    /// Set server capabilities (after initialize).
    pub fn set_capabilities(&mut self, caps: serde_json::Value) {
        self.server_capabilities = Some(caps);
    }
}

/// Transport errors.
#[derive(Debug, Clone)]
pub enum TransportError {
    /// Process start failed.
    ProcessStart(String),
    /// Process exited unexpectedly.
    ProcessExit(String),
    /// Not connected.
    NotConnected,
    /// Invalid state.
    InvalidState(String),
    /// Write failed.
    Write(String),
    /// Read failed.
    Read(String),
    /// Parse failed.
    Parse(String),
    /// Serialization failed.
    Serialization(String),
    /// RPC error.
    RpcError(i32, String),
    /// No result in response.
    NoResult,
    /// Timeout.
    Timeout,
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransportError::ProcessStart(msg) => write!(f, "Process start failed: {}", msg),
            TransportError::ProcessExit(msg) => write!(f, "Process exited: {}", msg),
            TransportError::NotConnected => write!(f, "Not connected"),
            TransportError::InvalidState(msg) => write!(f, "Invalid state: {}", msg),
            TransportError::Write(msg) => write!(f, "Write failed: {}", msg),
            TransportError::Read(msg) => write!(f, "Read failed: {}", msg),
            TransportError::Parse(msg) => write!(f, "Parse failed: {}", msg),
            TransportError::Serialization(msg) => write!(f, "Serialization failed: {}", msg),
            TransportError::RpcError(code, msg) => write!(f, "RPC error {}: {}", code, msg),
            TransportError::NoResult => write!(f, "No result in response"),
            TransportError::Timeout => write!(f, "Operation timed out"),
        }
    }
}

impl std::error::Error for TransportError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_json_rpc_request_new() {
        let request = JsonRpcRequest::new("test.method", serde_json::json!({"key": "value"}));
        assert_eq!(request.jsonrpc, "2.0");
        assert_eq!(request.method, "test.method");
    }

    #[test]
    fn test_json_rpc_request_serialization() {
        let request = JsonRpcRequest::new("test", serde_json::json!({"a": 1}));
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("\"jsonrpc\":\"2.0\""));
        assert!(json.contains("\"method\":\"test\""));
    }

    #[test]
    fn test_json_rpc_response_is_error() {
        let error_response = JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::Value::Null,
            result: None,
            error: Some(JsonRpcError::internal_error("Test")),
        };
        assert!(error_response.is_error());

        let success_response = JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::Value::Null,
            result: Some(serde_json::json!({"data": "ok"})),
            error: None,
        };
        assert!(!success_response.is_error());
    }

    #[test]
    fn test_json_rpc_error_factory() {
        let err = JsonRpcError::parse_error("Invalid JSON");
        assert_eq!(err.code, -32700);

        let err2 = JsonRpcError::invalid_request("Missing method");
        assert_eq!(err2.code, -32600);

        let err3 = JsonRpcError::method_not_found("unknown");
        assert_eq!(err3.code, -32601);
        assert!(err3.message.contains("unknown"));

        let err4 = JsonRpcError::internal_error("Crash");
        assert_eq!(err4.code, -32603);
    }

    #[test]
    fn test_stdio_server_transport_config_new() {
        let config = StdioServerTransportConfig::new("npx");
        assert_eq!(config.command, "npx");
        assert!(config.args.is_empty());
    }

    #[test]
    fn test_stdio_server_transport_config_builder() {
        let config = StdioServerTransportConfig::new("node")
            .with_arg("--version")
            .with_env("NODE_ENV", "production")
            .with_cwd("/app")
            .with_timeout(60);

        assert_eq!(config.command, "node");
        assert_eq!(config.args, vec!["--version"]);
        assert_eq!(config.env.get("NODE_ENV"), Some(&"production".to_string()));
        assert_eq!(config.cwd, Some("/app".to_string()));
        assert_eq!(config.startup_timeout_secs, 60);
    }

    #[test]
    fn test_transport_state() {
        assert_eq!(format!("{}", TransportState::Idle), "Idle");
        assert_eq!(format!("{}", TransportState::Starting), "Starting");
        assert_eq!(format!("{}", TransportState::Connected), "Connected");
    }

    #[test]
    fn test_stdio_server_transport_new() {
        let transport = StdioServerTransport::new(StdioServerTransportConfig::new("test"));
        assert_eq!(transport.state(), TransportState::Idle);
        assert!(!transport.is_connected());
    }

    #[test]
    fn test_transport_error_display() {
        let err = TransportError::ProcessStart("cmd not found".to_string());
        assert!(err.to_string().contains("Process start failed"));

        let err2 = TransportError::RpcError(-32600, "Invalid request".to_string());
        assert!(err2.to_string().contains("RPC error"));
        assert!(err2.to_string().contains("-32600"));
    }

    #[test]
    fn test_json_rpc_request_notification() {
        let notification = JsonRpcRequest::notification("initialized");
        let json = serde_json::to_string(&notification).unwrap();
        assert!(json.contains("\"method\":\"initialized\""));
        // Notification should not have "id"
        assert!(!json.contains("\"id\""));
    }
}
