use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Root configuration schema for chatbot CLI.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub model: ModelConfig,

    #[serde(default)]
    pub providers: HashMap<String, ProviderConfig>,

    #[serde(default)]
    pub routing: RoutingConfig,

    #[serde(default)]
    pub profiles: HashMap<String, ProfileConfig>,

    #[serde(default)]
    pub mcp: McpConfig,

    #[serde(default)]
    pub safety: SafetyConfig,

    #[serde(default)]
    pub logging: LoggingConfig,
}

/// Model configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    #[serde(default = "default_model")]
    pub default: String,
    #[serde(default)]
    pub aliases: HashMap<String, String>,
}

pub(crate) fn default_model() -> String {
    "openai:gpt-5.5".to_string()
}

/// Provider configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderConfig {
    #[serde(default)]
    pub r#type: String,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub env_key: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub auth: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oauth_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oauth_refresh: Option<String>,
}

/// Routing configuration for task-based routing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingConfig {
    #[serde(default = "default_routing")]
    pub small_edits: String,
    #[serde(default = "default_routing")]
    pub repo_analysis: String,
    #[serde(default = "default_routing")]
    pub security_review: String,
    #[serde(default = "default_routing")]
    pub cost_sensitive: String,
}

pub(crate) fn default_routing() -> String {
    "openai:gpt-5.5".to_string()
}

/// Profile configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileConfig {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub permission_profile: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
}

/// MCP server configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpConfig {
    #[serde(default)]
    pub servers: HashMap<String, McpServerConfig>,
}

/// Single MCP server configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpServerConfig {
    #[serde(default)]
    pub transport: String,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Option<Vec<String>>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub headers: Option<HashMap<String, String>>,
    #[serde(default)]
    pub approval: Option<String>,
    #[serde(default)]
    pub include_tools: Option<Vec<String>>,
    #[serde(default)]
    pub exclude_tools: Option<Vec<String>>,
}

/// Safety configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafetyConfig {
    #[serde(default)]
    pub permission_profile: String,
    #[serde(default)]
    pub approval_mode: Option<String>,
    #[serde(default)]
    pub guardian: Option<GuardianConfig>,
}

/// Guardian configuration for safety rules.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GuardianConfig {
    #[serde(default)]
    pub deny: Vec<String>,
    #[serde(default)]
    pub require_user: Vec<String>,
}

/// Logging configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    #[serde(default = "default_log_level")]
    pub level: String,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default = "default_redact")]
    pub redact: bool,
}

pub(crate) fn default_log_level() -> String {
    "info".to_string()
}

pub(crate) fn default_redact() -> bool {
    true
}

/// MiniMax provider constants.
pub const MINIMAX_PROVIDER_NAME: &str = "minimax";
pub const MINIMAX_PROVIDER_TYPE: &str = "anthropic";
pub const MINIMAX_BASE_URL: &str = "https://api.minimax.io/anthropic";
pub const MINIMAX_DEFAULT_MODEL: &str = "MiniMax-M3.1-Flash";
pub const MINIMAX_ENV_KEY: &str = "MINIMAX_API_KEY";

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            default: default_model(),
            aliases: HashMap::new(),
        }
    }
}

impl Default for RoutingConfig {
    fn default() -> Self {
        Self {
            small_edits: default_routing(),
            repo_analysis: default_routing(),
            security_review: default_routing(),
            cost_sensitive: default_routing(),
        }
    }
}

impl Default for SafetyConfig {
    fn default() -> Self {
        Self {
            permission_profile: "workspace-write".to_string(),
            approval_mode: None,
            guardian: None,
        }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: default_log_level(),
            file: None,
            redact: default_redact(),
        }
    }
}
