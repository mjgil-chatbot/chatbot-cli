use chatbot_provider_api::ProviderError;
use thiserror::Error;

use super::session::ExecutorError;

impl RuntimeExecutor {
    /// Execute a tool directly.
    pub async fn execute_tool(
        &self,
        tool_name: &str,
        arguments: serde_json::Value,
    ) -> Result<String, ExecutorError> {
        self.tool_executor
            .execute(tool_name, arguments)
            .await
            .map_err(ExecutorError::Agent)
    }
}