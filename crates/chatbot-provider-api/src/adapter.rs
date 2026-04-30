//! Provider adapter traits.
//!
//! Defines the core traits that all provider adapters must implement.
//! Keeps tool execution out of the adapter layer.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::stream::{StreamingResponse, Usage};
use crate::{capabilities::Capabilities, Result};

/// Core adapter trait for provider implementations.
///
/// Providers implement this trait to handle request building, stream
/// start, metadata access, auth bootstrap, and resume parsing.
#[async_trait]
pub trait ProviderAdapter: Send + Sync {
    /// Get the provider name.
    fn name(&self) -> &str;

    /// Get provider capabilities.
    fn capabilities(&self) -> Capabilities;

    /// Check if the adapter supports a given capability.
    fn supports(&self, capability: &str) -> bool {
        self.capabilities().has(capability)
    }

    /// Build a chat request for the given messages and tools.
    fn build_chat_request(
        &self,
        messages: &[ChatMessage],
        tools: Option<&[ToolSpec]>,
        model: &str,
    ) -> Result<ChatRequest>;

    /// Start a streaming chat session.
    async fn start_stream(&self, request: ChatRequest) -> Result<StreamingResponse>;

    /// Get provider metadata for a model.
    fn model_metadata(&self, model: &str) -> Option<ModelMetadata>;

    /// Bootstrap authentication and return updated config.
    fn bootstrap_auth(&self, config: &mut AuthConfig) -> Result<()>;

    /// Parse a resume handle into a continuation request.
    fn parse_resume(&self, handle: &[u8]) -> Result<ResumeRequest>;
}

/// Chat message in a request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCallSpec>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_result: Option<ToolResultSpec>,
}

/// Message role in a conversation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MessageRole {
    User,
    Assistant,
    System,
    Tool,
}

/// Runtime message for agent loop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: MessageRole,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<crate::stream::ToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_result: Option<ToolResultSpec>,
}

/// Tool specification in a request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_schema: Option<serde_json::Value>,
}

/// Tool call specification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallSpec {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

/// Tool result specification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResultSpec {
    pub tool_call_id: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_error: Option<bool>,
}

/// Chat request built by adapter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<ToolSpec>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
}

/// Chat response from provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub id: String,
    pub model: String,
    pub choices: Vec<Choice>,
    pub usage: Option<Usage>,
}

/// A choice in the chat response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Choice {
    pub index: u32,
    pub message: ChatMessage,
    pub finish_reason: Option<String>,
}

/// Model metadata from provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelMetadata {
    pub name: String,
    pub display_name: String,
    pub family: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_tools: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_streaming: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u32>,
}

/// Auth configuration for a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    pub provider: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key_env: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oauth_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oauth_refresh: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
}

/// Resume request parsed from handle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeRequest {
    pub model: String,
    pub session_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume_token: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_prompt: Option<String>,
}

/// Adapter factory for creating provider adapters.
pub trait AdapterFactory: Send + Sync {
    /// Create a new adapter instance.
    fn create(&self) -> Result<Box<dyn ProviderAdapter>>;

    /// Get the adapter name.
    fn name(&self) -> &str;
}

/// Adapter registry for managing available adapters.
pub struct AdapterRegistry {
    adapters: Vec<Box<dyn ProviderAdapter>>,
}

impl AdapterRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self {
            adapters: Vec::new(),
        }
    }

    /// Register an adapter.
    pub fn register(&mut self, adapter: Box<dyn ProviderAdapter>) {
        self.adapters.push(adapter);
    }

    /// Get an adapter by name.
    pub fn get(&self, name: &str) -> Option<&dyn ProviderAdapter> {
        self.adapters
            .iter()
            .find(|a| a.name() == name)
            .map(|a| a.as_ref())
    }

    /// List all registered adapter names.
    pub fn names(&self) -> Vec<&str> {
        self.adapters.iter().map(|a| a.name()).collect()
    }
}

impl Default for AdapterRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// Compile-time assertion that ProviderAdapter is object-safe.
fn _assert_object_safe(_: &dyn ProviderAdapter) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adapter_registry_new() {
        let registry = AdapterRegistry::new();
        assert!(registry.names().is_empty());
    }

    #[test]
    fn test_chat_message_serde() {
        let msg = ChatMessage {
            role: "user".into(),
            content: "Hello".into(),
            name: None,
            tool_calls: None,
            tool_result: None,
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("user"));
        let parsed: ChatMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.role, "user");
    }

    #[test]
    fn test_chat_request_serde() {
        let request = ChatRequest {
            model: "claude-3".into(),
            messages: vec![ChatMessage {
                role: "user".into(),
                content: "Hi".into(),
                name: None,
                tool_calls: None,
                tool_result: None,
            }],
            tools: None,
            temperature: Some(0.7),
            max_tokens: None,
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("claude-3"));
    }

    #[test]
    fn test_resume_request_serde() {
        let resume = ResumeRequest {
            model: "claude-3".into(),
            session_id: "sess-abc".into(),
            resume_token: Some(serde_json::json!({"token": "xyz"})),
            system_prompt: None,
        };
        let json = serde_json::to_string(&resume).unwrap();
        let parsed: ResumeRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.session_id, "sess-abc");
    }

    #[test]
    fn test_model_metadata_serde() {
        let meta = ModelMetadata {
            name: "claude-sonnet-4-20250514".into(),
            display_name: "Claude Sonnet 4".into(),
            family: "claude".into(),
            supports_tools: Some(true),
            supports_streaming: Some(true),
            context_window: Some(200000),
            max_output_tokens: Some(8192),
        };
        let json = serde_json::to_string(&meta).unwrap();
        assert!(json.contains("200000"));
        let parsed: ModelMetadata = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.context_window, Some(200000));
    }

    #[test]
    fn test_auth_config_serde() {
        let auth = AuthConfig {
            provider: "anthropic".into(),
            api_key: Some("sk-xxx".into()),
            api_key_env: None,
            oauth_token: None,
            oauth_refresh: None,
            endpoint: None,
        };
        let json = serde_json::to_string(&auth).unwrap();
        assert!(json.contains("anthropic"));
    }

    #[test]
    fn test_tool_spec_serde() {
        let tool = ToolSpec {
            name: "shell".into(),
            description: "Execute shell command".into(),
            input_schema: Some(serde_json::json!({
                "type": "object",
                "properties": {
                    "command": {"type": "string"}
                }
            })),
        };
        let json = serde_json::to_string(&tool).unwrap();
        assert!(json.contains("shell"));
    }
}
