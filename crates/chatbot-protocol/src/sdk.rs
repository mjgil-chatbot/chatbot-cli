//! External SDK for Wire JSON-RPC communication
//!
//! This module provides a minimal Rust SDK for interacting with chatbot-cli
//! via the Wire JSON-RPC protocol over stdin/stdout.

use crate::protocol_schemas::{
    ApprovalRequest, JsonRpcRequest, JsonRpcResponse, PromptSendRequest, SessionCreateRequest,
    StreamEvent, ToolCallEvent,
};
use crate::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// SDK configuration for Wire session
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdkConfig {
    pub session_id: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
}

impl Default for SdkConfig {
    fn default() -> Self {
        Self {
            session_id: None,
            model: Some("claude-sonnet-4".to_string()),
            provider: Some("anthropic".to_string()),
        }
    }
}

/// Session handle for Wire communication
#[derive(Debug, Clone)]
pub struct WireSession {
    pub session_id: String,
    pub created_at: u64,
}

impl WireSession {
    /// Create a new Wire session
    pub fn create(config: &SdkConfig) -> Result<SessionCreateRequest> {
        let request = SessionCreateRequest {
            model: config.model.clone(),
            provider: config.provider.clone(),
            system_prompt: None,
            tools: None,
        };
        Ok(request)
    }

    /// Parse session create response
    pub fn parse_create_response(response: &JsonRpcResponse) -> Result<WireSession> {
        let result = response
            .result
            .as_ref()
            .ok_or_else(|| crate::Error::Protocol("Missing result in response".to_string()))?;

        let session_id = result
            .get("session_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| crate::Error::Protocol("Missing session_id".to_string()))?
            .to_string();

        let created_at = result
            .get("created_at")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| crate::Error::Protocol("Missing created_at".to_string()))?;

        Ok(WireSession {
            session_id,
            created_at,
        })
    }
}

/// Prompt builder for streaming requests
#[derive(Debug, Clone)]
pub struct PromptBuilder {
    prompt: String,
    context: Option<std::collections::HashMap<String, Value>>,
}

impl PromptBuilder {
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            prompt: prompt.into(),
            context: None,
        }
    }

    pub fn with_context(mut self, key: impl Into<String>, value: Value) -> Self {
        self.context
            .get_or_insert_with(std::collections::HashMap::new);
        if let Some(ref mut ctx) = self.context {
            ctx.insert(key.into(), value);
        }
        self
    }

    pub fn build(self) -> PromptSendRequest {
        PromptSendRequest {
            prompt: self.prompt,
            context: self.context,
        }
    }
}

/// Approval builder for tool call approvals
#[derive(Debug, Clone)]
pub struct ApprovalBuilder {
    tool_name: String,
    reason: String,
    affected_paths: Vec<String>,
    risk_class: String,
}

impl ApprovalBuilder {
    pub fn new(tool_name: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            tool_name: tool_name.into(),
            reason: reason.into(),
            affected_paths: Vec::new(),
            risk_class: "medium".to_string(),
        }
    }

    pub fn with_paths(mut self, paths: Vec<String>) -> Self {
        self.affected_paths = paths;
        self
    }

    pub fn with_risk_class(mut self, risk_class: impl Into<String>) -> Self {
        self.risk_class = risk_class.into();
        self
    }

    pub fn build(self) -> ApprovalRequest {
        ApprovalRequest {
            tool_name: self.tool_name,
            reason: self.reason,
            affected_paths: self.affected_paths,
            risk_class: self.risk_class,
        }
    }
}

/// Tool call event builder
#[derive(Debug, Clone)]
pub struct ToolCallBuilder {
    tool_name: String,
    arguments: std::collections::HashMap<String, Value>,
    approved: Option<bool>,
}

impl ToolCallBuilder {
    pub fn new(tool_name: impl Into<String>) -> Self {
        Self {
            tool_name: tool_name.into(),
            arguments: std::collections::HashMap::new(),
            approved: None,
        }
    }

    pub fn with_arg(mut self, key: impl Into<String>, value: Value) -> Self {
        self.arguments.insert(key.into(), value);
        self
    }

    pub fn with_approval(mut self, approved: bool) -> Self {
        self.approved = Some(approved);
        self
    }

    pub fn build(self) -> ToolCallEvent {
        ToolCallEvent {
            tool_name: self.tool_name,
            arguments: self.arguments,
            approved: self.approved,
        }
    }
}

/// JSON-RPC request builder for Wire protocol
#[derive(Debug, Clone)]
pub struct WireRequestBuilder {
    method: String,
    params: Option<Value>,
}

impl WireRequestBuilder {
    pub fn new(method: impl Into<String>) -> Self {
        Self {
            method: method.into(),
            params: None,
        }
    }

    pub fn with_params<T: Serialize>(mut self, params: &T) -> Result<Self> {
        self.params = Some(serde_json::to_value(params)?);
        Ok(self)
    }

    pub fn build(self, id: Value) -> JsonRpcRequest {
        JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id,
            method: self.method,
            params: self.params,
        }
    }
}

/// Parse a stream event from JSON
pub fn parse_stream_event(json: &str) -> Result<StreamEvent> {
    serde_json::from_str(json)
        .map_err(|e| crate::Error::Protocol(format!("Failed to parse stream event: {}", e)))
}

/// Parse a JSON-RPC response from JSON
pub fn parse_response(json: &str) -> Result<JsonRpcResponse> {
    serde_json::from_str(json)
        .map_err(|e| crate::Error::Protocol(format!("Failed to parse response: {}", e)))
}

/// Create a session/create request
pub fn create_session_request(model: Option<&str>, provider: Option<&str>) -> JsonRpcRequest {
    JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: serde_json::json!(1),
        method: "session/create".to_string(),
        params: Some(serde_json::json!({
            "model": model,
            "provider": provider
        })),
    }
}

/// Create a prompt/send request
pub fn create_prompt_request(session_id: &str, prompt: &str, id: Value) -> JsonRpcRequest {
    JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id,
        method: "prompt/send".to_string(),
        params: Some(serde_json::json!({
            "sessionId": session_id,
            "prompt": prompt
        })),
    }
}

/// Create a session/resume request
pub fn create_resume_request(session_id: &str, checkpoint_id: &str, id: Value) -> JsonRpcRequest {
    JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id,
        method: "session/resume".to_string(),
        params: Some(serde_json::json!({
            "sessionId": session_id,
            "checkpointId": checkpoint_id
        })),
    }
}

/// Create a session/shutdown request
pub fn create_shutdown_request(session_id: &str, reason: &str, id: Value) -> JsonRpcRequest {
    JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id,
        method: "session/shutdown".to_string(),
        params: Some(serde_json::json!({
            "sessionId": session_id,
            "reason": reason
        })),
    }
}

/// Create an approval/cancel request
pub fn create_approval_cancel_request(approval_id: &str, id: Value) -> JsonRpcRequest {
    JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id,
        method: "approval/cancel".to_string(),
        params: Some(serde_json::json!({
            "approvalId": approval_id
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sdk_config_default() {
        let config = SdkConfig::default();
        assert!(config.model.is_some());
        assert_eq!(config.model.as_ref().unwrap(), "claude-sonnet-4");
    }

    #[test]
    fn test_wire_session_create() {
        let config = SdkConfig::default();
        let request = WireSession::create(&config).unwrap();
        assert!(request.model.is_some());
    }

    #[test]
    fn test_wire_session_parse_response() {
        let response = JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            result: Some(serde_json::json!({
                "session_id": "sdk-test-123",
                "created_at": 1234567890u64
            })),
            error: None,
        };
        let session = WireSession::parse_create_response(&response).unwrap();
        assert_eq!(session.session_id, "sdk-test-123");
    }

    #[test]
    fn test_prompt_builder() {
        let request = PromptBuilder::new("Hello, world!")
            .with_context("session", serde_json::json!("test"))
            .build();
        assert_eq!(request.prompt, "Hello, world!");
        assert!(request.context.is_some());
    }

    #[test]
    fn test_approval_builder() {
        let request = ApprovalBuilder::new("shell", "Execute command")
            .with_paths(vec!["/tmp".to_string()])
            .with_risk_class("high")
            .build();
        assert_eq!(request.tool_name, "shell");
        assert_eq!(request.reason, "Execute command");
        assert_eq!(request.risk_class, "high");
    }

    #[test]
    fn test_tool_call_builder() {
        let event = ToolCallBuilder::new("read_file")
            .with_arg("path", serde_json::json!("/etc/passwd"))
            .with_approval(true)
            .build();
        assert_eq!(event.tool_name, "read_file");
        assert_eq!(event.approved, Some(true));
    }

    #[test]
    fn test_wire_request_builder() {
        let request = WireRequestBuilder::new("test/method").build(serde_json::json!(1));
        assert_eq!(request.method, "test/method");
        assert_eq!(request.jsonrpc, "2.0");
    }

    #[test]
    fn test_create_session_request() {
        let request = create_session_request(Some("claude-opus-4"), Some("anthropic"));
        assert_eq!(request.method, "session/create");
        assert!(request.params.is_some());
    }

    #[test]
    fn test_create_prompt_request() {
        let request = create_prompt_request("session-123", "Hello", serde_json::json!(2));
        assert_eq!(request.method, "prompt/send");
    }

    #[test]
    fn test_create_resume_request() {
        let request = create_resume_request("session-123", "ckpt-001", serde_json::json!(3));
        assert_eq!(request.method, "session/resume");
    }

    #[test]
    fn test_create_shutdown_request() {
        let request =
            create_shutdown_request("session-123", "user_requested", serde_json::json!(4));
        assert_eq!(request.method, "session/shutdown");
    }

    #[test]
    fn test_create_approval_cancel_request() {
        let request = create_approval_cancel_request("apr-123", serde_json::json!(5));
        assert_eq!(request.method, "approval/cancel");
    }

    #[test]
    fn test_parse_stream_event() {
        let json = r#"{"eventType":"message","timestamp":1234567890,"data":{"text":"hi"},"sessionId":"sess-1"}"#;
        let event = parse_stream_event(json).unwrap();
        assert_eq!(event.timestamp, 1234567890);
    }

    #[test]
    fn test_parse_response() {
        let json =
            r#"{"jsonrpc":"2.0","id":1,"result":{"session_id":"sess-1","created_at":1234567890}}"#;
        let response = parse_response(json).unwrap();
        assert!(response.error.is_none());
        assert!(response.result.is_some());
    }
}
