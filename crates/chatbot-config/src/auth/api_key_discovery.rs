use crate::config::auth::types::*;
use crate::{Config, ProviderConfig};

/// API key discovery helpers.
pub mod api_key_discovery {
    use super::*;

    /// Discovery result with source tracking.
    #[derive(Debug, Clone)]
    pub struct DiscoveryResult {
        /// The discovered API key (redacted in display).
        pub key: Option<String>,
        /// Source of the key.
        pub source: AuthSource,
        /// Whether the key was found.
        pub found: bool,
    }

    /// Discover API key for a provider following standard precedence:
    /// 1. CLI argument (highest priority)
    /// 2. Environment variable
    /// 3. Config file
    pub fn discover(
        provider: &str,
        config: &ProviderConfig,
        cli_key: Option<&str>,
    ) -> DiscoveryResult {
        // 1. CLI arg takes highest priority
        if let Some(key) = cli_key {
            return DiscoveryResult {
                key: Some(key.to_string()),
                source: AuthSource::CliArg,
                found: true,
            };
        }

        // 2. Check config.api_key
        if let Some(key) = &config.api_key {
            return DiscoveryResult {
                key: Some(key.clone()),
                source: AuthSource::ConfigFile,
                found: true,
            };
        }

        // 3. Check config.env_key
        if let Some(env_var) = &config.env_key {
            if let Ok(key) = env::var(env_var) {
                return DiscoveryResult {
                    key: Some(key),
                    source: AuthSource::Environment(env_var.clone()),
                    found: true,
                };
            }
        }

        // 4. Check CHATBOT_PROVIDER_<name>_API_KEY
        let chatbot_env = format!("CHATBOT_PROVIDER_{}_API_KEY", provider.to_uppercase());
        if let Ok(key) = env::var(&chatbot_env) {
            return DiscoveryResult {
                key: Some(key),
                source: AuthSource::Environment(chatbot_env),
                found: true,
            };
        }

        // 5. Check standard provider env vars
        let standard_envs = Config::standard_api_key_env_vars(provider);
        for env_var in standard_envs {
            if let Ok(key) = env::var(&env_var) {
                return DiscoveryResult {
                    key: Some(key),
                    source: AuthSource::Environment(env_var),
                    found: true,
                };
            }
        }

        DiscoveryResult {
            key: None,
            source: AuthSource::Environment("".to_string()),
            found: false,
        }
    }

    /// Format discovery result for display (with redaction).
    pub fn format_for_display(result: &DiscoveryResult) -> String {
        if !result.found {
            return "Not found".to_string();
        }

        let source_str = match &result.source {
            AuthSource::Environment(env_var) => {
                if env_var.is_empty() {
                    "env (unset)".to_string()
                } else {
                    format!("env:{}", env_var)
                }
            }
            AuthSource::ConfigFile => "config".to_string(),
            AuthSource::Keychain => "keychain".to_string(),
            AuthSource::CliArg => "cli".to_string(),
        };

        if let Some(key) = &result.key {
            // Redact for display
            let redacted = if key.len() > 8 {
                format!("{}...{}", &key[..4], &key[key.len() - 4..])
            } else {
                "***".to_string()
            };
            format!("{} ({})", redacted, source_str)
        } else {
            format!("Not found ({})", source_str)
        }
    }
}