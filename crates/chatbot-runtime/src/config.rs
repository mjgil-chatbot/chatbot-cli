//! Runtime configuration.
//!
//! Manages the runtime configuration including provider settings, defaults, and overrides.

use serde::{Deserialize, Serialize};

use crate::{Result, RuntimeError};

/// Runtime configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RuntimeConfig {
    /// Default provider ID.
    pub default_provider: String,
    /// Default model.
    pub default_model: String,
    /// Provider-specific configurations.
    pub providers: ProviderConfigs,
    /// MCP configuration.
    pub mcp: McpConfig,
    /// Feature flags.
    pub features: FeatureFlags,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderConfigs {
    /// Anthropic provider settings.
    pub anthropic: ProviderConfig,
    /// OpenAI provider settings.
    pub openai: ProviderConfig,
    /// OpenRouter provider settings.
    pub openrouter: ProviderConfig,
    /// Google provider settings.
    pub google: ProviderConfig,
    /// MiniMax provider settings.
    pub minimax: ProviderConfig,
    /// Zhipu provider settings.
    pub zhipu: ProviderConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// API key (if not set, uses environment).
    pub api_key: Option<String>,
    /// Base URL override.
    pub base_url: Option<String>,
    /// Request timeout in seconds.
    pub timeout_secs: Option<u64>,
    /// Default model override.
    pub default_model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpConfig {
    /// Whether MCP is enabled.
    pub enabled: bool,
    /// MCP server configurations.
    pub servers: Vec<McpServerConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    /// Server name.
    pub name: String,
    /// Command to run.
    pub command: String,
    /// Command arguments.
    pub args: Vec<String>,
    /// Environment variables.
    pub env: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureFlags {
    /// Enable streaming.
    pub streaming: bool,
    /// Enable function calling.
    pub function_calling: bool,
    /// Enable resume/continue.
    pub resume: bool,
    /// Enable MCP tools.
    pub mcp_tools: bool,
}

impl RuntimeConfig {
    /// Create a new config with defaults.
    pub fn new() -> Self {
        Self {
            default_provider: "anthropic".to_string(),
            default_model: "claude-3-5-haiku-20241022".to_string(),
            providers: ProviderConfigs::default(),
            mcp: McpConfig::default(),
            features: FeatureFlags::default(),
        }
    }

    /// Get a provider config by ID.
    pub fn provider_config(&self, provider_id: &str) -> Option<&ProviderConfig> {
        match provider_id {
            "anthropic" => Some(&self.providers.anthropic),
            "openai" => Some(&self.providers.openai),
            "openrouter" => Some(&self.providers.openrouter),
            "google" => Some(&self.providers.google),
            "minimax" => Some(&self.providers.minimax),
            "zhipu" => Some(&self.providers.zhipu),
            _ => None,
        }
    }

    /// Validate the configuration.
    pub fn validate(&self) -> Result<()> {
        if self.default_provider.is_empty() {
            return Err(RuntimeError::Config(
                "default provider cannot be empty".to_string(),
            ));
        }
        if self.default_model.is_empty() {
            return Err(RuntimeError::Config(
                "default model cannot be empty".to_string(),
            ));
        }
        Ok(())
    }
}

impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            api_key: None,
            base_url: None,
            timeout_secs: Some(120),
            default_model: None,
        }
    }
}

impl Default for FeatureFlags {
    fn default() -> Self {
        Self {
            streaming: true,
            function_calling: true,
            resume: true,
            mcp_tools: true,
        }
    }
}

/// Runtime catalog wrapper.
pub struct RuntimeCatalog {
    catalog: chatbot_provider_catalog::ProviderCatalog,
}

impl RuntimeCatalog {
    /// Create a new runtime catalog.
    pub fn new() -> Self {
        Self {
            catalog: chatbot_provider_catalog::ProviderCatalog::new(),
        }
    }

    /// Get a provider by ID.
    pub fn get_provider(&self, id: &str) -> Option<&chatbot_provider_catalog::ProviderMetadata> {
        self.catalog.get(id)
    }

    /// List all provider IDs.
    pub fn provider_ids(&self) -> Vec<&str> {
        self.catalog.ids()
    }
}

impl Default for RuntimeCatalog {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_runtime_config_new() {
        let config = RuntimeConfig::new();
        assert_eq!(config.default_provider, "anthropic");
        assert_eq!(config.default_model, "claude-3-5-haiku-20241022");
    }

    #[test]
    fn test_runtime_config_validate() {
        let config = RuntimeConfig::new();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_runtime_config_validate_empty_provider() {
        let mut config = RuntimeConfig::new();
        config.default_provider = "".to_string();
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_runtime_config_get_provider() {
        let config = RuntimeConfig::new();
        let provider = config.provider_config("anthropic");
        assert!(provider.is_some());
    }

    #[test]
    fn test_runtime_catalog_new() {
        let catalog = RuntimeCatalog::new();
        assert!(!catalog.provider_ids().is_empty());
    }

    #[test]
    fn test_feature_flags_default() {
        let flags = FeatureFlags::default();
        assert!(flags.streaming);
        assert!(flags.function_calling);
    }
}
