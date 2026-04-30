use super::schema::*;
use super::validation::*;
use directories::ProjectDirs;
use std::env;
use std::fs;
use std::path::PathBuf;

impl Config {
    /// Load configuration with layered loading (global, project, env).
    pub fn load() -> Result<Self, ConfigError> {
        Self::load_with_overrides()
    }

    /// Save configuration to global config path.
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

    /// Save configuration to project config path.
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

    /// Apply MiniMax preset configuration.
    pub fn apply_minimax_preset(&mut self) {
        self.providers.insert(
            MINIMAX_PROVIDER_NAME.to_string(),
            ProviderConfig {
                r#type: MINIMAX_PROVIDER_TYPE.to_string(),
                base_url: Some(MINIMAX_BASE_URL.to_string()),
                env_key: Some(MINIMAX_ENV_KEY.to_string()),
                api_key: None,
                auth: Some("x-api-key".to_string()),
                oauth_token: None,
                oauth_refresh: None,
            },
        );
        self.model.default = format!("{}:{}", MINIMAX_PROVIDER_NAME, MINIMAX_DEFAULT_MODEL);
        self.model.aliases.insert(
            MINIMAX_PROVIDER_NAME.to_string(),
            self.model.default.clone(),
        );
    }

    fn load_with_overrides() -> Result<Self, ConfigError> {
        let mut config = Config::default();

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

    /// Get the global config path.
    pub fn global_config_path() -> Option<PathBuf> {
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

        // CHATBOT_PROVIDER_*_API_KEY style overrides
        for (key, _value) in env::vars() {
            if key.starts_with("CHATBOT_PROVIDER_") && key.ends_with("_API_KEY") {
                let provider = key
                    .strip_prefix("CHATBOT_PROVIDER_")
                    .unwrap()
                    .strip_suffix("_API_KEY")
                    .unwrap()
                    .to_lowercase();

                if let Some(provider_config) = config.providers.get_mut(&provider) {
                    provider_config.env_key = Some(key);
                } else {
                    config.providers.insert(
                        provider,
                        ProviderConfig {
                            env_key: Some(key),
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
