use super::schema::*;
use std::path::PathBuf;

/// Profile resolution errors.
#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    #[error("Profile '{0}' not found")]
    NotFound(String),
    #[error("Profile validation failed: {0}")]
    Validation(String),
}

/// CLI override structure for explicit flag overlays.
#[derive(Debug, Clone, Default)]
pub struct CliOverrides {
    pub model: Option<String>,
    pub provider: Option<String>,
    pub permission_profile: Option<String>,
    pub log_level: Option<String>,
    pub api_key: Option<String>,
}

impl CliOverrides {
    /// Create CLI overrides from parsed command-line arguments.
    pub fn from_args(args: &crate::CliArgs) -> Self {
        Self {
            model: args.model.clone(),
            provider: args.provider.clone(),
            permission_profile: args.permission_profile.clone(),
            log_level: args.log_level.clone(),
            api_key: args.api_key.clone(),
        }
    }

    /// Apply CLI overrides to a configuration.
    pub fn apply_to(&self, mut config: Config) -> Config {
        if let Some(model) = &self.model {
            config.model.default = model.clone();
        }

        if let Some(provider) = &self.provider {
            // Update provider config if specified
            if !config.providers.contains_key(provider) {
                config
                    .providers
                    .insert(provider.clone(), ProviderConfig::default());
            }
        }

        if let Some(permission_profile) = &self.permission_profile {
            config.safety.permission_profile = permission_profile.clone();
        }

        if let Some(log_level) = &self.log_level {
            config.logging.level = log_level.clone();
        }

        config
    }

    /// Check if any overrides are set.
    pub fn has_overrides(&self) -> bool {
        self.model.is_some()
            || self.provider.is_some()
            || self.permission_profile.is_some()
            || self.log_level.is_some()
            || self.api_key.is_some()
    }
}

/// CLI arguments placeholder (to be replaced with actual clap structs).
#[derive(Default)]
pub struct CliArgs {
    pub model: Option<String>,
    pub provider: Option<String>,
    pub permission_profile: Option<String>,
    pub log_level: Option<String>,
    pub api_key: Option<String>,
}

/// Secret redaction utilities for config output.
pub mod redaction {
    use serde_json::Value;

    /// Redact sensitive values from a string.
    pub fn redact_string(s: &str) -> String {
        // Pattern for API keys, tokens, and similar secrets
        let patterns = [
            (r"sk-[-A-Za-z0-9_]{20,}", "sk-***REDACTED***"),
            (r"sk-ant-[-A-Za-z0-9_]{20,}", "sk-ant-***REDACTED***"),
            (r"nvapi-[-A-Za-z0-9_]{20,}", "nvapi-***REDACTED***"),
            (r"Bearer [-A-Za-z0-9_.-]{20,}", "Bearer ***REDACTED***"),
            (r"token[-_]?[-A-Za-z0-9_]{20,}", "token_***REDACTED***"),
        ];

        let mut result = s.to_string();
        for (pattern, replacement) in &patterns {
            if let Ok(re) = regex::Regex::new(pattern) {
                result = re.replace_all(&result, *replacement).to_string();
            }
        }
        result
    }

    /// Redact secrets from a JSON value recursively.
    pub fn redact_json(value: &Value) -> Value {
        match value {
            Value::Object(map) => {
                let mut new_map = serde_json::Map::new();
                for (k, v) in map {
                    let key = k.to_lowercase();
                    if key.contains("key")
                        || key.contains("token")
                        || key.contains("secret")
                        || key.contains("password")
                        || key.contains("auth")
                    {
                        new_map.insert(k.clone(), Value::String("***REDACTED***".to_string()));
                    } else {
                        new_map.insert(k.clone(), redact_json(v));
                    }
                }
                Value::Object(new_map)
            }
            Value::Array(arr) => Value::Array(arr.iter().map(redact_json).collect()),
            Value::String(s) => Value::String(redact_string(s)),
            other => other.clone(),
        }
    }
}

/// Redact secrets from a config for display.
pub fn redact_config(config: &crate::Config) -> crate::Config {
    let json = serde_json::to_value(config).unwrap_or_default();
    let redacted = redaction::redact_json(&json);
    serde_json::from_value(redacted).unwrap_or_else(|_| config.clone())
}

impl Config {
    /// Resolve a named profile and return a merged configuration.
    ///
    /// The profile values override the base config values.
    pub fn resolve_profile(&self, profile_name: &str) -> Result<Config, ProfileError> {
        let profile = self
            .profiles
            .get(profile_name)
            .ok_or_else(|| ProfileError::NotFound(profile_name.to_string()))?;

        let mut resolved = self.clone();

        if let Some(model) = &profile.model {
            resolved.model.default = model.clone();
        }

        if let Some(permission_profile) = &profile.permission_profile {
            resolved.safety.permission_profile = permission_profile.clone();
        }

        if let Some(provider) = &profile.provider {
            // Update default model to use specified provider
            if !resolved.model.default.contains(':') {
                resolved.model.default = format!("{}:{}", provider, resolved.model.default);
            }
        }

        Ok(resolved)
    }

    /// Check if a profile exists.
    pub fn has_profile(&self, profile_name: &str) -> bool {
        self.profiles.contains_key(profile_name)
    }

    /// List all available profile names.
    pub fn list_profiles(&self) -> Vec<String> {
        self.profiles.keys().cloned().collect()
    }
}

/// Configuration errors.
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

/// Configuration validator.
pub struct ConfigValidator;

impl ConfigValidator {
    /// Validate a configuration.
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

    /// Validate and log warnings for any errors.
    pub fn validate_or_log(config: &Config) {
        if let Err(errors) = Self::validate(config) {
            for error in errors {
                eprintln!("Config warning: {}", error);
            }
        }
    }
}
