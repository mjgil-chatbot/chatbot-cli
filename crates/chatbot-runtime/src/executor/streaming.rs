use chatbot_provider_api::{ModelProvider, ProviderError, StreamingResponse};
use crate::session::{SessionId};
use thiserror::Error;

use super::session::ExecutorError;

impl RuntimeExecutor {
    /// Execute a streaming session.
    pub async fn execute_streaming_session(
        &self,
        session_id: &SessionId,
        run_request: &RunRequest,
    ) -> Result<StreamingResponse, ExecutorError> {
        let provider = self.provider.as_ref().ok_or(ExecutorError::NoProvider)?;

        if !provider.supports_streaming() {
            return Err(ExecutorError::Provider(ProviderError::UnsupportedFeature(
                "Streaming not supported".to_string(),
            )));
        }

        // Build streaming chat request from run request
        let request = chatbot_provider_api::adapter::ChatRequest {
            model: run_request.model.clone().unwrap_or_else(|| session.model.clone()),
            messages: vec![Message {
                role: MessageRole::User,
                content: run_request.prompt.clone(),
                name: None,
                tool_calls: None,
                tool_result: None,
            }],
            temperature: run_request.temperature,
            max_tokens: run_request.max_tokens,
            tools: None, // Tools would be handled separately in agent loop
            stream: true,
        };

        provider
            .streaming_chat(request)
            .await
            .map_err(ExecutorError::Provider)
    }
}
