use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

use crate::{Config, ProviderConfig};

/// Auth status for a provider.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum AuthStatus {
    /// No credentials configured.
    Unconfigured,
    /// API key configured.
    ApiKey(AuthSource),
    /// OAuth token configured.
    OAuth(OAuthStatus),
    /// Invalid or expired credentials.
    Invalid(String),
}

/// Source of authentication credentials.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum AuthSource {
    /// From environment variable.
    Environment(String),
    /// From config file.
    ConfigFile,
    /// From keychain or secure storage.
    Keychain,
    /// CLI-provided.
    CliArg,
}

/// OAuth token status.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum OAuthStatus {
    /// Token is valid.
    Valid,
    /// Token needs refresh.
    NeedsRefresh,
    /// Token is expired.
    Expired,
}

/// Detailed auth status report for a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderAuthStatus {
    /// Provider name.
    pub provider: String,
    /// Auth type used by this provider.
    pub auth_type: AuthType,
    /// Current auth status.
    pub status: AuthStatus,
    /// Whether the provider supports OAuth.
    pub supports_oauth: bool,
    /// Human-readable description of the credential source.
    pub credential_source: Option<String>,
}

/// Type of authentication.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum AuthType {
    /// API key authentication.
    ApiKey,
    /// OAuth authentication.
    OAuth,
    /// No auth required (e.g., local models).
    None,
}

impl AuthType {
    /// Detect auth type from provider config.
    pub fn from_provider_config(provider: &str, config: &ProviderConfig) -> Self {
        // Check if provider type indicates OAuth
        let provider_lower = provider.to_lowercase();
        if provider_lower.contains("openrouter")
            || provider_lower.contains("openai")
            || provider_lower.contains("anthropic")
        {
            // These providers can use OAuth
            if config.oauth_token.is_some() {
                return AuthType::OAuth;
            }
        }

        // Check for API key
        if config.api_key.is_some() || config.env_key.is_some() {
            return AuthType::ApiKey;
        }

        // Check env for API key
        let env_key_pattern = format!("CHATBOT_PROVIDER_{}_API_KEY", provider.to_uppercase());
        if env::var(env_key_pattern).is_ok() {
            return AuthType::ApiKey;
        }

        // Check standard env vars
        let standard_envs = [
            format!("{}_API_KEY", provider.to_uppercase()),
            format!("{}_APIKEY", provider.to_uppercase()),
            format!("CHATBOT_{}_API_KEY", provider.to_uppercase()),
        ];
        for env_name in standard_envs {
            if env::var(&env_name).is_ok() {
                return AuthType::ApiKey;
            }
        }

        AuthType::None
    }
}

/// Global auth status report for all configured providers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthStatusReport {
    /// Per-provider auth status.
    pub providers: Vec<ProviderAuthStatus>,
    /// Whether all providers are authenticated.
    pub all_authenticated: bool,
    /// Providers with issues.
    pub issues: Vec<String>,
}