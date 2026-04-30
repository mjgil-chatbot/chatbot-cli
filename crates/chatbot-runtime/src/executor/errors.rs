use thiserror::Error;

/// Errors for runtime executor.
#[derive(Error, Debug)]
pub enum ExecutorError {
    #[error("Agent error: {0}")]
    Agent(#[from] chatbot_core::agent::AgentError),

    #[error("Provider error: {0}")]
    Provider(#[from] chatbot_provider_api::ProviderError),

    #[error("Session not found: {0}")]
    SessionNotFound(String),

    #[error("Session already exists: {0}")]
    SessionAlreadyExists(String),

    #[error("No provider configured")]
    NoProvider,
}