//! Provider capabilities.
//!
//! Defines what capabilities a provider supports.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Capability flags for provider adapters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Capability {
    /// Streaming responses (SSE, chunked transfer).
    Streaming,
    /// Function calling / tool use.
    FunctionCalling,
    /// Vision / image input.
    Vision,
    /// JSON mode / structured output.
    JsonMode,
    /// Context length > 128k tokens.
    ExtendedContext,
    /// Message history management.
    MessageHistory,
    /// Resume / continue generation.
    Resume,
}

impl Capability {
    /// Get the capability identifier string.
    pub fn as_str(&self) -> &'static str {
        match self {
            Capability::Streaming => "streaming",
            Capability::FunctionCalling => "function_calling",
            Capability::Vision => "vision",
            Capability::JsonMode => "json_mode",
            Capability::ExtendedContext => "extended_context",
            Capability::MessageHistory => "message_history",
            Capability::Resume => "resume",
        }
    }

    /// Parse from string.
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "streaming" => Some(Capability::Streaming),
            "function_calling" => Some(Capability::FunctionCalling),
            "vision" => Some(Capability::Vision),
            "json_mode" => Some(Capability::JsonMode),
            "extended_context" => Some(Capability::ExtendedContext),
            "message_history" => Some(Capability::MessageHistory),
            "resume" => Some(Capability::Resume),
            _ => None,
        }
    }
}

/// Capabilities container.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capabilities {
    /// Set of supported capabilities.
    capabilities: HashSet<String>,
    /// Maximum context length tokens (if known).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_context_tokens: Option<u32>,
}

impl Capabilities {
    /// Create new empty capabilities.
    pub fn new() -> Self {
        Self {
            capabilities: HashSet::new(),
            max_context_tokens: None,
        }
    }

    /// Add a capability.
    #[allow(clippy::should_implement_trait)]
    pub fn add(mut self, capability: Capability) -> Self {
        self.capabilities.insert(capability.as_str().to_string());
        self
    }

    /// Add multiple capabilities.
    pub fn add_all(mut self, caps: &[Capability]) -> Self {
        for cap in caps {
            self.capabilities.insert(cap.as_str().to_string());
        }
        self
    }

    /// Set max context tokens.
    pub fn with_max_context(mut self, tokens: u32) -> Self {
        self.max_context_tokens = Some(tokens);
        self
    }

    /// Check if a capability is present.
    pub fn has(&self, capability: &str) -> bool {
        self.capabilities.contains(capability)
    }

    /// Check if all given capabilities are present.
    pub fn has_all(&self, capabilities: &[&str]) -> bool {
        capabilities.iter().all(|c| self.has(c))
    }

    /// Get all capability names.
    pub fn list(&self) -> Vec<&str> {
        self.capabilities.iter().map(|s| s.as_str()).collect()
    }

    /// Create default capabilities for Claude-family.
    pub fn claude_default() -> Self {
        Self::new()
            .add(Capability::Streaming)
            .add(Capability::FunctionCalling)
            .add(Capability::Vision)
            .add(Capability::ExtendedContext)
            .add(Capability::MessageHistory)
            .add(Capability::Resume)
            .with_max_context(200_000)
    }

    /// Create default capabilities for OpenAI-compatible.
    pub fn openai_default() -> Self {
        Self::new()
            .add(Capability::Streaming)
            .add(Capability::FunctionCalling)
            .add(Capability::JsonMode)
            .add(Capability::ExtendedContext)
            .add(Capability::MessageHistory)
    }
}

impl Default for Capabilities {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capability_as_str() {
        assert_eq!(Capability::Streaming.as_str(), "streaming");
        assert_eq!(Capability::FunctionCalling.as_str(), "function_calling");
    }

    #[test]
    fn test_capability_from_str() {
        assert_eq!(
            Capability::from_str("streaming"),
            Some(Capability::Streaming)
        );
        assert_eq!(Capability::from_str("invalid"), None);
    }

    #[test]
    fn test_capabilities_new() {
        let caps = Capabilities::new();
        assert!(caps.list().is_empty());
    }

    #[test]
    fn test_capabilities_add() {
        let caps = Capabilities::new()
            .add(Capability::Streaming)
            .add(Capability::FunctionCalling);

        assert!(caps.has("streaming"));
        assert!(caps.has("function_calling"));
        assert!(!caps.has("vision"));
    }

    #[test]
    fn test_capabilities_has_all() {
        let caps = Capabilities::new()
            .add(Capability::Streaming)
            .add(Capability::FunctionCalling);

        assert!(caps.has_all(&["streaming", "function_calling"]));
        assert!(!caps.has_all(&["streaming", "vision"]));
    }

    #[test]
    fn test_claude_default_capabilities() {
        let caps = Capabilities::claude_default();
        assert!(caps.has("streaming"));
        assert!(caps.has("function_calling"));
        assert!(caps.has("vision"));
        assert!(caps.has("extended_context"));
        assert!(caps.has("resume"));
    }

    #[test]
    fn test_openai_default_capabilities() {
        let caps = Capabilities::openai_default();
        assert!(caps.has("streaming"));
        assert!(caps.has("function_calling"));
        assert!(caps.has("json_mode"));
    }
}
