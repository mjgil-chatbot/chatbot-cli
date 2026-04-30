//! Wire SDK for connecting to chatbot-cli via stdin/stdout JSON-RPC.
//!
//! This module provides a complete SDK for interacting with chatbot-cli
//! via the Wire JSON-RPC protocol.

use crate::protocol_schemas::{JsonRpcRequest, JsonRpcResponse, SessionCreateRequest};
use crate::wire_transport::WireTransport;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Session handle for Wire communication
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireSession {
    pub session_id: String,
    pub created_at: u64,
}

/// SDK configuration for Wire session
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SdkConfig {
    pub model: Option<String>,
    pub provider: Option<String>,
    pub system_prompt: Option<String>,
    pub tools: Option<Vec<String>>,
}

/// Wire SDK for chatbot-cli communication.
pub struct WireSdk {
    transport: Arc<RwLock<WireTransport>>,
    config: SdkConfig,
}

impl WireSdk {
    /// Create a new WireSdk instance.
    pub fn new(config: SdkConfig) -> Self {
        Self {
            transport: Arc::new(RwLock::new(WireTransport::new())),
            config,
        }
    }

    /// Create a new session.
    pub async fn create_session(&self) -> Result<WireSession, String> {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "session/create".to_string(),
            params: Some(
                serde_json::to_value(&SessionCreateRequest {
                    model: self.config.model.clone(),
                    provider: self.config.provider.clone(),
                    system_prompt: self.config.system_prompt.clone(),
                    tools: self.config.tools.clone(),
                })
                .unwrap(),
            ),
        };

        let mut transport = self.transport.write().await;
        let response = transport.send_request(&request)?;

        if let Some(error) = response.error {
            return Err(format!(
                "Error creating session: {} - {}",
                error.code, error.message
            ));
        }

        let result = response
            .result
            .ok_or_else(|| "Missing result in response".to_string())?;

        let session = WireSession {
            session_id: result
                .get("sessionId")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string(),
            created_at: result
                .get("createdAt")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
        };

        Ok(session)
    }

    /// Resume an existing session.
    pub async fn resume_session(&self, session_id: &str) -> Result<WireSession, String> {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "session/resume".to_string(),
            params: Some(serde_json::json!({
                "session_id": session_id
            })),
        };

        let mut transport = self.transport.write().await;
        let response = transport.send_request(&request)?;

        if let Some(error) = response.error {
            return Err(format!(
                "Error resuming session: {} - {}",
                error.code, error.message
            ));
        }

        let result = response
            .result
            .ok_or_else(|| "Missing result in response".to_string())?;

        let session = WireSession {
            session_id: result
                .get("sessionId")
                .and_then(|v| v.as_str())
                .unwrap_or(session_id)
                .to_string(),
            created_at: 0,
        };

        Ok(session)
    }

    /// Send a prompt.
    pub async fn send_prompt(
        &self,
        session_id: &str,
        prompt: &str,
    ) -> Result<JsonRpcResponse, String> {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "prompt/send".to_string(),
            params: Some(serde_json::json!({
                "session_id": session_id,
                "prompt": prompt
            })),
        };

        let mut transport = self.transport.write().await;
        transport.send_request(&request)
    }

    /// Send a tool result.
    pub async fn send_tool_result(
        &self,
        session_id: &str,
        tool_call_id: &str,
        output: &str,
    ) -> Result<JsonRpcResponse, String> {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "tool/result".to_string(),
            params: Some(serde_json::json!({
                "session_id": session_id,
                "tool_call_id": tool_call_id,
                "output": output
            })),
        };

        let mut transport = self.transport.write().await;
        transport.send_request(&request)
    }

    /// Send an approval response.
    pub async fn send_approval_response(
        &self,
        session_id: &str,
        decision: &str,
        always: Option<bool>,
    ) -> Result<JsonRpcResponse, String> {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "approval/response".to_string(),
            params: Some(serde_json::json!({
                "session_id": session_id,
                "decision": decision,
                "always": always
            })),
        };

        let mut transport = self.transport.write().await;
        transport.send_request(&request)
    }

    /// End a session.
    pub async fn end_session(&self, session_id: &str) -> Result<JsonRpcResponse, String> {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "session/end".to_string(),
            params: Some(serde_json::json!({
                "session_id": session_id
            })),
        };

        let mut transport = self.transport.write().await;
        transport.send_request(&request)
    }

    /// Get the transport for custom operations.
    pub fn transport(&self) -> Arc<RwLock<WireTransport>> {
        self.transport.clone()
    }
}

impl Default for WireSdk {
    fn default() -> Self {
        Self::new(SdkConfig::default())
    }
}

impl std::fmt::Debug for WireSdk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WireSdk")
            .field("config", &self.config)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wire_session_debug() {
        let session = WireSession {
            session_id: "test-session".to_string(),
            created_at: 1234567890,
        };
        assert!(format!("{:?}", session).contains("test-session"));
    }

    #[test]
    fn test_sdk_config_default() {
        let config = SdkConfig::default();
        assert!(config.model.is_none());
        assert!(config.provider.is_none());
    }

    #[test]
    fn test_wire_sdk_debug() {
        let sdk = WireSdk::default();
        assert!(format!("{:?}", sdk).contains("WireSdk"));
    }
}
