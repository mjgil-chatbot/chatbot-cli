//! MCP request/response dispatch.
//!
//! Handles sending requests to MCP servers and parsing responses.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{McpError, Result};

/// JSON-RPC request envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpRequest {
    /// JSON-RPC version (always "2.0").
    #[serde(rename = "jsonrpc")]
    pub jsonrpc: String,
    /// Request method name.
    pub method: String,
    /// Request parameters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
    /// Request ID for response matching.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
}

impl McpRequest {
    /// Create a new JSON-RPC request.
    pub fn new(method: &str) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            method: method.to_string(),
            params: None,
            id: None,
        }
    }

    /// Create a request with parameters.
    pub fn with_params(mut self, params: Value) -> Self {
        self.params = Some(params);
        self
    }

    /// Create a request with an ID.
    pub fn with_id(mut self, id: Value) -> Self {
        self.id = Some(id);
        self
    }
}

/// JSON-RPC response envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpResponse {
    /// JSON-RPC version.
    #[serde(rename = "jsonrpc")]
    pub jsonrpc: String,
    /// Response result (if success).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// Error (if failure).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<McpErrorResponse>,
    /// Response ID matching the request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
}

/// JSON-RPC error response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpErrorResponse {
    /// Error code.
    pub code: i32,
    /// Error message.
    pub message: String,
    /// Additional error data.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// MCP dispatcher for sending requests to MCP servers.
#[allow(dead_code)]
pub struct McpDispatcher {
    /// Name of the server to dispatch to.
    server_name: String,
}

impl McpDispatcher {
    /// Create a new dispatcher for a server.
    pub fn new(server_name: &str) -> Self {
        Self {
            server_name: server_name.to_string(),
        }
    }

    /// Build a JSON-RPC request for a tool call.
    pub fn build_tool_request(&self, tool_name: &str, arguments: &Value) -> McpRequest {
        let params = serde_json::json!({
            "name": tool_name,
            "arguments": arguments
        });

        McpRequest::new("tools/call")
            .with_params(params)
            .with_id(serde_json::json!(1))
    }

    /// Parse a response and extract the result.
    pub fn parse_response(&self, response: &McpResponse) -> Result<Value> {
        if let Some(error) = &response.error {
            return Err(McpError::Dispatch(format!(
                "RPC error {}: {}",
                error.code, error.message
            )));
        }

        response
            .result
            .as_ref()
            .ok_or_else(|| McpError::Dispatch("no result in response".into()))
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_request_new() {
        let req = McpRequest::new("ping");
        assert_eq!(req.jsonrpc, "2.0");
        assert_eq!(req.method, "ping");
        assert!(req.params.is_none());
        assert!(req.id.is_none());
    }

    #[test]
    fn test_request_with_params() {
        let req = McpRequest::new("tools/list").with_params(serde_json::json!({}));
        assert!(req.params.is_some());
    }

    #[test]
    fn test_request_serialization() {
        let req = McpRequest::new("test").with_id(serde_json::json!(42));
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"method\":\"test\""));
        assert!(json.contains("\"id\":42"));
    }

    #[test]
    fn test_dispatcher_new() {
        let dispatcher = McpDispatcher::new("my-server");
        assert_eq!(dispatcher.server_name, "my-server");
    }

    #[test]
    fn test_build_tool_request() {
        let dispatcher = McpDispatcher::new("test-server");
        let args = serde_json::json!({"path": "/tmp/test"});
        let req = dispatcher.build_tool_request("ReadFile", &args);

        assert_eq!(req.method, "tools/call");
        assert!(req.params.is_some());
    }

    #[test]
    fn test_parse_response_success() {
        let dispatcher = McpDispatcher::new("test");
        let response = McpResponse {
            jsonrpc: "2.0".to_string(),
            result: Some(serde_json::json!({"content": "hello"})),
            error: None,
            id: Some(serde_json::json!(1)),
        };

        let result = dispatcher.parse_response(&response).unwrap();
        assert_eq!(result, serde_json::json!({"content": "hello"}));
    }

    #[test]
    fn test_parse_response_error() {
        let dispatcher = McpDispatcher::new("test");
        let response = McpResponse {
            jsonrpc: "2.0".to_string(),
            result: None,
            error: Some(McpErrorResponse {
                code: -32600,
                message: "Invalid request".to_string(),
                data: None,
            }),
            id: Some(serde_json::json!(1)),
        };

        let result = dispatcher.parse_response(&response);
        assert!(result.is_err());
    }
}
