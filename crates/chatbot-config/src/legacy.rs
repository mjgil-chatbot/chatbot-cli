//! Legacy configuration import helpers.
//!
//! Translates configs from `~/.rust-chatbot/config.toml`, repo-local configs,
//! and provider-specific sidecars into the unified config schema.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::{Config, ProfileConfig, ProviderConfig};

/// Legacy config format from `~/.rust-chatbot/config.toml`.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, Default)]
pub struct LegacyConfig {
    #[serde(default)]
    pub model: Option<LegacyModelConfig>,

    #[serde(default)]
    pub providers: HashMap<String, LegacyProviderConfig>,

    #[serde(default)]
    pub profiles: HashMap<String, LegacyProfileConfig>,

    #[serde(default)]
    pub safety: Option<LegacySafetyConfig>,

    #[serde(default)]
    pub logging: Option<LegacyLoggingConfig>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, Default)]
pub struct LegacyModelConfig {
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub aliases: HashMap<String, String>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, Default)]
pub struct LegacyProviderConfig {
    #[serde(default)]
    pub provider_type: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub api_secret: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, Default)]
pub struct LegacyProfileConfig {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub permission_profile: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, Default)]
pub struct LegacySafetyConfig {
    #[serde(default)]
    pub permission_profile: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, Default)]
pub struct LegacyLoggingConfig {
    #[serde(default)]
    pub level: Option<String>,
}

/// Import errors.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("Failed to read file {0}: {1}")]
    Read(PathBuf, String),

    #[error("Failed to parse config {0}: {1}")]
    Parse(PathBuf, String),

    #[error("Unsupported config version: {0}")]
    UnsupportedVersion(String),
}

/// Import result with statistics.
#[derive(Debug, Clone)]
pub struct ImportResult {
    /// Whether import was successful.
    pub success: bool,
    /// Number of providers imported.
    pub providers_imported: usize,
    /// Number of profiles imported.
    pub profiles_imported: usize,
    /// Number of aliases imported.
    pub aliases_imported: usize,
    /// Warning messages.
    pub warnings: Vec<String>,
}

impl LegacyConfig {
    /// Load a legacy config file.
    pub fn load(path: &Path) -> Result<Self, ImportError> {
        let content = fs::read_to_string(path)
            .map_err(|e| ImportError::Read(path.to_path_buf(), e.to_string()))?;

        // Try TOML first
        if let Ok(config) = toml::from_str::<LegacyConfig>(&content) {
            return Ok(config);
        }

        // Try JSON
        if let Ok(config) = serde_json::from_str::<LegacyConfig>(&content) {
            return Ok(config);
        }

        Err(ImportError::Parse(
            path.to_path_buf(),
            "Could not parse as TOML or JSON".to_string(),
        ))
    }
}

impl LegacyConfig {
    /// Convert a legacy config into the unified config schema.
    pub fn into_unified(self) -> (Config, Vec<String>) {
        let mut warnings = Vec::new();
        let mut config = Config::default();

        // Migrate model config
        if let Some(legacy_model) = self.model {
            if let Some(default) = legacy_model.default {
                if !default.is_empty() {
                    // Handle legacy "gpt-5.5" format -> "openai:gpt-5.5"
                    if !default.contains(':') {
                        config.model.default = format!("openai:{}", default);
                    } else {
                        config.model.default = default;
                    }
                }
            }
            config.model.aliases = legacy_model.aliases;
            config.model.aliases.retain(|_, v| v.contains(':'));
            if !config.model.aliases.is_empty() {
                warnings.push(format!(
                    "Imported {} model alias(es)",
                    config.model.aliases.len()
                ));
            }
        }

        // Migrate providers
        for (name, legacy_provider) in self.providers {
            let mut provider = ProviderConfig::default();

            if let Some(provider_type) = legacy_provider.provider_type {
                provider.r#type = provider_type;
            }

            if let Some(base_url) = legacy_provider.base_url {
                provider.base_url = Some(base_url);
            }

            if let Some(api_key) = legacy_provider.api_key {
                provider.api_key = Some(api_key);
            }

            config.providers.insert(name.clone(), provider);
        }

        if !config.providers.is_empty() {
            warnings.push(format!("Imported {} provider(s)", config.providers.len()));
        }

        // Migrate profiles
        for (name, legacy_profile) in self.profiles {
            let profile = ProfileConfig {
                model: legacy_profile.model,
                permission_profile: legacy_profile.permission_profile,
                provider: legacy_profile.provider,
            };
            config.profiles.insert(name, profile);
        }

        if !config.profiles.is_empty() {
            warnings.push(format!("Imported {} profile(s)", config.profiles.len()));
        }

        // Migrate safety config
        if let Some(legacy_safety) = self.safety {
            if let Some(pp) = legacy_safety.permission_profile {
                if !pp.is_empty() {
                    config.safety.permission_profile = pp;
                }
            }
        }

        // Migrate logging config
        if let Some(legacy_logging) = self.logging {
            if let Some(level) = legacy_logging.level {
                if !level.is_empty() {
                    config.logging.level = level;
                }
            }
        }

        let _providers_imported = config.providers.len();
        let _profiles_imported = config.profiles.len();
        let _aliases_imported = config.model.aliases.len();

        (config, warnings)
    }
}

/// Import config from a legacy path.
pub fn import_from_path(path: &Path) -> Result<(Config, ImportResult), ImportError> {
    let legacy = LegacyConfig::load(path)?;
    let (mut config, warnings) = legacy.into_unified();

    let result = ImportResult {
        success: true,
        providers_imported: config.providers.len(),
        profiles_imported: config.profiles.len(),
        aliases_imported: config.model.aliases.len(),
        warnings: warnings.clone(),
    };

    // Add import path as comment in config
    if let Some(parent) = path.parent() {
        config.logging.file = Some(format!("Imported from {:?}", parent));
    }

    Ok((config, result))
}

/// Find and import all legacy configs from standard locations.
pub fn find_and_import_legacy() -> Vec<(PathBuf, ImportResult)> {
    let mut results = Vec::new();

    // Check ~/.rust-chatbot/config.toml
    if let Some(proj_dirs) = directories::ProjectDirs::from("com", "rust-chatbot", "rust-chatbot") {
        let legacy_path = proj_dirs.config_dir().join("config.toml");
        if legacy_path.exists() {
            if let Ok((config, result)) = import_from_path(&legacy_path) {
                results.push((legacy_path, result));
                let _ = config; // Would be merged with main config
            }
        }
    }

    // Check .rust-chatbot in current directory
    let local_legacy = std::env::current_dir()
        .ok()
        .map(|p| p.join(".rust-chatbot").join("config.toml"))
        .filter(|p| p.exists());

    if let Some(local_path) = local_legacy {
        if let Ok((config, result)) = import_from_path(&local_path) {
            results.push((local_path, result));
            let _ = config;
        }
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_legacy_config_toml_parse() {
        let toml_content = r#"
[model]
default = "gpt-5.5"
aliases = { gpt = "openai:gpt-5.5" }

[providers.openai]
provider_type = "openai"
api_key = "sk-test123"

[profiles.test]
model = "gpt-4"
permission_profile = "read-only"
"#;
        let legacy: LegacyConfig = toml::from_str(toml_content).unwrap();
        assert!(legacy.model.is_some());
        assert_eq!(legacy.providers.len(), 1);
    }

    #[test]
    fn test_legacy_config_into_unified() {
        let legacy = LegacyConfig {
            model: Some(LegacyModelConfig {
                default: Some("gpt-5.5".to_string()),
                aliases: HashMap::new(),
            }),
            providers: [(
                "openai".to_string(),
                LegacyProviderConfig {
                    provider_type: Some("openai".to_string()),
                    api_key: Some("sk-test".to_string()),
                    ..Default::default()
                },
            )]
            .into_iter()
            .collect(),
            ..Default::default()
        };

        let (config, warnings) = legacy.into_unified();
        assert_eq!(config.model.default, "openai:gpt-5.5");
        assert!(config.providers.contains_key("openai"));
        assert!(!warnings.is_empty());
    }

    #[test]
    fn test_legacy_config_model_alias_conversion() {
        let legacy = LegacyConfig {
            model: Some(LegacyModelConfig {
                default: Some("claude-3".to_string()),
                aliases: [
                    (
                        "sonnet".to_string(),
                        "anthropic:claude-sonnet-4".to_string(),
                    ),
                    ("invalid".to_string(), "no-colon-here".to_string()),
                ]
                .into_iter()
                .collect(),
            }),
            ..Default::default()
        };

        let (config, _) = legacy.into_unified();
        // Invalid alias should be filtered out
        assert_eq!(config.model.aliases.len(), 1);
        assert!(config.model.aliases.contains_key("sonnet"));
        assert!(!config.model.aliases.contains_key("invalid"));
    }

    #[test]
    fn test_legacy_safety_import() {
        let legacy = LegacyConfig {
            safety: Some(LegacySafetyConfig {
                permission_profile: Some("full-access".to_string()),
            }),
            ..Default::default()
        };

        let (config, _) = legacy.into_unified();
        assert_eq!(config.safety.permission_profile, "full-access");
    }

    #[test]
    fn test_legacy_logging_import() {
        let legacy = LegacyConfig {
            logging: Some(LegacyLoggingConfig {
                level: Some("debug".to_string()),
            }),
            ..Default::default()
        };

        let (config, _) = legacy.into_unified();
        assert_eq!(config.logging.level, "debug");
    }
}
