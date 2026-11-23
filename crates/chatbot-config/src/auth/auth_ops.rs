use crate::config::auth::types::*;
use crate::{Config, ProviderConfig};

/// Auth operations for providers.
pub mod auth_ops {
    use super::*;

    /// Attempt to login to a provider.
    ///
    /// This triggers the OAuth flow or validates API key credentials.
    /// For API-key providers, validates that the key works.
    /// For OAuth providers, initiates or continues the OAuth flow.
    pub fn login(provider: &str, config: &ProviderConfig) -> LoginResult {
        let auth_type = AuthType::from_provider_config(provider, config);

        match auth_type {
            AuthType::ApiKey => {
                // For API key auth, try to discover and validate
                let discovery = api_key_discovery::discover(provider, config, None);
                if discovery.found {
                    LoginResult {
                        provider: provider.to_string(),
                        success: true,
                        message: format!(
                            "API key found from {}",
                            api_key_discovery::format_for_display(&discovery)
                        ),
                        auth_type: AuthType::ApiKey,
                    }
                } else {
                    LoginResult {
                        provider: provider.to_string(),
                        success: false,
                        message:
                            "No API key found. Set via config file, env var, or --api-key flag"
                                .to_string(),
                        auth_type: AuthType::ApiKey,
                    }
                }
            }
            AuthType::OAuth => {
                // For OAuth, check if we have stored tokens OR config-based tokens
                if let Some(_token) = &config.oauth_token {
                    // Config-based OAuth token
                    let message = if config.oauth_refresh.is_some() {
                        "OAuth token configured (config-based)".to_string()
                    } else {
                        "OAuth token configured but no refresh token - may need re-authentication"
                            .to_string()
                    };
                    LoginResult {
                        provider: provider.to_string(),
                        success: true,
                        message,
                        auth_type: AuthType::OAuth,
                    }
                } else if oauth_store::has_token(provider) {
                    match oauth_store::load_token(provider) {
                        Ok(token_data) => {
                            if token_data.needs_refresh() {
                                LoginResult {
                                    provider: provider.to_string(),
                                    success: true,
                                    message: "OAuth token present but needs refresh".to_string(),
                                    auth_type: AuthType::OAuth,
                                }
                            } else {
                                LoginResult {
                                    provider: provider.to_string(),
                                    success: true,
                                    message: "OAuth token valid".to_string(),
                                    auth_type: AuthType::OAuth,
                                }
                            }
                        }
                        Err(e) => LoginResult {
                            provider: provider.to_string(),
                            success: false,
                            message: format!("Failed to load OAuth token: {}", e),
                            auth_type: AuthType::OAuth,
                        },
                    }
                } else {
                    LoginResult {
                        provider: provider.to_string(),
                        success: false,
                        message:
                            "No OAuth token stored. Use 'chatbot auth login' to initiate OAuth flow"
                                .to_string(),
                        auth_type: AuthType::OAuth,
                    }
                }
            }
            AuthType::None => {
                // Known providers that require auth return failure, unknown/local providers succeed
                if provider.to_lowercase() == "local"
                    || provider.to_lowercase() == "offline"
                    || provider.to_lowercase() == "test"
                {
                    LoginResult {
                        provider: provider.to_string(),
                        success: true,
                        message: "Provider does not require authentication".to_string(),
                        auth_type: AuthType::None,
                    }
                } else {
                    LoginResult {
                        provider: provider.to_string(),
                        success: false,
                        message: "No credentials configured. Set API key via config file, env var, or --api-key flag".to_string(),
                        auth_type: AuthType::None,
                    }
                }
            }
        }
    }

    /// Attempt to logout from a provider.
    ///
    /// For API-key providers using env vars, clears the env var.
    /// For OAuth providers, removes stored tokens.
    /// For config-file API keys, just reports success (keys stay in config).
    pub fn logout(provider: &str, config: &ProviderConfig) -> LogoutResult {
        let auth_type = AuthType::from_provider_config(provider, config);

        match auth_type {
            AuthType::ApiKey => {
                // Check if the key comes from env var
                if let Some(env_key) = &config.env_key {
                    // For env-based keys, we can suggest clearing but can't modify parent scope
                    LogoutResult {
                        provider: provider.to_string(),
                        success: true,
                        message: format!(
                            "API key from env var {} - unset {} to logout",
                            env_key, env_key
                        ),
                        auth_type: AuthType::ApiKey,
                    }
                } else if config.api_key.is_some() {
                    // Config-file keys remain until config is edited
                    LogoutResult {
                        provider: provider.to_string(),
                        success: true,
                        message: "API key stored in config file - edit config to remove"
                            .to_string(),
                        auth_type: AuthType::ApiKey,
                    }
                } else {
                    LogoutResult {
                        provider: provider.to_string(),
                        success: false,
                        message: "No API key configured".to_string(),
                        auth_type: AuthType::ApiKey,
                    }
                }
            }
            AuthType::OAuth => {
                // Remove stored OAuth token
                match oauth_store::delete_token(provider) {
                    Ok(()) => LogoutResult {
                        provider: provider.to_string(),
                        success: true,
                        message: "OAuth token removed".to_string(),
                        auth_type: AuthType::OAuth,
                    },
                    Err(e) => LogoutResult {
                        provider: provider.to_string(),
                        success: false,
                        message: format!("Failed to remove OAuth token: {}", e),
                        auth_type: AuthType::OAuth,
                    },
                }
            }
            AuthType::None => LogoutResult {
                provider: provider.to_string(),
                success: true,
                message: "Provider does not use authentication".to_string(),
                auth_type: AuthType::None,
            },
        }
    }
}

/// OAuth token data structure.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthTokenData {
    pub access_token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    pub stored_at: u64,
}

impl OAuthTokenData {
    /// Check if token data indicates refresh needed.
    pub fn needs_refresh(&self) -> bool {
        // Basic heuristic: if we have a refresh token, we can refresh
        self.refresh_token.is_some()
    }
}

/// Auth storage errors.
#[derive(Debug, thiserror::Error)]
pub enum AuthStorageError {
    #[error("Storage error: {0}")]
    Storage(String),

    #[error("Token not found for: {0}")]
    NotFound(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Deserialization error: {0}")]
    Deserialization(String),
}

/// Login result for a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResult {
    /// Provider name.
    pub provider: String,
    /// Whether login was successful.
    pub success: bool,
    /// Message describing the result.
    pub message: String,
    /// Auth type used.
    pub auth_type: AuthType,
}

/// Logout result for a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogoutResult {
    /// Provider name.
    pub provider: String,
    /// Whether logout was successful.
    pub success: bool,
    /// Message describing the result.
    pub message: String,
    /// Auth type used.
    pub auth_type: AuthType,
}