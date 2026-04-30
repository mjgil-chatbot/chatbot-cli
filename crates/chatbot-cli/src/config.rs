use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::PathBuf;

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    #[serde(default = "default_model")]
    pub default: String,
    #[serde(default)]
    pub aliases: HashMap<String, String>,
}

fn default_model() -> String {
    "openai:gpt-5.5".to_string()
}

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
    #[serde(default)]
    pub project_id: Option<String>,
}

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

fn default_routing() -> String {
    "openai:gpt-5.5".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileConfig {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub permission_profile: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpConfig {
    #[serde(default)]
    pub servers: HashMap<String, McpServerConfig>,
}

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafetyConfig {
    #[serde(default)]
    pub permission_profile: String,
    #[serde(default)]
    pub approval_mode: Option<String>,
    #[serde(default)]
    pub guardian: Option<GuardianConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GuardianConfig {
    #[serde(default)]
    pub deny: Vec<String>,
    #[serde(default)]
    pub require_user: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    #[serde(default = "default_log_level")]
    pub level: String,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default = "default_redact")]
    pub redact: bool,
}

fn default_log_level() -> String {
    "info".to_string()
}

fn default_redact() -> bool {
    true
}

pub const MINIMAX_PROVIDER_NAME: &str = "minimax";
pub const MINIMAX_PROVIDER_TYPE: &str = "anthropic";
pub const MINIMAX_BASE_URL: &str = "https://api.minimax.io/anthropic";
pub const MINIMAX_DEFAULT_MODEL: &str = "MiniMax-M3.1-Flash";
pub const MINIMAX_ENV_KEY: &str = "MINIMAX_API_KEY";

pub const OPENROUTER_PROVIDER_NAME: &str = "openrouter";
pub const OPENROUTER_PROVIDER_TYPE: &str = "openrouter";
pub const OPENROUTER_ENV_KEY: &str = "OPENROUTER_API_KEY";

pub const PACKET_PROVIDER_NAME: &str = "packet";
pub const PACKET_PROVIDER_TYPE: &str = "openai";
pub const PACKET_BASE_URL: &str = "https://api.packet.ai/v1";
pub const PACKET_ENV_KEY: &str = "PACKET_API_KEY";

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

impl Config {
    pub fn load() -> Result<Self, ConfigError> {
        let config = Self::load_with_overrides()?;
        Ok(config)
    }

    pub fn save(&self) -> Result<(), ConfigError> {
        if let Some(path) = Self::global_config_path() {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| ConfigError::Write(path.clone(), e.to_string()))?;
            }
            let content = toml::to_string_pretty(self)
                .map_err(|e| ConfigError::Parse(path.clone(), e.to_string()))?;
            fs::write(&path, content)
                .map_err(|e| ConfigError::Write(path.clone(), e.to_string()))?;
            Ok(())
        } else {
            Err(ConfigError::Write(
                PathBuf::new(),
                "No global config path available".to_string(),
            ))
        }
    }

    pub fn save_to_project_config(&self) -> Result<(), ConfigError> {
        let path = env::current_dir()
            .map_err(|e| ConfigError::Write(PathBuf::new(), e.to_string()))?
            .join(".chatbot")
            .join("config.toml");

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| ConfigError::Write(path.clone(), e.to_string()))?;
        }

        let content = toml::to_string_pretty(self)
            .map_err(|e| ConfigError::Parse(path.clone(), e.to_string()))?;
        fs::write(&path, content).map_err(|e| ConfigError::Write(path.clone(), e.to_string()))
    }

    pub fn apply_minimax_preset(&mut self) {
        self.providers.insert(
            MINIMAX_PROVIDER_NAME.to_string(),
            ProviderConfig {
                r#type: MINIMAX_PROVIDER_TYPE.to_string(),
                base_url: Some(MINIMAX_BASE_URL.to_string()),
                env_key: Some(MINIMAX_ENV_KEY.to_string()),
                api_key: None,
                auth: Some("x-api-key".to_string()),
                project_id: None,
            },
        );
        self.model.default = format!("{}:{}", MINIMAX_PROVIDER_NAME, MINIMAX_DEFAULT_MODEL);
        self.model.aliases.insert(
            MINIMAX_PROVIDER_NAME.to_string(),
            self.model.default.clone(),
        );
    }

    pub fn apply_openrouter_preset(&mut self) {
        self.providers.insert(
            OPENROUTER_PROVIDER_NAME.to_string(),
            ProviderConfig {
                r#type: OPENROUTER_PROVIDER_TYPE.to_string(),
                base_url: None,
                env_key: Some(OPENROUTER_ENV_KEY.to_string()),
                api_key: None,
                auth: None,
                project_id: None,
            },
        );
    }

    /// Built-in preset for the Packet provider (packet.ai Token Factory).
    ///
    /// Packet speaks the OpenAI-compatible protocol, so it reuses the
    /// `openai` provider type with the Token Factory base URL.
    pub fn apply_packet_preset(&mut self) {
        self.providers.insert(
            PACKET_PROVIDER_NAME.to_string(),
            ProviderConfig {
                r#type: PACKET_PROVIDER_TYPE.to_string(),
                base_url: Some(PACKET_BASE_URL.to_string()),
                env_key: Some(PACKET_ENV_KEY.to_string()),
                api_key: None,
                auth: None,
                project_id: None,
            },
        );
    }

    fn load_with_overrides() -> Result<Self, ConfigError> {
        let mut config = Config::default();

        // Apply built-in provider defaults so common providers work out of the box
        config.apply_openrouter_preset();
        config.apply_packet_preset();

        // 1. Load global config: ~/.chatbot/config.toml
        if let Some(global_path) = Self::global_config_path() {
            if global_path.exists() {
                let global_config = Self::load_from_file(&global_path)?;
                config = Self::merge(config, global_config);
            }
        }

        // 2. Load project config: .chatbot/config.toml
        if let Some(project_path) = Self::project_config_path() {
            if project_path.exists() {
                let project_config = Self::load_from_file(&project_path)?;
                config = Self::merge(config, project_config);
            }
        }

        // 3. Apply environment variable overrides
        config = Self::apply_env_overrides(config);

        Ok(config)
    }

    fn load_from_file(path: &PathBuf) -> Result<Config, ConfigError> {
        let content =
            fs::read_to_string(path).map_err(|e| ConfigError::Read(path.clone(), e.to_string()))?;

        toml::from_str(&content).map_err(|e| ConfigError::Parse(path.clone(), e.to_string()))
    }

    fn global_config_path() -> Option<PathBuf> {
        if let Some(path) = xdg_config_override(env::var_os("XDG_CONFIG_HOME")) {
            return Some(path);
        }
        ProjectDirs::from("com", "chatbot-cli", "chatbot-cli")
            .map(|dirs| dirs.config_dir().join("config.toml"))
    }

    fn project_config_path() -> Option<PathBuf> {
        let current_dir = env::current_dir().ok()?;
        let config_path = current_dir.join(".chatbot").join("config.toml");
        if config_path.exists() {
            Some(config_path)
        } else {
            None
        }
    }

    fn merge(mut base: Config, override_config: Config) -> Config {
        // Merge model config
        if !override_config.model.default.is_empty()
            && override_config.model.default != default_model()
        {
            base.model.default = override_config.model.default;
        }
        base.model.aliases.extend(override_config.model.aliases);

        // Merge providers
        for (key, value) in override_config.providers {
            base.providers.insert(key, value);
        }

        // Merge routing
        if !override_config.routing.small_edits.is_empty()
            && override_config.routing.small_edits != default_routing()
        {
            base.routing.small_edits = override_config.routing.small_edits;
        }
        if !override_config.routing.repo_analysis.is_empty()
            && override_config.routing.repo_analysis != default_routing()
        {
            base.routing.repo_analysis = override_config.routing.repo_analysis;
        }
        if !override_config.routing.security_review.is_empty()
            && override_config.routing.security_review != default_routing()
        {
            base.routing.security_review = override_config.routing.security_review;
        }
        if !override_config.routing.cost_sensitive.is_empty()
            && override_config.routing.cost_sensitive != default_routing()
        {
            base.routing.cost_sensitive = override_config.routing.cost_sensitive;
        }

        // Merge profiles
        for (key, value) in override_config.profiles {
            base.profiles.insert(key, value);
        }

        // Merge MCP
        for (key, value) in override_config.mcp.servers {
            base.mcp.servers.insert(key, value);
        }

        // Merge safety
        if !override_config.safety.permission_profile.is_empty() {
            base.safety.permission_profile = override_config.safety.permission_profile;
        }
        if override_config.safety.approval_mode.is_some() {
            base.safety.approval_mode = override_config.safety.approval_mode;
        }
        if override_config.safety.guardian.is_some() {
            base.safety.guardian = override_config.safety.guardian;
        }

        // Merge logging
        if !override_config.logging.level.is_empty()
            && override_config.logging.level != default_log_level()
        {
            base.logging.level = override_config.logging.level;
        }
        if override_config.logging.file.is_some() {
            base.logging.file = override_config.logging.file;
        }
        if override_config.logging.redact != default_redact() {
            base.logging.redact = override_config.logging.redact;
        }

        base
    }

    fn apply_env_overrides(mut config: Config) -> Config {
        // CHATBOT_MODEL overrides config.model.default
        if let Ok(model) = env::var("CHATBOT_MODEL") {
            if !model.is_empty() {
                config.model.default = model;
            }
        }

        // CHATBOT_PROVIDER_OPENAI_API_KEY / CHATBOT_PROVIDER_*_BASE_URL style overrides
        for (key, value) in env::vars() {
            if key.starts_with("CHATBOT_PROVIDER_") && key.ends_with("_API_KEY") {
                let provider = key
                    .strip_prefix("CHATBOT_PROVIDER_")
                    .unwrap()
                    .strip_suffix("_API_KEY")
                    .unwrap()
                    .to_lowercase();

                if let Some(provider_config) = config.providers.get_mut(&provider) {
                    provider_config.env_key = Some(key.clone());
                } else {
                    config.providers.insert(
                        provider,
                        ProviderConfig {
                            env_key: Some(key.clone()),
                            ..Default::default()
                        },
                    );
                }
            }
            if key.starts_with("CHATBOT_PROVIDER_") && key.ends_with("_BASE_URL") {
                let provider = key
                    .strip_prefix("CHATBOT_PROVIDER_")
                    .unwrap()
                    .strip_suffix("_BASE_URL")
                    .unwrap()
                    .to_lowercase();

                if let Some(provider_config) = config.providers.get_mut(&provider) {
                    provider_config.base_url = Some(value.clone());
                } else {
                    config.providers.insert(
                        provider,
                        ProviderConfig {
                            base_url: Some(value.clone()),
                            ..Default::default()
                        },
                    );
                }
            }
        }

        // CHATBOT_LOG_LEVEL overrides
        if let Ok(level) = env::var("CHATBOT_LOG_LEVEL") {
            if !level.is_empty() {
                config.logging.level = level;
            }
        }

        // CHATBOT_PERMISSION_PROFILE overrides
        if let Ok(profile) = env::var("CHATBOT_PERMISSION_PROFILE") {
            if !profile.is_empty() {
                config.safety.permission_profile = profile;
            }
        }

        config
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("Failed to read config file {0}: {1}")]
    Read(PathBuf, String),

    #[error("Failed to parse config file {0}: {1}")]
    Parse(PathBuf, String),

    #[error("Failed to write config file {0}: {1}")]
    Write(PathBuf, String),

    #[error("Validation failed: {0}")]
    Validation(String),
}

pub struct ConfigValidator;

impl ConfigValidator {
    pub fn validate(config: &Config) -> Result<(), Vec<ConfigError>> {
        let mut errors = Vec::new();

        // Validate model aliases format (provider:model)
        for (alias, target) in &config.model.aliases {
            if !target.contains(':') {
                errors.push(ConfigError::Validation(format!(
                    "Model alias '{}' target '{}' must be in provider:model format",
                    alias, target
                )));
            }
        }

        // Validate routing targets are in provider:model format
        let routing_targets = [
            ("small_edits", &config.routing.small_edits),
            ("repo_analysis", &config.routing.repo_analysis),
            ("security_review", &config.routing.security_review),
            ("cost_sensitive", &config.routing.cost_sensitive),
        ];

        for (name, target) in routing_targets {
            if !target.is_empty() && !target.contains(':') {
                errors.push(ConfigError::Validation(format!(
                    "Routing '{}' target '{}' must be in provider:model format",
                    name, target
                )));
            }
        }

        // Validate permission profile names
        let valid_profiles = [
            "read-only",
            "plan",
            "workspace-write",
            "auto",
            "full-access",
        ];
        if !valid_profiles.contains(&config.safety.permission_profile.as_str()) {
            errors.push(ConfigError::Validation(format!(
                "Permission profile '{}' must be one of: {:?}",
                config.safety.permission_profile, valid_profiles
            )));
        }

        // Validate log level
        let valid_levels = ["trace", "debug", "info", "warn", "error"];
        if !valid_levels.contains(&config.logging.level.as_str()) {
            errors.push(ConfigError::Validation(format!(
                "Log level '{}' must be one of: {:?}",
                config.logging.level, valid_levels
            )));
        }

        // Validate provider types
        let valid_provider_types = [
            "openai",
            "anthropic",
            "gemini",
            "qwen",
            "kimi",
            "openrouter",
            "fireworks",
            "local",
        ];
        for (name, provider) in &config.providers {
            if !provider.r#type.is_empty()
                && !valid_provider_types.contains(&provider.r#type.as_str())
            {
                errors.push(ConfigError::Validation(format!(
                    "Provider '{}' type '{}' must be one of: {:?}",
                    name, provider.r#type, valid_provider_types
                )));
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    pub fn validate_or_log(config: &Config) {
        if let Err(errors) = Self::validate(config) {
            for error in errors {
                eprintln!("Config warning: {}", error);
            }
        }
    }
}

/// Honor an explicit `XDG_CONFIG_HOME` on every platform (macOS `ProjectDirs`
/// otherwise ignores it) so isolated bridge homes can supply provider config.
fn xdg_config_override(xdg: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let base = PathBuf::from(xdg.filter(|v| !v.is_empty())?);
    Some(base.join("chatbot-cli").join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xdg_config_override_uses_chatbot_cli_subdir() {
        assert_eq!(
            xdg_config_override(Some("/x".into())),
            Some(PathBuf::from("/x/chatbot-cli/config.toml"))
        );
        assert_eq!(xdg_config_override(Some("".into())), None);
        assert_eq!(xdg_config_override(None), None);
    }
    use std::collections::HashMap;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.model.default, "openai:gpt-5.5");
        assert!(config.providers.is_empty());
        assert_eq!(config.safety.permission_profile, "workspace-write");
    }

    #[test]
    fn test_config_validation_valid() {
        let config = Config::default();
        assert!(ConfigValidator::validate(&config).is_ok());
    }

    #[test]
    fn test_config_validation_invalid_alias() {
        let config = Config {
            model: ModelConfig {
                default: "openai:gpt-5.5".to_string(),
                aliases: [("my-alias".to_string(), "invalid-format".to_string())]
                    .into_iter()
                    .collect(),
            },
            ..Default::default()
        };

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
        assert!(result.unwrap_err()[0]
            .to_string()
            .contains("must be in provider:model format"));
    }

    #[test]
    fn test_config_validation_invalid_routing() {
        let config = Config {
            routing: RoutingConfig {
                small_edits: "invalid".to_string(),
                ..Default::default()
            },
            ..Default::default()
        };

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
    }

    #[test]
    fn test_config_validation_invalid_permission_profile() {
        let config = Config {
            safety: SafetyConfig {
                permission_profile: "invalid-profile".to_string(),
                ..Default::default()
            },
            ..Default::default()
        };

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
    }

    #[test]
    fn test_config_validation_invalid_log_level() {
        let config = Config {
            logging: LoggingConfig {
                level: "verbose".to_string(),
                ..Default::default()
            },
            ..Default::default()
        };

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
    }

    #[test]
    fn test_config_validation_valid_provider_type() {
        let config = Config {
            providers: [(
                "test".to_string(),
                ProviderConfig {
                    r#type: "openai".to_string(),
                    ..Default::default()
                },
            )]
            .into_iter()
            .collect(),
            ..Default::default()
        };

        assert!(ConfigValidator::validate(&config).is_ok());
    }

    #[test]
    fn test_config_validation_invalid_provider_type() {
        let config = Config {
            providers: [(
                "test".to_string(),
                ProviderConfig {
                    r#type: "invalid-type".to_string(),
                    ..Default::default()
                },
            )]
            .into_iter()
            .collect(),
            ..Default::default()
        };

        let result = ConfigValidator::validate(&config);
        assert!(result.is_err());
    }

    #[test]
    fn test_config_merge() {
        let mut base = Config::default();
        base.model.default = "gemini:gemini-3-pro".to_string();

        let override_config = Config {
            model: ModelConfig {
                default: "anthropic:claude-sonnet".to_string(),
                aliases: HashMap::new(),
            },
            providers: HashMap::new(),
            routing: RoutingConfig::default(),
            profiles: HashMap::new(),
            mcp: McpConfig::default(),
            safety: SafetyConfig::default(),
            logging: LoggingConfig::default(),
        };

        let merged = Config::merge(base, override_config);
        assert_eq!(merged.model.default, "anthropic:claude-sonnet");
    }

    #[test]
    fn test_env_override() {
        env::set_var("CHATBOT_MODEL", "anthropic:claude-sonnet");
        let config = Config::load().unwrap();
        assert_eq!(config.model.default, "anthropic:claude-sonnet");
        env::remove_var("CHATBOT_MODEL");
    }

    #[test]
    fn test_provider_env_override() {
        env::set_var("CHATBOT_PROVIDER_OPENAI_API_KEY", "sk-test123");
        let config = Config::load().unwrap();
        assert!(config.providers.contains_key("openai"));
        env::remove_var("CHATBOT_PROVIDER_OPENAI_API_KEY");
    }

    #[test]
    fn test_config_precedence() {
        // Env var should override
        env::set_var("CHATBOT_LOG_LEVEL", "debug");
        let config = Config::load().unwrap();
        assert_eq!(config.logging.level, "debug");
        env::remove_var("CHATBOT_LOG_LEVEL");
    }

    #[test]
    fn test_apply_minimax_preset() {
        let mut config = Config::default();
        config.apply_minimax_preset();

        assert_eq!(config.model.default, "minimax:MiniMax-M3.1-Flash");
        assert_eq!(
            config.model.aliases.get("minimax").map(String::as_str),
            Some("minimax:MiniMax-M3.1-Flash")
        );

        let provider = config.providers.get("minimax").unwrap();
        assert_eq!(provider.r#type, "anthropic");
        assert_eq!(provider.base_url.as_deref(), Some(MINIMAX_BASE_URL));
        assert_eq!(provider.env_key.as_deref(), Some(MINIMAX_ENV_KEY));
    }

    #[test]
    fn test_apply_openrouter_preset() {
        let mut config = Config::default();
        config.apply_openrouter_preset();

        let provider = config.providers.get("openrouter").unwrap();
        assert_eq!(provider.r#type, "openrouter");
        assert_eq!(provider.base_url, None);
        assert_eq!(provider.env_key.as_deref(), Some(OPENROUTER_ENV_KEY));
        assert_eq!(provider.api_key, None);
        assert_eq!(provider.auth, None);
    }

    #[test]
    fn test_apply_packet_preset() {
        let mut config = Config::default();
        config.apply_packet_preset();

        let provider = config.providers.get("packet").unwrap();
        assert_eq!(provider.r#type, "openai");
        assert_eq!(provider.base_url.as_deref(), Some(PACKET_BASE_URL));
        assert_eq!(provider.env_key.as_deref(), Some(PACKET_ENV_KEY));
        assert_eq!(provider.api_key, None);
        assert_eq!(provider.auth, None);
    }

    #[test]
    fn test_load_with_overrides_includes_packet_builtin() {
        // Without a built-in preset `packet:<model>` fails with
        // `ProviderNotConfigured`, so the preset must always be present.
        let config = Config::load_with_overrides().unwrap();
        assert!(
            config.providers.contains_key("packet"),
            "built-in packet preset should be present"
        );
    }

    #[test]
    fn test_load_with_overrides_includes_openrouter_builtin() {
        // When no external config exists, the built-in openrouter preset
        // should still be present so `openrouter:<model>` works out of the box.
        let config = Config::load_with_overrides().unwrap();
        assert!(
            config.providers.contains_key("openrouter"),
            "built-in openrouter preset should be present"
        );
    }
}
