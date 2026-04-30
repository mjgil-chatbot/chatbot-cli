//! Provider model implementations crate for chatbot.
//!
//! Owns: provider-specific implementations (OpenAI, Anthropic, Gemini, etc.)
//! that implement the `chatbot_provider_api::ModelProvider` trait.
//! Core types are re-exported from `chatbot-provider-api` for backward
//! compatibility during migration (Task 8: resolve deferred crate violations).
//! Must NOT own: transport execution, session persistence.

pub mod error;
pub mod provider;

pub mod anthropic;
pub mod fireworks;
pub mod gemini;
pub mod kimi;
pub mod local;
mod nvidia_rate_limit;
pub mod openai;
pub mod openai_compatible;
pub mod openrouter;
pub mod openrouter_rate_limit;
pub mod qwen;

// Re-export core types from chatbot-provider-api as the canonical source.
// Previously defined locally in this crate; migration to provider-api
// resolves the deferred dependency violation (Task 8).
pub use chatbot_provider_api::{
    adapter::{ChatMessage, Message, MessageRole},
    provider::{ModelAlias, ModelCatalog, RoutingRules, TaskType, ToolDefinition},
    ChatRequest, ChatResponse, ProviderError, StreamEvent, ToolCall, Usage,
};

pub use anthropic::AnthropicProvider;
pub use fireworks::FireworksProvider;
pub use gemini::GeminiProvider;
pub use kimi::KimiProvider;
pub use local::LocalModelProvider;
pub use openai::OpenAiProvider;
pub use openai_compatible::OpenAiCompatibleProvider;
pub use openrouter::OpenRouterProvider;
pub use qwen::QwenProvider;
