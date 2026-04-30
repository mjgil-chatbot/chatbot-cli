//! ACP (Agent Communication Protocol) server implementation.
//!
//! Handles ACP protocol message parsing, session management, and request dispatch.

use crate::protocol_schemas::{
    ApprovalResponse, CancelRequest, JsonRpcRequest, JsonRpcResponse, PromptSendResponse,
    SessionCreateRequest, SessionResumeRequest, WireError,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::RwLock;
use tracing::debug;

/// ACP protocol method names.
pub mod method {
    pub const SESSION_CREATE: &str = "session/create";
    pub const SESSION_RESUME: &str = "session/resume";
    pub const PROMPT_SEND: &str = "prompt/send";
    pub const TOOL_CALL: &str = "tool/call";
    pub const TOOL_RESULT: &str = "tool/result";
    pub const APPROVAL_RESPONSE: &str = "approval/response";
    pub const CANCEL: &str = "cancel";
    pub const RUN_CANCEL: &str = "run/cancel";
    pub const SESSION_CANCEL: &str = "session/cancel";
    pub const SESSION_END: &str = "session/end";
}

/// ACP server errors.
#[derive(Error, Debug)]
pub enum AcpError {
    #[error("Invalid request: {0}")]
    InvalidRequest(String),

    #[error("Session not found: {0}")]
    SessionNotFound(String),

    #[error("Session already exists: {0}")]
    SessionAlreadyExists(String),

    #[error("Method not found: {0}")]
    MethodNotFound(String),

    #[error("Internal error: {0}")]
    Internal(String),

    #[error("Parse error: {0}")]
    ParseError(String),
}

/// Session manager for ACP server.
#[derive(Debug, Default)]
pub struct SimpleSessionManager {
    sessions: HashMap<String, serde_json::Value>,
}

impl SimpleSessionManager {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }

    pub fn create_session(&mut self, session_id: &str, data: serde_json::Value) {
        self.sessions.insert(session_id.to_string(), data);
    }

    pub fn get_session(&self, session_id: &str) -> Option<&serde_json::Value> {
        self.sessions.get(session_id)
    }

    pub fn get_session_mut(&mut self, session_id: &str) -> Option<&mut serde_json::Value> {
        self.sessions.get_mut(session_id)
    }

    pub fn find_by_resume_handle(&self, resume_handle: &str) -> Option<(&str, &serde_json::Value)> {
        self.sessions
            .iter()
            .find(|(_, value)| {
                value
                    .get("resume_handle")
                    .and_then(serde_json::Value::as_str)
                    == Some(resume_handle)
            })
            .map(|(session_id, value)| (session_id.as_str(), value))
    }

    pub fn delete_session(&mut self, session_id: &str) -> Option<serde_json::Value> {
        self.sessions.remove(session_id)
    }
}

/// ACP server for handling agent communication protocol.
pub struct AcpServer {
    session_manager: Arc<RwLock<SimpleSessionManager>>,
    handlers: HashMap<String, AcpHandler>,
}

#[derive(Debug, Clone)]
pub struct AcpRequest {
    pub session_id: Option<String>,
    pub method: String,
    pub params: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct AcpResponse {
    pub success: bool,
    pub result: Option<serde_json::Value>,
    pub error: Option<WireError>,
}

pub type AcpHandler = Box<dyn Fn(AcpRequest) -> Result<AcpResponse, AcpError> + Send + Sync>;

impl AcpServer {
    /// Create a new ACP server.
    pub fn new() -> Self {
        Self {
            session_manager: Arc::new(RwLock::new(SimpleSessionManager::new())),
            handlers: HashMap::new(),
        }
    }

    /// Register a handler for a method.
    pub fn register_handler<F>(&mut self, method: &str, handler: F)
    where
        F: Fn(AcpRequest) -> Result<AcpResponse, AcpError> + Send + Sync + 'static,
    {
        self.handlers.insert(method.to_string(), Box::new(handler));
    }

    /// Handle a JSON-RPC request.
    pub async fn handle_request(&self, request: JsonRpcRequest) -> JsonRpcResponse {
        let method = &request.method;
        let id = request.id.clone();

        debug!("Handling ACP request: {}", method);

        // Create ACP request
        let acp_request = AcpRequest {
            session_id: None,
            method: method.clone(),
            params: request.params.unwrap_or(serde_json::Value::Null),
        };

        // Handle built-in methods
        let id_clone = id.clone();
        let result = match method.as_str() {
            method::SESSION_CREATE => self.handle_session_create(acp_request).await,
            method::SESSION_RESUME => self.handle_session_resume(acp_request).await,
            method::PROMPT_SEND => self.handle_prompt_send(acp_request).await,
            method::APPROVAL_RESPONSE => self.handle_approval_response(acp_request).await,
            method::CANCEL | method::RUN_CANCEL | method::SESSION_CANCEL => {
                self.handle_cancel(acp_request).await
            }
            method::SESSION_END => self.handle_session_end(acp_request).await,
            _ => {
                // Try custom handler
                if let Some(handler) = self.handlers.get(method) {
                    let id_for_handler = id_clone.clone();
                    handler(acp_request).map(|r| {
                        if r.success {
                            JsonRpcResponse {
                                jsonrpc: "2.0".to_string(),
                                id: id_for_handler,
                                result: r.result,
                                error: None,
                            }
                        } else {
                            JsonRpcResponse {
                                jsonrpc: "2.0".to_string(),
                                id: id_for_handler,
                                result: None,
                                error: r.error,
                            }
                        }
                    })
                } else {
                    Err(AcpError::MethodNotFound(method.clone()))
                }
            }
        };

        match result {
            Ok(mut response) => {
                response.id = id;
                response
            }
            Err(e) => JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id,
                result: None,
                error: Some(WireError {
                    code: -32600,
                    message: e.to_string(),
                    data: None,
                }),
            },
        }
    }

    async fn handle_session_create(
        &self,
        request: AcpRequest,
    ) -> Result<JsonRpcResponse, AcpError> {
        let params: SessionCreateRequest = serde_json::from_value(request.params)
            .map_err(|e| AcpError::InvalidRequest(format!("Failed to parse: {}", e)))?;

        let session_id = format!("session-{}", uuid::Uuid::new_v4());
        let model = params.model.unwrap_or_else(|| "default".to_string());
        let provider = params.provider.unwrap_or_else(|| "unknown".to_string());

        // Create session in manager
        let mut manager = self.session_manager.write().await;
        if manager.get_session(&session_id).is_some() {
            return Err(AcpError::SessionAlreadyExists(session_id.clone()));
        }
        let resume_handle = format!("acp:{session_id}");
        manager.create_session(
            &session_id,
            serde_json::json!({
                "session_id": session_id.clone(),
                "model": model,
                "provider": provider,
                "created_at": chrono::Utc::now().timestamp() as u64,
                "resume_handle": resume_handle.clone(),
                "provider_session": serde_json::Value::Null,
                "turns": [],
                "active_run_id": serde_json::Value::Null,
                "state": "created"
            }),
        );
        drop(manager);

        Ok(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            result: Some(serde_json::json!({
                "sessionId": session_id,
                "createdAt": std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs(),
                "resumeHandle": resume_handle,
                "state": "created"
            })),
            error: None,
        })
    }

    async fn handle_session_resume(
        &self,
        request: AcpRequest,
    ) -> Result<JsonRpcResponse, AcpError> {
        let params: SessionResumeRequest = serde_json::from_value(request.params)
            .map_err(|e| AcpError::InvalidRequest(format!("Failed to parse: {}", e)))?;

        let requested = params
            .session_id
            .clone()
            .or(params.resume_handle.clone())
            .ok_or_else(|| {
                AcpError::InvalidRequest("missing sessionId or resumeHandle".to_string())
            })?;
        let resume_handle = if requested.starts_with("acp:") {
            requested.clone()
        } else {
            format!("acp:{requested}")
        };

        let manager = self.session_manager.read().await;
        let (session_id, session) = if let Some(session) = manager.get_session(&requested) {
            (requested.clone(), session.clone())
        } else if let Some((session_id, session)) = manager.find_by_resume_handle(&resume_handle) {
            (session_id.to_string(), session.clone())
        } else {
            return Err(AcpError::SessionNotFound(requested));
        };
        drop(manager);

        Ok(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            result: Some(serde_json::json!({
                "sessionId": session_id,
                "state": "resumed",
                "resumeHandle": session
                    .get("resume_handle")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or(resume_handle.as_str()),
                "providerSession": params.provider_session.or_else(|| {
                    session
                        .get("provider_session")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string)
                }),
                "fromCheckpoint": params.from_checkpoint,
            })),
            error: None,
        })
    }

    async fn handle_prompt_send(&self, request: AcpRequest) -> Result<JsonRpcResponse, AcpError> {
        #[derive(Deserialize)]
        struct PromptParams {
            #[serde(default, alias = "sessionId")]
            session_id: Option<String>,
            prompt: String,
            #[serde(default)]
            context: Option<serde_json::Value>,
        }

        let params: PromptParams = serde_json::from_value(request.params)
            .map_err(|e| AcpError::InvalidRequest(format!("Failed to parse: {}", e)))?;
        let session_id = params
            .session_id
            .or_else(|| {
                params
                    .context
                    .as_ref()
                    .and_then(|context| context.get("sessionId"))
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string)
            })
            .or_else(|| {
                params
                    .context
                    .as_ref()
                    .and_then(|context| context.get("session"))
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string)
            })
            .ok_or_else(|| AcpError::InvalidRequest("missing sessionId".to_string()))?;

        let run_id = format!("run-{}", uuid::Uuid::new_v4());
        let mut manager = self.session_manager.write().await;
        let session = manager
            .get_session_mut(&session_id)
            .ok_or_else(|| AcpError::SessionNotFound(session_id.clone()))?;
        let turns = session
            .get_mut("turns")
            .and_then(serde_json::Value::as_array_mut)
            .ok_or_else(|| AcpError::Internal("session turns storage missing".to_string()))?;
        let turn = turns.len() + 1;
        turns.push(serde_json::json!({
            "turn": turn,
            "prompt": params.prompt,
            "run_id": run_id,
            "created_at": chrono::Utc::now().timestamp() as u64,
        }));
        session["active_run_id"] = serde_json::json!(run_id);
        session["state"] = serde_json::json!("running");
        drop(manager);

        let mut response = serde_json::to_value(PromptSendResponse {
            message_id: format!("msg-{}", uuid::Uuid::new_v4()),
            done: false,
            usage: None,
        })
        .unwrap();
        if let serde_json::Value::Object(object) = &mut response {
            object.insert("sessionId".to_string(), serde_json::json!(session_id));
            object.insert("runId".to_string(), serde_json::json!(run_id));
            object.insert("turn".to_string(), serde_json::json!(turn));
        }

        Ok(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            result: Some(response),
            error: None,
        })
    }

    async fn handle_cancel(&self, request: AcpRequest) -> Result<JsonRpcResponse, AcpError> {
        let params: CancelRequest = serde_json::from_value(request.params)
            .map_err(|e| AcpError::InvalidRequest(format!("Failed to parse: {}", e)))?;
        let mut manager = self.session_manager.write().await;
        let (session_id, run_id) = if let Some(run_id) = params.run_id.clone() {
            let session_id = manager
                .sessions
                .iter()
                .find(|(_, session)| {
                    session
                        .get("active_run_id")
                        .and_then(serde_json::Value::as_str)
                        == Some(run_id.as_str())
                })
                .map(|(session_id, _)| session_id.clone())
                .unwrap_or_else(|| params.session_id.clone().unwrap_or_default());
            (session_id, run_id)
        } else if let Some(session_id) = params.session_id.clone() {
            let run_id = manager
                .get_session(&session_id)
                .and_then(|session| session.get("active_run_id"))
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| AcpError::InvalidRequest("session has no active run".to_string()))?
                .to_string();
            (session_id, run_id)
        } else {
            return Err(AcpError::InvalidRequest(
                "missing runId or sessionId".to_string(),
            ));
        };

        if let Some(session) = manager.get_session_mut(&session_id) {
            session["active_run_id"] = serde_json::Value::Null;
            session["state"] = serde_json::json!("cancelled");
        }
        drop(manager);

        Ok(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            result: Some(serde_json::json!({
                "runId": run_id,
                "sessionId": session_id,
                "status": "cancelled",
                "reason": params.reason,
            })),
            error: None,
        })
    }

    async fn handle_approval_response(
        &self,
        request: AcpRequest,
    ) -> Result<JsonRpcResponse, AcpError> {
        let params: ApprovalResponse = serde_json::from_value(request.params)
            .map_err(|e| AcpError::InvalidRequest(format!("Failed to parse: {}", e)))?;
        let approved = matches!(
            params.decision,
            crate::protocol_schemas::ApprovalDecision::Allow
        );

        Ok(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            result: Some(serde_json::json!({
                "approved": approved,
                "always": params.always.unwrap_or(false),
                "status": if approved { "approved" } else { "denied" },
            })),
            error: None,
        })
    }

    async fn handle_session_end(&self, request: AcpRequest) -> Result<JsonRpcResponse, AcpError> {
        #[derive(Deserialize)]
        struct EndParams {
            #[serde(alias = "sessionId")]
            session_id: String,
            #[serde(default)]
            reason: Option<String>,
        }
        let params: EndParams = serde_json::from_value(request.params)
            .map_err(|e| AcpError::InvalidRequest(format!("Failed to parse: {}", e)))?;
        let mut manager = self.session_manager.write().await;
        manager
            .delete_session(&params.session_id)
            .ok_or_else(|| AcpError::SessionNotFound(params.session_id.clone()))?;
        drop(manager);
        Ok(JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            result: Some(serde_json::json!({
                "sessionId": params.session_id,
                "ended": true,
                "reason": params.reason.unwrap_or_else(|| "client_requested".to_string()),
            })),
            error: None,
        })
    }

    /// Get session manager for external use.
    pub fn session_manager(&self) -> Arc<RwLock<SimpleSessionManager>> {
        self.session_manager.clone()
    }
}

impl Default for AcpServer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_acp_server_session_create() {
        let server = AcpServer::new();

        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "session/create".to_string(),
            params: Some(serde_json::json!({
                "model": "claude-3",
                "provider": "anthropic"
            })),
        };

        let response = server.handle_request(request).await;
        // Check for error
        if let Some(error) = response.error {
            panic!("Got error: {} - {}", error.code, error.message);
        }
        assert!(
            response.result.is_some(),
            "Expected result, got error: {:?}",
            response.error
        );
        let result = response.result.unwrap();
        assert!(
            result.get("sessionId").is_some(),
            "Expected sessionId in result: {}",
            result
        );
    }

    #[tokio::test]
    async fn test_acp_server_session_resume() {
        let server = AcpServer::new();

        // First create a session
        let create_request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "session/create".to_string(),
            params: Some(serde_json::json!({
                "model": "claude-3"
            })),
        };
        let create_response = server.handle_request(create_request).await;
        let result = create_response.result.unwrap();
        let session_id = result["sessionId"].as_str().unwrap().to_string();

        // Now resume
        let resume_request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(2),
            method: "session/resume".to_string(),
            params: Some(serde_json::json!({
                "session_id": session_id
            })),
        };

        let response = server.handle_request(resume_request).await;
        assert!(response.error.is_none());
    }

    #[tokio::test]
    async fn test_acp_server_session_not_found() {
        let server = AcpServer::new();

        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "session/resume".to_string(),
            params: Some(serde_json::json!({
                "session_id": "nonexistent-session"
            })),
        };

        let response = server.handle_request(request).await;
        assert!(response.error.is_some());
    }

    #[tokio::test]
    async fn test_acp_server_custom_handler() {
        let mut server = AcpServer::new();

        server.register_handler("custom/method", |request| {
            Ok(AcpResponse {
                success: true,
                result: Some(serde_json::json!({
                    "received_method": request.method,
                    "params": request.params
                })),
                error: None,
            })
        });

        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "custom/method".to_string(),
            params: Some(serde_json::json!({"key": "value"})),
        };

        let response = server.handle_request(request).await;
        assert!(response.error.is_none());
        assert!(response.result.is_some());
    }

    #[tokio::test]
    async fn test_acp_server_method_not_found() {
        let server = AcpServer::new();

        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "nonexistent/method".to_string(),
            params: None,
        };

        let response = server.handle_request(request).await;
        assert!(response.error.is_some());
        let error = response.error.unwrap();
        assert_eq!(error.code, -32600);
    }

    // Phase 4.3: ACP Integration Tests

    #[tokio::test]
    async fn test_acp_server_prompt_routing_to_provider() {
        let mut server = AcpServer::new();

        // Create a session first
        let create_request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "session/create".to_string(),
            params: Some(serde_json::json!({
                "model": "claude-3-sonnet"
            })),
        };
        let create_response = server.handle_request(create_request).await;
        let result = create_response.result.unwrap();
        let session_id = result["sessionId"].as_str().unwrap().to_string();

        // Register a custom handler that simulates provider interaction
        server.register_handler("custom/prompt/send", move |request| {
            // Verify the request contains session_id and prompt
            let params = serde_json::from_value::<PromptParamsForTest>(request.params).unwrap_or(
                PromptParamsForTest {
                    session_id: "unknown".to_string(),
                    prompt: "".to_string(),
                    context: None,
                },
            );

            // Return a simulated response (like from a provider)
            Ok(AcpResponse {
                success: true,
                result: Some(serde_json::json!({
                    "message_id": format!("msg-{}", uuid::Uuid::new_v4()),
                    "content": format!("Response to: {}", params.prompt),
                    "done": true,
                    "usage": {
                        "input_tokens": 10,
                        "output_tokens": 20,
                        "total_tokens": 30
                    }
                })),
                error: None,
            })
        });

        // Now send a prompt through ACP
        let prompt_request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(2),
            method: "custom/prompt/send".to_string(),
            params: Some(serde_json::json!({
                "session_id": session_id,
                "prompt": "Hello, provider!"
            })),
        };

        let response = server.handle_request(prompt_request).await;
        assert!(
            response.error.is_none(),
            "Expected no error, got: {:?}",
            response.error
        );
        assert!(response.result.is_some());

        let result = response.result.unwrap();
        assert!(result.get("content").is_some() || result.get("message_id").is_some());
    }

    #[derive(serde::Deserialize)]
    #[allow(dead_code)]
    struct PromptParamsForTest {
        session_id: String,
        prompt: String,
        #[serde(default)]
        context: Option<serde_json::Value>,
    }

    #[tokio::test]
    async fn test_acp_server_tool_call_routing() {
        let mut server = AcpServer::new();

        // Create a session
        let create_request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "session/create".to_string(),
            params: Some(serde_json::json!({
                "model": "claude-3"
            })),
        };
        let _create_response = server.handle_request(create_request).await;

        // Register a tool/call handler
        server.register_handler("tool/call", |_request| {
            Ok(AcpResponse {
                success: true,
                result: Some(serde_json::json!({
                    "tool_call_id": "tc123",
                    "output": "file contents here",
                    "success": true
                })),
                error: None,
            })
        });

        let tool_request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(3),
            method: "tool/call".to_string(),
            params: Some(serde_json::json!({
                "session_id": "session-123",
                "tool_name": "ReadFile",
                "arguments": {"path": "/src/main.rs"}
            })),
        };

        let response = server.handle_request(tool_request).await;
        assert!(response.error.is_none());
        assert!(response.result.is_some());
    }

    #[tokio::test]
    async fn test_acp_server_session_end_handler() {
        let mut server = AcpServer::new();

        // Create a session
        let create_request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "session/create".to_string(),
            params: Some(serde_json::json!({ "model": "claude-3" })),
        };
        let create_response = server.handle_request(create_request).await;
        let result = create_response.result.unwrap();
        let session_id = result["sessionId"].as_str().unwrap().to_string();

        // Register session/end handler
        server.register_handler("session/end", move |request| {
            let params: serde_json::Value = request.params;
            let sid = params
                .get("session_id")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");

            Ok(AcpResponse {
                success: true,
                result: Some(serde_json::json!({
                    "session_id": sid,
                    "ended": true,
                    "summary": "Session ended normally"
                })),
                error: None,
            })
        });

        let end_request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(4),
            method: "session/end".to_string(),
            params: Some(serde_json::json!({
                "session_id": session_id
            })),
        };

        let response = server.handle_request(end_request).await;
        assert!(response.error.is_none());
        let result = response.result.unwrap();
        assert_eq!(result["ended"], serde_json::json!(true));
    }

    #[tokio::test]
    async fn test_acp_server_multiple_sessions() {
        let server = AcpServer::new();

        // Create multiple sessions
        let request1 = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "session/create".to_string(),
            params: Some(serde_json::json!({"model": "claude-3"})),
        };

        let request2 = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(2),
            method: "session/create".to_string(),
            params: Some(serde_json::json!({"model": "gpt-5"})),
        };

        let response1 = server.handle_request(request1).await;
        let response2 = server.handle_request(request2).await;

        assert!(response1.error.is_none());
        assert!(response2.error.is_none());

        let result1 = response1.result.unwrap();
        let result2 = response2.result.unwrap();
        let session_id1 = result1["sessionId"].as_str().unwrap().to_string();
        let session_id2 = result2["sessionId"].as_str().unwrap().to_string();

        // Sessions should be different
        assert_ne!(session_id1, session_id2);
    }

    #[tokio::test]
    async fn test_acp_server_error_propagation() {
        let mut server = AcpServer::new();

        // Register a handler that fails
        server.register_handler("failing/method", |_request| {
            Err(AcpError::Internal(
                "Intentional failure for testing".to_string(),
            ))
        });

        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "failing/method".to_string(),
            params: None,
        };

        let response = server.handle_request(request).await;
        assert!(response.error.is_some());
        let error = response.error.unwrap();
        assert!(
            error.message.contains("Intentional failure") || error.message.contains("Internal")
        );
    }
}
