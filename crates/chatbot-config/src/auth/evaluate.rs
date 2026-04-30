use crate::config::auth::types::*;
use crate::{Config, ProviderConfig};

impl Config {
    /// Get auth status for all configured providers.
    pub fn auth_status(&self) -> AuthStatusReport {
        let mut providers = Vec::new();
        let mut all_authenticated = true;
        let mut issues = Vec::new();

        for (name, config) in &self.providers {
            let auth_type = AuthType::from_provider_config(name, config);
            let (status, credential_source, supports_oauth) =
                Self::evaluate_auth_status(name, config, &auth_type);

            // Check if this provider is properly authenticated
            let is_authenticated = match &status {
                AuthStatus::ApiKey(_) => true,
                AuthStatus::OAuth(OAuthStatus::Valid) => true,
                AuthStatus::OAuth(OAuthStatus::NeedsRefresh) => false,
                AuthStatus::OAuth(OAuthStatus::Expired) => false,
                AuthStatus::Invalid(_) => false,
                AuthStatus::Unconfigured => false,
            };

            if !is_authenticated {
                all_authenticated = false;
                if let AuthStatus::Invalid(msg) = &status {
                    issues.push(format!("{}: {}", name, msg));
                } else if matches!(status, AuthStatus::Unconfigured) {
                    issues.push(format!("{}: no credentials configured", name));
                } else if let AuthStatus::OAuth(OAuthStatus::NeedsRefresh) = &status {
                    issues.push(format!("{}: OAuth token needs refresh", name));
                } else if let AuthStatus::OAuth(OAuthStatus::Expired) = &status {
                    issues.push(format!("{}: OAuth token expired", name));
                }
            }

            providers.push(ProviderAuthStatus {
                provider: name.clone(),
                auth_type,
                status,
                supports_oauth,
                credential_source,
            });
        }

        AuthStatusReport {
            providers,
            all_authenticated,
            issues,
        }
    }

    fn evaluate_auth_status(
        provider: &str,
        config: &ProviderConfig,
        auth_type: &AuthType,
    ) -> (AuthStatus, Option<String>, bool) {
        let supports_oauth = Self::provider_supports_oauth(provider);

        match auth_type {
            AuthType::ApiKey => {
                let (source, key_present) = Self::discover_api_key(provider, config);
                if key_present {
                    (
                        AuthStatus::ApiKey(source.clone()),
                        Some(Self::source_description(&source)),
                        supports_oauth,
                    )
                } else {
                    (
                        AuthStatus::Unconfigured,
                        Some("API key not found".to_string()),
                        supports_oauth,
                    )
                }
            }
            AuthType::OAuth => {
                if let Some(token) = &config.oauth_token {
                    if let Some(refresh) = &config.oauth_refresh {
                        // Check if token might be expired (basic heuristic)
                        if token.len() > 10 && !refresh.is_empty() {
                            (
                                AuthStatus::OAuth(OAuthStatus::Valid),
                                Some("OAuth token configured".to_string()),
                                supports_oauth,
                            )
                        } else {
                            (
                                AuthStatus::OAuth(OAuthStatus::NeedsRefresh),
                                Some("OAuth token needs refresh".to_string()),
                                supports_oauth,
                            )
                        }
                    } else {
                        (
                            AuthStatus::OAuth(OAuthStatus::NeedsRefresh),
                            Some("No refresh token configured".to_string()),
                            supports_oauth,
                        )
                    }
                } else {
                    (
                        AuthStatus::Unconfigured,
                        Some("OAuth not configured".to_string()),
                        supports_oauth,
                    )
                }
            }
            AuthType::None => (
                AuthStatus::Unconfigured,
                Some("Provider does not require authentication".to_string()),
                false,
            ),
        }
    }

    fn provider_supports_oauth(provider: &str) -> bool {
        let p = provider.to_lowercase();
        matches!(p.as_str(), "openrouter" | "openai" | "anthropic" | "azure")
    }

    fn discover_api_key(provider: &str, config: &ProviderConfig) -> (AuthSource, bool) {
        // 1. Check config.api_key
        if config.api_key.is_some() {
            return (AuthSource::ConfigFile, true);
        }

        // 2. Check config.env_key
        if let Some(env_var) = &config.env_key {
            if env::var(env_var).is_ok() {
                return (AuthSource::Environment(env_var.clone()), true);
            }
        }

        // 3. Check CHATBOT_PROVIDER_<name>_API_KEY
        let chatbot_env = format!("CHATBOT_PROVIDER_{}_API_KEY", provider.to_uppercase());
        if env::var(&chatbot_env).is_ok() {
            return (AuthSource::Environment(chatbot_env), true);
        }

        // 4. Check standard provider env vars
        let standard_envs = Self::standard_api_key_env_vars(provider);
        for env_var in standard_envs {
            if env::var(&env_var).is_ok() {
                return (AuthSource::Environment(env_var), true);
            }
        }

        // 5. Check CLI arg (indicated by env_key being set but value not in env)
        if config.env_key.is_some() {
            return (AuthSource::CliArg, false);
        }

        (AuthSource::Environment("".to_string()), false)
    }

    fn standard_api_key_env_vars(provider: &str) -> Vec<String> {
        let p = provider.to_lowercase();
        let mut envs = Vec::new();

        // Provider-specific standard env vars
        match p.as_str() {
            "openai" => {
                envs.push("OPENAI_API_KEY".to_string());
            }
            "anthropic" => {
                envs.push("ANTHROPIC_API_KEY".to_string());
                envs.push("ANTHROPIC_APIKEY".to_string());
            }
            "gemini" => {
                envs.push("GEMINI_API_KEY".to_string());
                envs.push("GOOGLE_API_KEY".to_string());
            }
            "openrouter" => {
                envs.push("OPENROUTER_API_KEY".to_string());
            }
            "codex" => {
                envs.push("OPENAI_API_KEY".to_string());
                envs.push("CODEX_API_KEY".to_string());
            }
            "nvidia" => {
                envs.push("NVIDIA_API_KEY".to_string());
                envs.push("nvapi".to_string());
            }
            "minimax" => {
                envs.push("MINIMAX_API_KEY".to_string());
            }
            "glm" => {
                envs.push("GLM_API_KEY".to_string());
                envs.push("ZHIPU_API_KEY".to_string());
            }
            "qwen" => {
                envs.push("DASHSCOPE_API_KEY".to_string());
                envs.push("QWEN_API_KEY".to_string());
            }
            "kimi" => {
                envs.push("KIMI_API_KEY".to_string());
                envs.push("MOONSHOT_API_KEY".to_string());
            }
            _ => {
                // Generic fallback
                envs.push(format!("{}_API_KEY", provider.to_uppercase()));
                envs.push(format!("CHATBOT_{}_API_KEY", provider.to_uppercase()));
            }
        }

        envs
    }

    fn source_description(source: &AuthSource) -> String {
        match source {
            AuthSource::Environment(env_var) => {
                if env_var.is_empty() {
                    "Environment variable (not set)".to_string()
                } else {
                    format!("Environment variable: {}", env_var)
                }
            }
            AuthSource::ConfigFile => "Config file".to_string(),
            AuthSource::Keychain => "System keychain".to_string(),
            AuthSource::CliArg => "CLI argument".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Config;

    #[test]
    fn test_standard_api_key_env_vars_pioneer() {
        let envs = Config::standard_api_key_env_vars("pioneer");
        assert!(
            envs.iter().any(|e| e == "PIONEER_API_KEY"),
            "expected PIONEER_API_KEY in {:?}",
            envs
        );
    }

    #[test]
    fn test_standard_api_key_env_vars_openrouter() {
        let envs = Config::standard_api_key_env_vars("openrouter");
        assert!(
            envs.iter().any(|e| e == "OPENROUTER_API_KEY"),
            "expected OPENROUTER_API_KEY in {:?}",
            envs
        );
    }
}