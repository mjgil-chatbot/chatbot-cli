//! Config-to-provider resolution.
//!
//! Resolves a configured provider stanza into a catalog entry, selected model,
//! base URL override, auth strategy, and adapter builder.

use crate::{CatalogError, ProviderCatalog, Result};

/// Resolved provider configuration with all derived values.
#[derive(Debug, Clone)]
pub struct ResolvedProvider {
    /// Provider ID from catalog.
    pub provider_id: String,
    /// Selected model (resolved from config or default).
    pub model: String,
    /// Base URL override (if any).
    pub base_url: Option<String>,
    /// Auth strategy for this provider.
    pub auth_strategy: AuthStrategy,
    /// Provider family for adapter selection.
    pub family: crate::Family,
}

impl ResolvedProvider {
    /// Get the effective base URL (configured override or catalog default).
    pub fn effective_base_url(&self, catalog: &ProviderCatalog) -> String {
        self.base_url.clone().unwrap_or_else(|| {
            catalog
                .get(&self.provider_id)
                .map(|p| p.base_url.clone())
                .unwrap_or_default()
        })
    }
}

/// Authentication strategy for a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthStrategy {
    /// API key authentication.
    ApiKey,
    /// OAuth authentication.
    OAuth,
    /// Bearer token authentication.
    Bearer,
}

impl AuthStrategy {
    /// Get the env var name for this auth strategy.
    pub fn env_var(&self) -> &'static str {
        match self {
            AuthStrategy::ApiKey => "API_KEY",
            AuthStrategy::OAuth => "OAUTH_TOKEN",
            AuthStrategy::Bearer => "BEARER_TOKEN",
        }
    }
}

/// Provider resolution input (from config or CLI).
#[derive(Debug, Clone)]
pub struct ProviderConfigInput {
    /// Provider ID or alias (e.g., "anthropic", "claude", "openai").
    pub provider_id: String,
    /// Model override (optional).
    pub model: Option<String>,
    /// Base URL override (optional).
    pub base_url: Option<String>,
}

/// Resolver for config-to-provider resolution.
pub struct ProviderResolver<'a> {
    catalog: &'a ProviderCatalog,
    alias_parser: &'a crate::AliasParser,
}

impl<'a> ProviderResolver<'a> {
    /// Create a new provider resolver.
    pub fn new(catalog: &'a ProviderCatalog, alias_parser: &'a crate::AliasParser) -> Self {
        Self {
            catalog,
            alias_parser,
        }
    }

    /// Resolve a provider config input into a resolved provider.
    pub fn resolve(&self, input: ProviderConfigInput) -> Result<ResolvedProvider> {
        // Resolve alias to canonical provider ID
        let canonical_id = self.alias_parser.parse(&input.provider_id).map_err(|_| {
            CatalogError::NotFound(format!("provider not found: {}", input.provider_id))
        })?;

        // Get provider metadata from catalog
        let metadata = self.catalog.get(canonical_id).ok_or_else(|| {
            CatalogError::NotFound(format!("provider not found in catalog: {}", canonical_id))
        })?;

        // Resolve model (config override takes precedence)
        let model = metadata.resolve_model(input.model.as_deref());

        // Determine auth strategy from catalog metadata
        let auth_strategy = match metadata.auth_method {
            crate::catalog::AuthMethod::ApiKey => AuthStrategy::ApiKey,
            crate::catalog::AuthMethod::OAuth => AuthStrategy::OAuth,
            crate::catalog::AuthMethod::Bearer => AuthStrategy::Bearer,
        };

        Ok(ResolvedProvider {
            provider_id: canonical_id.to_string(),
            model: model.to_string(),
            base_url: input.base_url,
            auth_strategy,
            family: metadata.family,
        })
    }

    /// Resolve just the provider ID from an alias or ID string.
    pub fn resolve_provider_id(&self, provider_ref: &str) -> Result<&str> {
        self.alias_parser
            .parse(provider_ref)
            .map_err(|_| CatalogError::NotFound(format!("provider not found: {}", provider_ref)))
    }

    /// Get the family for a provider reference.
    pub fn resolve_family(&self, provider_ref: &str) -> Result<crate::Family> {
        let provider_id = self.resolve_provider_id(provider_ref)?;
        self.catalog
            .family_of(provider_id)
            .ok_or_else(|| CatalogError::Family(format!("unknown family for {}", provider_id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AliasParser;

    #[test]
    fn test_resolve_anthropic_canonical_id() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        let result = resolver.resolve(ProviderConfigInput {
            provider_id: "anthropic".to_string(),
            model: None,
            base_url: None,
        });
        assert!(result.is_ok());
        let resolved = result.unwrap();
        assert_eq!(resolved.provider_id, "anthropic");
        assert!(!resolved.model.is_empty());
    }

    #[test]
    fn test_resolve_from_alias() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        // "claude" is an alias for "anthropic"
        let result = resolver.resolve(ProviderConfigInput {
            provider_id: "claude".to_string(),
            model: None,
            base_url: None,
        });
        assert!(result.is_ok());
        let resolved = result.unwrap();
        assert_eq!(resolved.provider_id, "anthropic");
    }

    #[test]
    fn test_resolve_with_model_override() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        let result = resolver.resolve(ProviderConfigInput {
            provider_id: "openai".to_string(),
            model: Some("gpt-4-turbo".to_string()),
            base_url: None,
        });
        assert!(result.is_ok());
        let resolved = result.unwrap();
        assert_eq!(resolved.model, "gpt-4-turbo");
    }

    #[test]
    fn test_resolve_with_base_url_override() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        let result = resolver.resolve(ProviderConfigInput {
            provider_id: "openai".to_string(),
            model: None,
            base_url: Some("https://custom.endpoint.com/v1".to_string()),
        });
        assert!(result.is_ok());
        let resolved = result.unwrap();
        assert_eq!(
            resolved.base_url,
            Some("https://custom.endpoint.com/v1".to_string())
        );
    }

    #[test]
    fn test_resolve_unknown_provider() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        let result = resolver.resolve(ProviderConfigInput {
            provider_id: "unknown_provider_xyz".to_string(),
            model: None,
            base_url: None,
        });
        assert!(result.is_err());
    }

    #[test]
    fn test_resolve_auth_strategy_api_key() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        let result = resolver.resolve(ProviderConfigInput {
            provider_id: "anthropic".to_string(),
            model: None,
            base_url: None,
        });
        assert!(result.is_ok());
        let resolved = result.unwrap();
        assert_eq!(resolved.auth_strategy, AuthStrategy::ApiKey);
    }

    #[test]
    fn test_resolve_auth_strategy_oauth() {
        // This test would need a provider with OAuth support
        // For now we verify the enum variants exist
        assert_eq!(AuthStrategy::ApiKey.env_var(), "API_KEY");
        assert_eq!(AuthStrategy::OAuth.env_var(), "OAUTH_TOKEN");
        assert_eq!(AuthStrategy::Bearer.env_var(), "BEARER_TOKEN");
    }

    #[test]
    fn test_resolve_family() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        let result = resolver.resolve_family("claude");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), crate::Family::Claude);
    }

    #[test]
    fn test_resolve_family_unknown_provider() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        let result = resolver.resolve_family("unknown_provider_xyz");
        assert!(result.is_err());
    }

    #[test]
    fn test_resolved_provider_effective_base_url() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        let result = resolver.resolve(ProviderConfigInput {
            provider_id: "anthropic".to_string(),
            model: None,
            base_url: Some("https://custom.endpoint.com".to_string()),
        });
        assert!(result.is_ok());
        let resolved = result.unwrap();
        let url = resolved.effective_base_url(&catalog);
        assert_eq!(url, "https://custom.endpoint.com");
    }

    #[test]
    fn test_resolved_provider_effective_base_url_fallback() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        let result = resolver.resolve(ProviderConfigInput {
            provider_id: "anthropic".to_string(),
            model: None,
            base_url: None,
        });
        assert!(result.is_ok());
        let resolved = result.unwrap();
        let url = resolved.effective_base_url(&catalog);
        assert_eq!(url, "https://api.anthropic.com");
    }

    #[test]
    fn test_resolve_openai_gpt_alias() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        // "gpt4" is an alias for "openai"
        let result = resolver.resolve(ProviderConfigInput {
            provider_id: "gpt4".to_string(),
            model: None,
            base_url: None,
        });
        assert!(result.is_ok());
        let resolved = result.unwrap();
        assert_eq!(resolved.provider_id, "openai");
    }

    #[test]
    fn test_resolve_google_gemini_alias() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        // "gemini" is an alias for "google"
        let result = resolver.resolve(ProviderConfigInput {
            provider_id: "gemini".to_string(),
            model: None,
            base_url: None,
        });
        assert!(result.is_ok());
        let resolved = result.unwrap();
        assert_eq!(resolved.provider_id, "google");
    }

    #[test]
    fn test_resolve_model_with_invalid_override() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        // resolve_model accepts any model string (no validation at resolve_model level)
        // The model is passed through even if invalid - validation happens at transport layer
        let result = resolver.resolve(ProviderConfigInput {
            provider_id: "anthropic".to_string(),
            model: Some("invalid-model-not-supported".to_string()),
            base_url: None,
        });
        // Model is accepted and passed through (no validation at this level)
        assert!(result.is_ok());
        let resolved = result.unwrap();
        assert_eq!(resolved.model, "invalid-model-not-supported");
    }

    #[test]
    fn test_resolve_model_with_valid_override() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let resolver = ProviderResolver::new(&catalog, &alias_parser);

        // Valid model override should work
        let result = resolver.resolve(ProviderConfigInput {
            provider_id: "anthropic".to_string(),
            model: Some("claude-3-5-sonnet-20241022".to_string()),
            base_url: None,
        });
        assert!(result.is_ok());
        let resolved = result.unwrap();
        assert_eq!(resolved.model, "claude-3-5-sonnet-20241022");
    }
}
