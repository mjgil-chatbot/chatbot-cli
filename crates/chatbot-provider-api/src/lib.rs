//! Provider API crate for chatbot.
//!
//! Owns: adapter traits, transport request/response types, auth models, capabilities, resume handles.
//! Must NOT own: concrete provider metadata, runtime orchestration.

pub mod adapter;
pub mod auth;
pub mod capabilities;
pub mod provider;
pub mod resume;
pub mod stream;
pub mod transport;

use thiserror::Error;

// Re-export adapter types
pub use adapter::{
    AdapterFactory, AdapterRegistry, AuthConfig, ChatMessage, ChatRequest, Choice, Message,
    MessageRole, ModelMetadata, ResumeRequest, ToolCallSpec, ToolResultSpec, ToolSpec,
};

// Re-export stream types (canonical versions shared with provider implementations)
pub use stream::{StreamEvent, StreamingResponse, ToolCall, Usage};

// Re-export ChatResponse from adapter (uses stream::Usage)
pub use adapter::ChatResponse;

// Re-export provider trait and catalog types (canonical location)
pub use provider::{
    ModelAlias, ModelCatalog, ModelProvider, Router, RoutingRules, TaskType, ToolDefinition,
};

/// Errors that can occur in provider API operations.
#[derive(Error, Debug, Clone)]
pub enum ProviderError {
    #[error("Adapter error: {0}")]
    Adapter(String),

    #[error("Auth error: {0}")]
    Auth(String),

    #[error("Transport error: {0}")]
    Transport(String),

    #[error("Capability error: {0}")]
    Capability(String),

    #[error("Resume error: {0}")]
    Resume(String),
}

/// Result type for provider API operations.
pub type Result<T> = std::result::Result<T, ProviderError>;
