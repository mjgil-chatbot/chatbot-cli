use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Transport type for MCP connections
#[derive(Debug, Clone, Serialize)]
pub enum McpTransportType {
    Stdio,
    Http { url: String },
    SSE { url: String },
}

/// Configuration for an MCP server
#[derive(Debug, Clone, Serialize)]
pub struct McpServerConfig {
    pub name: String,
    pub transport: McpTransportType,
    pub env: Option<HashMap<String, String>>,
    pub headers: Option<HashMap<String, String>>,
    pub command: Option<Vec<String>>,
    pub args: Option<Vec<String>>,
    pub approval_mode: ApprovalMode,
}

impl Default for McpServerConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            transport: McpTransportType::Stdio,
            env: None,
            headers: None,
            command: None,
            args: None,
            approval_mode: ApprovalMode::Auto,
        }
    }
}

/// Approval mode for tool execution
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMode {
    Auto,
    Manual,
    DenyList,
}

/// JSON-RPC request structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpJsonrpcRequest {
    pub jsonrpc: String,
    pub id: u64,
    pub method: String,
    pub params: Option<serde_json::Value>,
}

/// JSON-RPC response structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpJsonrpcResponse {
    pub jsonrpc: String,
    pub id: u64,
    pub result: Option<serde_json::Value>,
    pub error: Option<McpJsonrpcError>,
}

/// JSON-RPC notification structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpJsonrpcNotification {
    pub jsonrpc: String,
    pub method: String,
    pub params: Option<serde_json::Value>,
}

/// JSON-RPC error structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpJsonrpcError {
    pub code: i32,
    pub message: String,
    pub data: Option<serde_json::Value>,
}

/// SSE event structure
#[derive(Debug, Clone)]
pub struct SseEvent {
    pub event_type: String,
    pub data: serde_json::Value,
}

/// Streaming response for SSE
pub struct StreamingResponse {
    inner: reqwest::Response,
}

impl StreamingResponse {
    pub async fn next_event(&mut self) -> Result<Option<SseEvent>, crate::error::Error> {
        let chunk = self
            .inner
            .chunk()
            .await
            .map_err(|e| crate::error::Error::Protocol(format!("Failed to read chunk: {}", e)))?;

        match chunk {
            Some(data) => {
                let line = String::from_utf8_lossy(&data);
                if line.starts_with("data: ") {
                    let data_str = &line[6..];
                    if data_str == "[DONE]" {
                        return Ok(None);
                    }
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(data_str) {
                        return Ok(Some(SseEvent {
                            event_type: "message".to_string(),
                            data: parsed,
                        }));
                    }
                }
                Ok(None)
            }
            None => Ok(None),
        }
    }
}