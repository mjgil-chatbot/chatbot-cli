use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[async_trait::async_trait]
pub trait McpRouter: Send + Sync {
    fn tool_definitions(&self) -> &[chatbot_provider_api::ToolDefinition] {
        &[]
    }

    async fn route(
        &self,
        tool_name: &str,
        arguments: serde_json::Value,
    ) -> Result<String, crate::agent::AgentError>;

    async fn workflow_stop_reason(&self) -> Option<String> {
        None
    }

    fn workflow_round_limit(&self) -> usize {
        12
    }
}

/// Unified tool execution context
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecutionContext {
    pub workspace_root: PathBuf,
    pub permission_profile: String,
    pub env_vars: HashMap<String, String>,
}

impl Default for ToolExecutionContext {
    fn default() -> Self {
        Self {
            workspace_root: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            permission_profile: "workspace-write".to_string(),
            env_vars: HashMap::new(),
        }
    }
}
