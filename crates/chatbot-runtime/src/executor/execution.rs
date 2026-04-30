use crate::session::{Session, SessionId, SessionManager};
use crate::EventBus;
use chatbot_core::agent::{Agent, AgentConfig, AgentError, AgentMode, AgentResult};
use chatbot_core::tool_executor::ToolExecutor;
use chatbot_provider_api::{ModelProvider, ProviderError, StreamingResponse};
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::RwLock;

use super::session::ExecutorError;

impl RuntimeExecutor {
    /// Execute a session with the given run request.
    pub async fn execute_session(
        &self,
        session_id: &SessionId,
        run_request: &RunRequest,
    ) -> Result<AgentResult, ExecutorError> {
        let provider = self.provider.as_ref().ok_or(ExecutorError::NoProvider)?;

        let session = {
            let manager = self.session_manager.read().await;
            manager.get_session(session_id).cloned()
        };

        let session =
            session.ok_or_else(|| ExecutorError::SessionNotFound(session_id.to_string()))?;

        // Build initial message from the run request's prompt
        let initial_messages = vec![Message {
            role: MessageRole::User,
            content: run_request.prompt.clone(),
            name: None,
            tool_calls: None,
            tool_result: None,
        }];

        let mut agent_config = AgentConfig::default();
        if session.model.contains("claude") {
            agent_config.mode = AgentMode::Interactive;
        }

        let mut agent = Agent::new(agent_config);

        let result = agent
            .run(provider.as_ref(), initial_messages, session.model.clone())
            .await
            .map_err(ExecutorError::Agent)?;

        // Update session state
        {
            let mut manager = self.session_manager.write().await;
            if let Some(session) = manager.get_session_mut(session_id) {
                session.complete();
            }
        }

        self.event_bus.publish(
            self.event_bus
                .event(crate::event::EventType::SessionEnd)
                .with_session(session_id)
                .with_data(serde_json::json!({
                    "success": true
                }))
                .build(),
        );

        Ok(result)
    }
}
