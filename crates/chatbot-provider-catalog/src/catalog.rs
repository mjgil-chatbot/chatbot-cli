//! Provider catalog and metadata.
//!
//! Defines the built-in provider catalog and provider entries.

use chatbot_provider_api::capabilities::Capabilities;
use serde::{Deserialize, Serialize};

use crate::{CatalogError, Result};

/// Provider family identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Family {
    Claude,
    Codex,
    Gemini,
    Nvidia,
    OpenAI,
}

impl Family {
    /// Get the family name.
    pub fn as_str(&self) -> &'static str {
        match self {
            Family::Claude => "claude",
            Family::Codex => "codex",
            Family::Gemini => "gemini",
            Family::Nvidia => "nvidia",
            Family::OpenAI => "openai",
        }
    }
}

/// Provider metadata for a single provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderMetadata {
    /// Provider identifier (e.g., "anthropic", "openai").
    pub id: String,
    /// Provider display name.
    pub name: String,
    /// Provider family.
    pub family: Family,
    /// Base URL for API endpoint.
    pub base_url: String,
    /// Default model for chat completions.
    pub default_model: String,
    /// Models supported by this provider.
    pub models: Vec<String>,
    /// Authentication method.
    pub auth_method: AuthMethod,
    /// Provider capabilities.
    pub capabilities: Capabilities,
}

/// Authentication method for a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthMethod {
    ApiKey,
    OAuth,
    Bearer,
}

impl ProviderMetadata {
    /// Check if this provider supports a given model.
    pub fn supports_model(&self, model: &str) -> bool {
        self.models.iter().any(|m| m == model) || model == self.default_model
    }

    /// Get the API key env var name for this provider.
    pub fn api_key_env(&self) -> Option<&str> {
        if self.id == "pioneer" {
            return Some("PIONEER_API_KEY");
        }
        if self.id == "packet" {
            return Some("PACKET_API_KEY");
        }
        match self.family {
            Family::Claude => Some("ANTHROPIC_API_KEY"),
            Family::Codex => Some("OPENAI_API_KEY"),
            Family::Gemini => Some("GOOGLE_API_KEY"),
            Family::Nvidia => Some("NVIDIA_API_KEY"),
            Family::OpenAI => Some("OPENAI_API_KEY"),
        }
    }

    /// Get the default model for this provider.
    pub fn default_model(&self) -> &str {
        &self.default_model
    }

    /// Resolve a model, falling back to default if None.
    pub fn resolve_model<'a>(&'a self, model: Option<&'a str>) -> &'a str {
        model.unwrap_or(&self.default_model)
    }
}

/// Provider catalog containing all built-in providers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderCatalog {
    /// All registered providers.
    providers: Vec<ProviderMetadata>,
}

impl ProviderCatalog {
    /// Create a new catalog with built-in providers.
    pub fn new() -> Self {
        Self {
            providers: built_in_providers(),
        }
    }

    /// Get a provider by ID.
    pub fn get(&self, id: &str) -> Option<&ProviderMetadata> {
        self.providers.iter().find(|p| p.id == id)
    }

    /// Get all providers in a family.
    pub fn by_family(&self, family: Family) -> Vec<&ProviderMetadata> {
        self.providers
            .iter()
            .filter(|p| p.family == family)
            .collect()
    }

    /// List all provider IDs.
    pub fn ids(&self) -> Vec<&str> {
        self.providers.iter().map(|p| p.id.as_str()).collect()
    }

    /// Validate the catalog.
    pub fn validate(&self) -> Result<()> {
        for provider in &self.providers {
            if provider.models.is_empty() {
                return Err(CatalogError::NotFound(format!(
                    "provider {} has no models",
                    provider.id
                )));
            }
            if provider.default_model.is_empty() {
                return Err(CatalogError::NotFound(format!(
                    "provider {} has no default model",
                    provider.id
                )));
            }
        }
        Ok(())
    }

    /// Resolve the default model for a provider, optionally overridden by config.
    ///
    /// Priority: config_override > provider_default_model
    pub fn resolve_default_model<'a>(
        &'a self,
        provider_id: &str,
        config_override: Option<&'a str>,
    ) -> Result<&'a str> {
        let provider = self.get(provider_id).ok_or_else(|| {
            CatalogError::NotFound(format!("provider not found: {}", provider_id))
        })?;

        // Config override takes precedence if provided and valid
        if let Some(model) = config_override {
            if provider.supports_model(model) {
                return Ok(model);
            }
            // Invalid model for this provider - could return error or fall back
            return Err(CatalogError::NotFound(format!(
                "model {} not supported by provider {}",
                model, provider_id
            )));
        }

        Ok(provider.default_model())
    }

    /// Get the family for a provider.
    pub fn family_of(&self, provider_id: &str) -> Option<Family> {
        self.get(provider_id).map(|p| p.family)
    }

    /// Get the capabilities for a provider.
    pub fn capabilities(&self, provider_id: &str) -> Option<&Capabilities> {
        self.get(provider_id).map(|p| &p.capabilities)
    }

    /// Check if a provider supports a given capability.
    pub fn supports_capability(&self, provider_id: &str, capability: &str) -> bool {
        self.capabilities(provider_id)
            .map(|c| c.has(capability))
            .unwrap_or(false)
    }
}

impl Default for ProviderCatalog {
    fn default() -> Self {
        Self::new()
    }
}

/// Get built-in provider list.
fn built_in_providers() -> Vec<ProviderMetadata> {
    vec![
        // Claude family
        ProviderMetadata {
            id: "anthropic".to_string(),
            name: "Anthropic".to_string(),
            family: Family::Claude,
            base_url: "https://api.anthropic.com".to_string(),
            default_model: "claude-3-5-haiku-20241022".to_string(),
            models: vec![
                "claude-3-5-haiku-20241022".to_string(),
                "claude-3-5-sonnet-20241022".to_string(),
                "claude-3-opus-20240229".to_string(),
                "claude-3-sonnet-20240229".to_string(),
                "claude-3-haiku-20240307".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::claude_default(),
        },
        // OpenAI family (OpenAI proper)
        ProviderMetadata {
            id: "openai".to_string(),
            name: "OpenAI".to_string(),
            family: Family::OpenAI,
            base_url: "https://api.openai.com/v1".to_string(),
            default_model: "gpt-4o".to_string(),
            models: vec![
                "gpt-4o".to_string(),
                "gpt-4-turbo".to_string(),
                "gpt-4".to_string(),
                "gpt-3.5-turbo".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::openai_default(),
        },
        // OpenAI-compatible (OpenRouter)
        ProviderMetadata {
            id: "openrouter".to_string(),
            name: "OpenRouter".to_string(),
            family: Family::OpenAI,
            base_url: "https://openrouter.ai/api/v1".to_string(),
            default_model: "anthropic/claude-3.5-sonnet".to_string(),
            models: vec![
                "anthropic/claude-3.5-sonnet".to_string(),
                "openai/gpt-4o".to_string(),
                "google/gemini-pro".to_string(),
                "openrouter/owl-alpha".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::openai_default(),
        },
        // Pioneer (OpenAI-compatible, custom endpoint at api.pioneer.ai)
        ProviderMetadata {
            id: "pioneer".to_string(),
            name: "Pioneer".to_string(),
            family: Family::OpenAI,
            base_url: "https://api.pioneer.ai/v1".to_string(),
            default_model: "gpt-4o".to_string(),
            models: vec![
                "gpt-4o".to_string(),
                "gpt-5.5".to_string(),
                "claude-opus-4-7".to_string(),
                "claude-sonnet-4-6".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::openai_default(),
        },
        // Packet (OpenAI-compatible, serverless endpoint at api.packet.ai)
        ProviderMetadata {
            id: "packet".to_string(),
            name: "Packet".to_string(),
            family: Family::OpenAI,
            base_url: "https://api.packet.ai/v1".to_string(),
            default_model: "deepseek-ai-deepseek-v4-1-flash-1017".to_string(),
            models: vec![
                "deepseek-ai-deepseek-v4-1-flash-1017".to_string(),
                "nvidia-deepseek-v4-1-flash-nvfp4".to_string(),
                "minimaxai-minimax-m3-1-flash".to_string(),
                "qwen-qwen2-5-1-5b-instruct".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::openai_default(),
        },
        // Google Gemini
        ProviderMetadata {
            id: "google".to_string(),
            name: "Google".to_string(),
            family: Family::Gemini,
            base_url: "https://generativelanguage.googleapis.com/v1beta".to_string(),
            default_model: "gemini-1.5-flash".to_string(),
            models: vec![
                "gemini-1.5-flash".to_string(),
                "gemini-1.5-pro".to_string(),
                "gemini-pro".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::openai_default(),
        },
        // MiniMax (Claude family)
        ProviderMetadata {
            id: "minimax".to_string(),
            name: "MiniMax".to_string(),
            family: Family::Claude,
            base_url: "https://api.minimax.io/anthropic".to_string(),
            default_model: "MiniMax-M3.1-Flash".to_string(),
            models: vec![
                "MiniMax-M4".to_string(),
                "MiniMax-M3.1-Flash".to_string(),
                "DeepSeek-Flash".to_string(),
                "MiniMax-M3".to_string(),
                "MiniMax-M2.1".to_string(),
                "MiniMax-M2.1-highspeed".to_string(),
                "MiniMax-M2".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::claude_default(),
        },
        // GLM (Claude family)
        ProviderMetadata {
            id: "zhipu".to_string(),
            name: "Zhipu".to_string(),
            family: Family::Claude,
            base_url: "https://open.bigmodel.cn/api/paas/v4".to_string(),
            default_model: "glm-4".to_string(),
            models: vec![
                "glm-4".to_string(),
                "glm-4-flash".to_string(),
                "glm-3".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::claude_default(),
        },
        // Codex (OpenAI family - uses OpenAI API)
        ProviderMetadata {
            id: "codex".to_string(),
            name: "Codex".to_string(),
            family: Family::Codex,
            base_url: "https://api.openai.com/v1".to_string(),
            default_model: "gpt-4o".to_string(),
            models: vec![
                "gpt-4o".to_string(),
                "gpt-4-turbo".to_string(),
                "gpt-4".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::openai_default(),
        },
        // Qwen (OpenAI-compatible)
        ProviderMetadata {
            id: "qwen".to_string(),
            name: "Qwen".to_string(),
            family: Family::OpenAI,
            base_url: "https://dashscope.aliyuncs.com/api/v1".to_string(),
            default_model: "qwen-turbo".to_string(),
            models: vec![
                "qwen-turbo".to_string(),
                "qwen-plus".to_string(),
                "qwen-max".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::openai_default(),
        },
        // Nvidia (uses Nvidia API endpoint)
        ProviderMetadata {
            id: "nvidia".to_string(),
            name: "Nvidia".to_string(),
            family: Family::Nvidia,
            base_url: "https://integrate.api.nvidia.com/v1".to_string(),
            default_model: "nvidia/llama-3-1-nemotron-70b-instruct".to_string(),
            models: vec![
                "nvidia/llama-3-1-nemotron-70b-instruct".to_string(),
                "nvidia/llama-3-3-70b-instruct".to_string(),
                "nvidia/mistral-nemo-12b-instruct".to_string(),
                "nvidia/Nemotron-4-Mini-Hanna-4B".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::openai_default(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provider_catalog_new() {
        let catalog = ProviderCatalog::new();
        assert!(!catalog.ids().is_empty());
    }

    #[test]
    fn test_provider_catalog_get() {
        let catalog = ProviderCatalog::new();
        let provider = catalog.get("anthropic");
        assert!(provider.is_some());
        assert_eq!(provider.unwrap().name, "Anthropic");
    }

    #[test]
    fn test_provider_catalog_by_family() {
        let catalog = ProviderCatalog::new();
        let claude_providers = catalog.by_family(Family::Claude);
        assert!(!claude_providers.is_empty());
    }

    #[test]
    fn test_provider_metadata_supports_model() {
        let catalog = ProviderCatalog::new();
        let provider = catalog.get("anthropic").unwrap();
        assert!(provider.supports_model("claude-3-5-sonnet-20241022"));
        assert!(!provider.supports_model("gpt-4"));
    }

    #[test]
    fn test_provider_metadata_api_key_env() {
        let catalog = ProviderCatalog::new();
        let provider = catalog.get("anthropic").unwrap();
        assert_eq!(provider.api_key_env(), Some("ANTHROPIC_API_KEY"));
    }

    #[test]
    fn test_pioneer_in_builtin_catalog() {
        let catalog = ProviderCatalog::new();
        let provider = catalog
            .get("pioneer")
            .expect("pioneer must exist in the built-in catalog");
        assert_eq!(provider.id, "pioneer");
        assert_eq!(provider.name, "Pioneer");
        assert_eq!(provider.base_url, "https://api.pioneer.ai/v1");
        assert_eq!(provider.default_model, "gpt-4o");
        assert_eq!(provider.models.len(), 4);
        assert!(provider.supports_model("gpt-4o"));
        assert!(provider.supports_model("gpt-5.5"));
        assert!(provider.supports_model("claude-opus-4-7"));
        assert!(provider.supports_model("claude-sonnet-4-6"));
        assert!(!provider.supports_model("not-a-real-model"));
    }

    #[test]
    fn test_packet_in_builtin_catalog() {
        let catalog = ProviderCatalog::new();
        let provider = catalog
            .get("packet")
            .expect("packet must exist in the built-in catalog");
        assert_eq!(provider.id, "packet");
        assert_eq!(provider.name, "Packet");
        assert_eq!(provider.base_url, "https://api.packet.ai/v1");
        assert_eq!(
            provider.default_model,
            "deepseek-ai-deepseek-v4-1-flash-1017"
        );
        assert!(provider.supports_model(provider.default_model.as_str()));
        assert_eq!(provider.models.len(), 4);
        assert!(provider.supports_model("deepseek-ai-deepseek-v4-1-flash-1017"));
        assert!(provider.supports_model("nvidia-deepseek-v4-1-flash-nvfp4"));
        assert!(provider.supports_model("minimaxai-minimax-m3-1-flash"));
        assert!(provider.supports_model("qwen-qwen2-5-1-5b-instruct"));
        assert!(!provider.supports_model("not-a-real-model"));
    }

    #[test]
    fn test_packet_api_key_env() {
        let catalog = ProviderCatalog::new();
        let provider = catalog.get("packet").unwrap();
        assert_eq!(provider.api_key_env(), Some("PACKET_API_KEY"));
    }

    #[test]
    fn test_pioneer_api_key_env() {
        let catalog = ProviderCatalog::new();
        let provider = catalog.get("pioneer").unwrap();
        assert_eq!(provider.api_key_env(), Some("PIONEER_API_KEY"));
    }

    #[test]
    fn test_catalog_validate() {
        let catalog = ProviderCatalog::new();
        assert!(catalog.validate().is_ok());
    }

    #[test]
    fn test_family_as_str() {
        assert_eq!(Family::Claude.as_str(), "claude");
        assert_eq!(Family::OpenAI.as_str(), "openai");
    }

    #[test]
    fn minimax_defaults_to_flash_and_supports_m4() {
        let catalog = ProviderCatalog::new();
        let provider = catalog.get("minimax").unwrap();
        assert_eq!(provider.default_model(), "MiniMax-M3.1-Flash");
        assert!(provider.supports_model("MiniMax-M4"));
        assert!(provider.supports_model("MiniMax-M3"));
        assert!(provider.supports_model("DeepSeek-Flash"));
        for retired in [
            "MiniMax-M2.5",
            "MiniMax-M2.5-highspeed",
            "MiniMax-M2.7",
            "MiniMax-M2.7-highspeed",
        ] {
            assert!(!provider.supports_model(retired));
        }
    }

    #[test]
    fn test_provider_metadata_default_model() {
        let provider = ProviderMetadata {
            id: "anthropic".to_string(),
            name: "Anthropic".to_string(),
            family: Family::Claude,
            base_url: "https://api.anthropic.com".to_string(),
            default_model: "claude-3-5-haiku-20241022".to_string(),
            models: vec![
                "claude-3-5-haiku-20241022".to_string(),
                "claude-3-5-sonnet-20241022".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::claude_default(),
        };
        assert_eq!(provider.default_model(), "claude-3-5-haiku-20241022");
    }

    #[test]
    fn test_provider_metadata_resolve_model_with_override() {
        let provider = ProviderMetadata {
            id: "anthropic".to_string(),
            name: "Anthropic".to_string(),
            family: Family::Claude,
            base_url: "https://api.anthropic.com".to_string(),
            default_model: "claude-3-5-haiku-20241022".to_string(),
            models: vec![
                "claude-3-5-haiku-20241022".to_string(),
                "claude-3-5-sonnet-20241022".to_string(),
            ],
            auth_method: AuthMethod::ApiKey,
            capabilities: Capabilities::claude_default(),
        };
        assert_eq!(
            provider.resolve_model(Some("claude-3-5-sonnet-20241022")),
            "claude-3-5-sonnet-20241022"
        );
    }

    #[test]
    fn test_provider_metadata_resolve_model_without_override() {
        let catalog = ProviderCatalog::new();
        let provider = catalog.get("openai").unwrap();
        // When no model is specified, should return the default
        assert_eq!(provider.resolve_model(None), provider.default_model());
    }

    #[test]
    fn test_provider_metadata_resolve_model_none_fallback() {
        let catalog = ProviderCatalog::new();
        let provider = catalog.get("google").unwrap();
        // Verify None falls back to default
        let resolved = provider.resolve_model(None);
        assert_eq!(resolved, provider.default_model());
    }

    #[test]
    fn test_catalog_resolve_default_model_with_override() {
        let catalog = ProviderCatalog::new();
        // When override is provided and valid, it should be used
        let result = catalog.resolve_default_model("anthropic", Some("claude-3-5-sonnet-20241022"));
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "claude-3-5-sonnet-20241022");
    }

    #[test]
    fn test_catalog_resolve_default_model_without_override() {
        let catalog = ProviderCatalog::new();
        // When no override is provided, return provider default
        let result = catalog.resolve_default_model("openai", None);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "gpt-4o");
    }

    #[test]
    fn test_catalog_resolve_default_model_unknown_provider() {
        let catalog = ProviderCatalog::new();
        let result = catalog.resolve_default_model("unknown_provider_xyz", None);
        assert!(result.is_err());
    }

    #[test]
    fn test_catalog_resolve_default_model_invalid_override() {
        let catalog = ProviderCatalog::new();
        // When override is not a valid model for this provider
        let result = catalog.resolve_default_model("anthropic", Some("invalid-model-xyz"));
        assert!(result.is_err());
    }

    #[test]
    fn test_catalog_family_of() {
        let catalog = ProviderCatalog::new();
        assert_eq!(catalog.family_of("anthropic"), Some(Family::Claude));
        assert_eq!(catalog.family_of("openai"), Some(Family::OpenAI));
        assert_eq!(catalog.family_of("google"), Some(Family::Gemini));
        assert_eq!(catalog.family_of("unknown_provider_xyz"), None);
    }

    #[test]
    fn test_catalog_family_of_matches_provider_metadata() {
        let catalog = ProviderCatalog::new();
        for provider_id in catalog.ids() {
            let family_via_catalog = catalog.family_of(provider_id);
            let provider = catalog.get(provider_id).unwrap();
            let family_via_metadata = provider.family;
            assert_eq!(
                family_via_catalog,
                Some(family_via_metadata),
                "catalog.family_of({}) should match provider.family",
                provider_id
            );
        }
    }

    #[test]
    fn test_catalog_capabilities() {
        let catalog = ProviderCatalog::new();
        let caps = catalog.capabilities("anthropic");
        assert!(caps.is_some());
        let caps = caps.unwrap();
        assert!(caps.has("streaming"));
        assert!(caps.has("function_calling"));
    }

    #[test]
    fn test_catalog_capabilities_unknown_provider() {
        let catalog = ProviderCatalog::new();
        assert!(catalog.capabilities("unknown_provider_xyz").is_none());
    }

    #[test]
    fn test_catalog_supports_capability() {
        let catalog = ProviderCatalog::new();
        // Anthropic should support streaming and function_calling
        assert!(catalog.supports_capability("anthropic", "streaming"));
        assert!(catalog.supports_capability("anthropic", "function_calling"));
        // But not json_mode (Claude doesn't have it)
        assert!(!catalog.supports_capability("anthropic", "json_mode"));
    }

    #[test]
    fn test_catalog_supports_capability_unknown_provider() {
        let catalog = ProviderCatalog::new();
        // Unknown providers should return false
        assert!(!catalog.supports_capability("unknown_provider_xyz", "streaming"));
    }

    #[test]
    fn test_codex_catalog_entry() {
        let catalog = ProviderCatalog::new();
        let codex = catalog.get("codex");
        assert!(codex.is_some(), "Codex provider should exist");
        let codex = codex.unwrap();
        assert_eq!(codex.name, "Codex");
        assert_eq!(codex.family, Family::Codex);
        assert!(!codex.models.is_empty());
        assert!(!codex.default_model.is_empty());
    }

    #[test]
    fn test_qwen_catalog_entry() {
        let catalog = ProviderCatalog::new();
        let qwen = catalog.get("qwen");
        assert!(qwen.is_some(), "Qwen provider should exist");
        let qwen = qwen.unwrap();
        assert_eq!(qwen.name, "Qwen");
        assert_eq!(qwen.family, Family::OpenAI);
        assert!(!qwen.models.is_empty());
        assert!(!qwen.default_model.is_empty());
    }
}
