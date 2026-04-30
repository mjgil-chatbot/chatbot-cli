use chatbot_models::openai_compatible::TextObserver;
use chatbot_models::{
    anthropic::AuthHeader, AnthropicProvider, FireworksProvider, KimiProvider, LocalModelProvider,
    OpenAiCompatibleProvider, OpenAiProvider, OpenRouterProvider, QwenProvider,
};
use chatbot_provider_api::provider::{ModelCatalog, RoutingRules};
use chatbot_provider_api::ModelProvider;
use std::env;

use crate::config::{Config, ProviderConfig};

pub struct ProviderCatalog {
    catalog: ModelCatalog,
    config: Config,
}

impl ProviderCatalog {
    pub fn from_config(config: &Config) -> Self {
        let mut catalog = ModelCatalog::new();

        for (name, provider_config) in &config.providers {
            if let Some(provider) = Self::build_provider_helper(name, provider_config) {
                catalog.register_provider(name.clone(), provider);
            }
        }

        for (alias, target) in &config.model.aliases {
            if let Some((provider_name, model)) = Self::parse_provider_model(target) {
                catalog.register_alias(alias.clone(), provider_name, model);
            }
        }

        Self {
            catalog,
            config: config.clone(),
        }
    }

    /// Build a provider from config with model and streaming options.
    /// This is the runtime entry point used by run.rs after resolving the model.
    pub fn build_provider(
        &self,
        provider_name: &str,
        model: &str,
        streaming: bool,
    ) -> Option<Box<dyn ModelProvider>> {
        let _model = model;
        let _streaming = streaming;
        let config = self.config.providers.get(provider_name)?;
        Self::build_provider_helper(provider_name, config)
    }

    pub(crate) fn build_generic_streaming_provider(
        &self,
        observer: TextObserver,
    ) -> Option<Box<dyn ModelProvider>> {
        let config = self.config.providers.get("generic")?;
        let base_url = config.base_url.as_ref()?.clone();
        let api_key = Self::resolve_api_key("generic", config)?;
        Some(Box::new(
            OpenAiCompatibleProvider::new(api_key, base_url).with_text_observer(observer),
        ))
    }

    fn build_provider_helper(
        name: &str,
        config: &ProviderConfig,
    ) -> Option<Box<dyn ModelProvider>> {
        let api_key = Self::resolve_api_key(name, config)?;
        let provider_type = if config.r#type.is_empty() {
            name
        } else {
            config.r#type.as_str()
        };

        match provider_type {
            "openai" => Some(Box::new(match &config.base_url {
                Some(base_url) => OpenAiProvider::with_base_url(api_key, base_url.clone()),
                None => OpenAiProvider::new(api_key),
            })),
            "anthropic" => {
                let auth = Self::anthropic_auth_header(config);
                let provider = match &config.base_url {
                    Some(base_url) => {
                        AnthropicProvider::with_base_url_and_auth(api_key, base_url.clone(), auth)
                    }
                    None => AnthropicProvider::with_auth(api_key, auth),
                };
                Some(Box::new(if name.eq_ignore_ascii_case("minimax") {
                    provider.with_minimax_wire()
                } else {
                    provider
                }))
            }
            "qwen" => Some(Box::new(match &config.base_url {
                Some(base_url) => QwenProvider::with_base_url(api_key, base_url.clone()),
                None => QwenProvider::new(api_key),
            })),
            "kimi" => Some(Box::new(match &config.base_url {
                Some(base_url) => KimiProvider::with_base_url(api_key, base_url.clone()),
                None => KimiProvider::new(api_key),
            })),
            "openrouter" => Some(Box::new(match &config.base_url {
                Some(base_url) => OpenRouterProvider::with_base_url(api_key, base_url.clone()),
                None => OpenRouterProvider::new(api_key),
            })),
            "fireworks" => Some(Box::new(match &config.base_url {
                Some(base_url) => FireworksProvider::with_base_url(api_key, base_url.clone()),
                None => FireworksProvider::new(api_key),
            })),
            "local" => {
                if let Some(base_url) = &config.base_url {
                    Some(Box::new(LocalModelProvider::with_api_key(
                        base_url.clone(),
                        api_key,
                    )))
                } else {
                    None
                }
            }
            _ => {
                if let Some(base_url) = &config.base_url {
                    Some(Box::new(OpenAiCompatibleProvider::new(
                        api_key,
                        base_url.clone(),
                    )))
                } else {
                    None
                }
            }
        }
    }

    pub(crate) fn resolve_api_key(name: &str, config: &ProviderConfig) -> Option<String> {
        if let Some(ref key) = config.api_key {
            if !key.is_empty() {
                return Some(key.clone());
            }
        }

        if let Some(ref env_var) = config.env_key {
            if let Ok(value) = env::var(env_var) {
                return Some(value);
            }
        }

        let env_key = format!("CHATBOT_PROVIDER_{}_API_KEY", name.to_uppercase());
        if let Ok(value) = env::var(&env_key) {
            return Some(value);
        }

        None
    }

    fn parse_provider_model(s: &str) -> Option<(String, String)> {
        let parts: Vec<&str> = s.splitn(2, ':').collect();
        if parts.len() == 2 {
            Some((parts[0].to_string(), parts[1].to_string()))
        } else {
            None
        }
    }

    fn provider_type<'a>(provider_name: &'a str, config: &'a ProviderConfig) -> &'a str {
        if config.r#type.is_empty() {
            provider_name
        } else {
            config.r#type.as_str()
        }
    }

    fn anthropic_auth_header(config: &ProviderConfig) -> AuthHeader {
        match config.auth.as_deref() {
            Some("bearer") => AuthHeader::AuthorizationBearer,
            _ => AuthHeader::XApiKey,
        }
    }

    pub fn resolve_model(&self, model_spec: &str) -> Result<ResolvedModel, ModelResolveError> {
        if let Some((provider, model)) = self.catalog.resolve(model_spec) {
            return Ok(ResolvedModel {
                provider_name: provider.provider_name().to_string(),
                model: model.to_string(),
                provider: provider.supports_tool_calls(),
                streaming: provider.supports_streaming(),
            });
        }

        if let Some((provider_name, model)) = Self::parse_provider_model(model_spec) {
            if let Some(provider_config) = self.config.providers.get(&provider_name) {
                let provider_type = Self::provider_type(&provider_name, provider_config);
                let supports_tool_calls = self
                    .catalog
                    .resolve(&format!("{}:{}", provider_name, model))
                    .map(|(p, _)| p.supports_tool_calls())
                    .unwrap_or_else(|| {
                        matches!(
                            provider_type,
                            "openai"
                                | "anthropic"
                                | "qwen"
                                | "kimi"
                                | "openrouter"
                                | "fireworks"
                                | "local"
                        )
                    });
                let supports_streaming = self
                    .catalog
                    .resolve(&format!("{}:{}", provider_name, model))
                    .map(|(p, _)| p.supports_streaming())
                    .unwrap_or(matches!(
                        provider_type,
                        "openai" | "qwen" | "kimi" | "openrouter" | "fireworks" | "local"
                    ));

                return Ok(ResolvedModel {
                    provider_name,
                    model: model.to_string(),
                    provider: supports_tool_calls,
                    streaming: supports_streaming,
                });
            }

            return Err(ModelResolveError::ProviderNotConfigured {
                provider: provider_name,
            });
        }

        if self.config.providers.contains_key(model_spec) {
            return Err(ModelResolveError::ModelRequired {
                provider: model_spec.to_string(),
            });
        }

        Err(ModelResolveError::UnknownModel {
            model: model_spec.to_string(),
        })
    }

    pub fn resolve_default(&self) -> Result<ResolvedModel, ModelResolveError> {
        self.resolve_model(&self.config.model.default)
    }

    pub fn routing_rules(&self) -> RoutingRules {
        RoutingRules {
            small_edits: self.config.routing.small_edits.clone(),
            repo_analysis: self.config.routing.repo_analysis.clone(),
            security_review: self.config.routing.security_review.clone(),
            cost_sensitive: self.config.routing.cost_sensitive.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedModel {
    pub provider_name: String,
    pub model: String,
    pub provider: bool,
    pub streaming: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ModelResolveError {
    #[error("Provider '{provider}' is not configured")]
    ProviderNotConfigured { provider: String },

    #[error("Model '{model}' not found for provider '{provider}'")]
    ModelNotFound { provider: String, model: String },

    #[error("Provider '{provider}' requires a model specification")]
    ModelRequired { provider: String },

    #[error("Unknown model or alias '{model}'")]
    UnknownModel { model: String },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, ModelConfig, RoutingConfig};
    use std::collections::HashMap;

    fn test_config() -> Config {
        let mut providers = HashMap::new();
        providers.insert(
            "openai".to_string(),
            ProviderConfig {
                r#type: "openai".to_string(),
                api_key: Some("sk-test-openai".to_string()),
                env_key: None,
                base_url: None,
                auth: None,
                project_id: None,
            },
        );
        providers.insert(
            "anthropic".to_string(),
            ProviderConfig {
                r#type: "anthropic".to_string(),
                api_key: Some("sk-ant-test03".to_string()),
                env_key: None,
                base_url: None,
                auth: None,
                project_id: None,
            },
        );

        let mut aliases = HashMap::new();
        aliases.insert("fast".to_string(), "openai:gpt-5.3".to_string());
        aliases.insert(
            "claude".to_string(),
            "anthropic:claude-sonnet-4-5".to_string(),
        );

        Config {
            model: ModelConfig {
                default: "openai:gpt-5.5".to_string(),
                aliases,
            },
            providers,
            routing: RoutingConfig {
                small_edits: "openai:gpt-5.3-codex-spark".to_string(),
                repo_analysis: "gemini:gemini-3-pro".to_string(),
                security_review: "openai:gpt-5.5".to_string(),
                cost_sensitive: "qwen:qwen3.6-plus".to_string(),
            },
            profiles: HashMap::new(),
            mcp: crate::config::McpConfig::default(),
            safety: crate::config::SafetyConfig::default(),
            logging: crate::config::LoggingConfig::default(),
        }
    }

    #[test]
    fn test_resolve_default_model() {
        let config = test_config();
        let catalog = ProviderCatalog::from_config(&config);
        let resolved = catalog.resolve_default().unwrap();
        assert_eq!(resolved.provider_name, "openai");
        assert_eq!(resolved.model, "gpt-5.5");
    }

    #[test]
    fn test_resolve_alias() {
        let config = test_config();
        let catalog = ProviderCatalog::from_config(&config);
        let resolved = catalog.resolve_model("fast").unwrap();
        assert_eq!(resolved.provider_name, "openai");
        assert_eq!(resolved.model, "gpt-5.3");
    }

    #[test]
    fn test_resolve_anthropic_alias() {
        let config = test_config();
        let catalog = ProviderCatalog::from_config(&config);
        let resolved = catalog.resolve_model("claude").unwrap();
        assert_eq!(resolved.provider_name, "anthropic");
        assert_eq!(resolved.model, "claude-sonnet-4-5");
    }

    #[test]
    fn test_resolve_direct_provider_model() {
        let config = test_config();
        let catalog = ProviderCatalog::from_config(&config);
        let resolved = catalog.resolve_model("anthropic:claude-opus-4").unwrap();
        assert_eq!(resolved.provider_name, "anthropic");
        assert_eq!(resolved.model, "claude-opus-4");
    }

    #[test]
    fn test_resolve_missing_provider() {
        let config = test_config();
        let catalog = ProviderCatalog::from_config(&config);
        let result = catalog.resolve_model("nonexistent:gpt-5");
        assert!(matches!(
            result,
            Err(ModelResolveError::ProviderNotConfigured { .. })
        ));
    }

    #[test]
    fn test_resolve_missing_model_for_configured_provider() {
        let config = test_config();
        let catalog = ProviderCatalog::from_config(&config);
        let result = catalog.resolve_model("openai:gpt-999");
        assert!(result.is_ok());
        assert_eq!(result.unwrap().model, "gpt-999");
    }

    #[test]
    fn test_resolve_unknown_model() {
        let config = test_config();
        let catalog = ProviderCatalog::from_config(&config);
        let result = catalog.resolve_model("unknown-alias");
        assert!(matches!(
            result,
            Err(ModelResolveError::UnknownModel { .. })
        ));
    }

    #[test]
    fn test_provider_without_model_is_error() {
        let config = test_config();
        let catalog = ProviderCatalog::from_config(&config);
        let result = catalog.resolve_model("openai");
        assert!(matches!(
            result,
            Err(ModelResolveError::ModelRequired { .. })
        ));
    }

    #[test]
    fn test_env_key_resolution() {
        env::set_var("CHATBOT_PROVIDER_TEST_API_KEY", "env-api-key-value");
        let mut providers = HashMap::new();
        providers.insert(
            "test".to_string(),
            ProviderConfig {
                r#type: "test".to_string(),
                env_key: Some("CHATBOT_PROVIDER_TEST_API_KEY".to_string()),
                ..Default::default()
            },
        );
        let config = Config {
            providers,
            ..Config::default()
        };
        let catalog = ProviderCatalog::from_config(&config);
        let resolved = catalog.resolve_model("test:gpt-5");
        assert!(resolved.is_ok());
        env::remove_var("CHATBOT_PROVIDER_TEST_API_KEY");
    }

    #[test]
    fn test_tool_call_support_from_resolved() {
        let config = test_config();
        let catalog = ProviderCatalog::from_config(&config);
        let openai_resolved = catalog.resolve_model("openai:gpt-5.5").unwrap();
        assert!(openai_resolved.provider);
        let anthropic_resolved = catalog
            .resolve_model("anthropic:claude-sonnet-4-5")
            .unwrap();
        assert!(anthropic_resolved.provider);
    }

    #[test]
    fn test_routing_rules_preserved() {
        let config = test_config();
        let catalog = ProviderCatalog::from_config(&config);
        let rules = catalog.routing_rules();
        assert_eq!(rules.small_edits, "openai:gpt-5.3-codex-spark");
        assert_eq!(rules.repo_analysis, "gemini:gemini-3-pro");
    }

    #[test]
    fn test_resolve_custom_provider_name_from_type() {
        let mut config = Config::default();
        config.providers.insert(
            "minimax".to_string(),
            ProviderConfig {
                r#type: "anthropic".to_string(),
                base_url: Some("https://api.minimax.io/anthropic".to_string()),
                env_key: Some("MINIMAX_API_KEY".to_string()),
                api_key: Some("test-key".to_string()),
                auth: None,
                project_id: None,
            },
        );
        let catalog = ProviderCatalog::from_config(&config);
        let resolved = catalog.resolve_model("minimax:MiniMax-M2.7").unwrap();
        assert_eq!(resolved.provider_name, "minimax");
        assert_eq!(resolved.model, "MiniMax-M2.7");
        assert!(resolved.provider);
    }

    #[test]
    fn test_build_provider_instance_method() {
        let config = test_config();
        let catalog = ProviderCatalog::from_config(&config);
        let provider = catalog.build_provider("openai", "gpt-5.5", false);
        assert!(provider.is_some());
        assert_eq!(provider.unwrap().provider_name(), "openai");
    }

    #[test]
    fn test_build_provider_missing_provider() {
        let config = test_config();
        let catalog = ProviderCatalog::from_config(&config);
        let provider = catalog.build_provider("nonexistent", "gpt-5", false);
        assert!(provider.is_none());
    }
}
