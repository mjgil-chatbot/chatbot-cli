use crate::session::{Session, SessionId, SessionManager};
use crate::EventBus;
use chatbot_core::agent::{Agent, AgentConfig, AgentError, AgentMode, AgentResult};
use chatbot_core::tool_executor::ToolExecutor;
use chatbot_provider_api::{ModelProvider, ProviderError, StreamingResponse};
use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::RwLock;

/// Errors for runtime executor.
#[derive(Error, Debug)]
pub enum ExecutorError {
    #[error("Agent error: {0}")]
    Agent(#[from] AgentError),

    #[error("Provider error: {0}")]
    Provider(#[from] ProviderError),

    #[error("Session not found: {0}")]
    SessionNotFound(String),

    #[error("Session already exists: {0}")]
    SessionAlreadyExists(String),

    #[error("No provider configured")]
    NoProvider,
}

/// Runtime executor for managing agent execution.
pub struct RuntimeExecutor {
    session_manager: Arc<RwLock<SessionManager>>,
    event_bus: Arc<EventBus>,
    provider: Option<Arc<dyn ModelProvider>>,
    tool_executor: Arc<ToolExecutor>,
    transcript_path: Option<PathBuf>,
}

impl RuntimeExecutor {
    /// Create a new runtime executor.
    pub fn new() -> Self {
        Self {
            session_manager: Arc::new(RwLock::new(SessionManager::new())),
            event_bus: Arc::new(EventBus::new()),
            provider: None,
            tool_executor: Arc::new(ToolExecutor::new()),
            transcript_path: None,
        }
    }

    /// Set the transcript path for session continuation.
    pub fn with_transcript_path(mut self, path: PathBuf) -> Self {
        self.transcript_path = Some(path);
        self
    }

    /// Set the model provider.
    pub fn with_provider(mut self, provider: Arc<dyn ModelProvider>) -> Self {
        self.provider = Some(provider);
        self
    }

    /// Get the session manager.
    pub fn session_manager(&self) -> Arc<RwLock<SessionManager>> {
        self.session_manager.clone()
    }

    /// Get the event bus.
    pub fn event_bus(&self) -> Arc<EventBus> {
        self.event_bus.clone()
    }

    /// Create a new session.
    pub async fn create_session(
        &self,
        session_id: SessionId,
        model: &str,
    ) -> Result<Session, ExecutorError> {
        let mut manager = self.session_manager.write().await;

        if manager.get_session(&session_id).is_some() {
            return Err(ExecutorError::SessionAlreadyExists(session_id));
        }

        let provider_name = self
            .provider
            .as_ref()
            .map(|p| p.provider_name())
            .unwrap_or("unknown");

        let session = manager.create_session(session_id.clone(), provider_name, model);

        self.event_bus.publish(
            self.event_bus
                .event(crate::event::EventType::SessionStart)
                .with_session(&session_id)
                .with_data(serde_json::json!({
                    "model": model,
                    "provider": provider_name
                }))
                .build(),
        );

        Ok(session.clone())
    }

    /// Get a session by ID.
    pub async fn get_session(&self, session_id: &SessionId) -> Option<Session> {
        let manager = self.session_manager.read().await;
        manager.get_session(session_id).cloned()
    }
}