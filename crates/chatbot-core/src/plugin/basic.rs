use super::error::PluginResult;
use super::lifecycle::{Plugin, PluginPhase};
use super::metadata::PluginMetadata;
use super::provider::{ProviderCapabilities, ProviderConfig, ProviderInstance, ProviderPlugin};
use super::tool::{ToolExecutionResult, ToolPlugin};
use crate::tool_registry::ToolSchema;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct BasicPlugin {
    pub metadata: PluginMetadata,
    pub phase: PluginPhase,
    pub tools: Vec<String>,
    pub providers: Vec<String>,
    pub permission_profile: String,
}

impl Plugin for BasicPlugin {
    fn metadata(&self) -> &PluginMetadata {
        &self.metadata
    }

    fn init(&mut self, _config: Value) -> PluginResult<()> {
        self.phase = PluginPhase::Active;
        Ok(())
    }

    fn shutdown(&mut self) -> PluginResult<()> {
        self.phase = PluginPhase::Deactivated;
        Ok(())
    }

    fn phase(&self) -> PluginPhase {
        self.phase
    }
}

impl ToolPlugin for BasicPlugin {
    fn tool_names(&self) -> Vec<String> {
        self.tools.clone()
    }

    fn tool_schemas(&self) -> Vec<ToolSchema> {
        Vec::new()
    }

    fn execute_tool(
        &self,
        tool_name: &str,
        _arguments: Value,
    ) -> PluginResult<ToolExecutionResult> {
        Ok(ToolExecutionResult {
            success: false,
            output: String::new(),
            error: Some(format!(
                "Tool '{tool_name}' is not implemented by BasicPlugin"
            )),
        })
    }

    fn check_tool_permission(
        &self,
        _tool_name: &str,
        _permission_profile: &str,
    ) -> PluginResult<()> {
        let _ = &self.permission_profile;
        Ok(())
    }
}

impl ProviderPlugin for BasicPlugin {
    fn provider_families(&self) -> Vec<String> {
        self.providers.clone()
    }

    fn get_capabilities(&self, family: &str) -> Option<ProviderCapabilities> {
        self.providers
            .iter()
            .any(|provider| provider == family)
            .then(ProviderCapabilities::default)
    }

    fn create_provider(
        &self,
        family: &str,
        config: ProviderConfig,
    ) -> PluginResult<Box<dyn ProviderInstance>> {
        Ok(Box::new(BasicProviderInstance {
            family: family.to_string(),
            model: config.model.unwrap_or_else(|| "unknown".to_string()),
            streaming: true,
        }))
    }
}

#[derive(Debug, Clone)]
pub struct BasicProviderInstance {
    pub family: String,
    pub model: String,
    pub streaming: bool,
}

impl ProviderInstance for BasicProviderInstance {
    fn family(&self) -> &str {
        &self.family
    }

    fn model(&self) -> &str {
        &self.model
    }

    fn supports_streaming(&self) -> bool {
        self.streaming
    }
}
