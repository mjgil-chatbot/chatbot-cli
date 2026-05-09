//! CLI shorthand resolution for provider references.
//!
//! Handles shorthand forms like `chatbot codex` or `chatbot gemini`
//! by resolving through the catalog rather than parser-hardcoded subcommands.

use crate::{AliasParser, Family, ProviderCatalog};

/// Shorthand resolution result.
#[derive(Debug, Clone)]
pub struct ShorthandResolution {
    /// The resolved provider ID.
    pub provider_id: String,
    /// The model (if specified in shorthand).
    pub model: Option<String>,
    /// Whether this was a valid shorthand.
    pub valid: bool,
}

/// Shorthand parser for provider references.
pub struct ShorthandParser<'a> {
    catalog: &'a ProviderCatalog,
    alias_parser: &'a AliasParser,
}

impl<'a> ShorthandParser<'a> {
    /// Create a new shorthand parser.
    pub fn new(catalog: &'a ProviderCatalog, alias_parser: &'a AliasParser) -> Self {
        Self {
            catalog,
            alias_parser,
        }
    }

    /// Try to resolve a shorthand string into a provider.
    ///
    /// Returns `None` if the string is not a recognized shorthand.
    /// Shorthand forms: bare provider aliases like "claude", "gpt4", "gemini"
    pub fn resolve(&self, shorthand: &str) -> Option<ShorthandResolution> {
        let shorthand_lower = shorthand.to_lowercase();

        // First try as a direct alias
        if self.alias_parser.contains(&shorthand_lower) {
            if let Ok(provider_id) = self.alias_parser.parse(&shorthand_lower) {
                // Check if it's a known provider
                if self.catalog.get(provider_id).is_some() {
                    return Some(ShorthandResolution {
                        provider_id: provider_id.to_string(),
                        model: None,
                        valid: true,
                    });
                }
            }
        }

        // Try as a provider ID directly
        if self.catalog.get(&shorthand_lower).is_some() {
            return Some(ShorthandResolution {
                provider_id: shorthand_lower.clone(),
                model: None,
                valid: true,
            });
        }

        // Try as a family name - return the default provider for that family
        let family = self.family_from_str(&shorthand_lower)?;
        let default_provider = default_for_family(family);

        Some(ShorthandResolution {
            provider_id: default_provider.to_string(),
            model: None,
            valid: true,
        })
    }

    /// Check if a string is a valid shorthand (alias or family name).
    pub fn is_shorthand(&self, s: &str) -> bool {
        let s_lower = s.to_lowercase();

        // Check if it's a known alias
        if self.alias_parser.contains(&s_lower) {
            return true;
        }

        // Check if it's a known provider ID
        if self.catalog.get(&s_lower).is_some() {
            return true;
        }

        // Check if it's a family name
        self.family_from_str(&s_lower).is_some()
    }

    /// Parse model from shorthand if present (e.g., "claude:sonnet").
    pub fn parse_with_model(&self, input: &str) -> Option<ShorthandResolution> {
        if let Some((provider_part, model_part)) = input.split_once(':') {
            let provider_lower = provider_part.to_lowercase();
            let model = Some(model_part.to_string());

            // Try alias first
            if self.alias_parser.contains(&provider_lower) {
                if let Ok(provider_id) = self.alias_parser.parse(&provider_lower) {
                    return Some(ShorthandResolution {
                        provider_id: provider_id.to_string(),
                        model,
                        valid: true,
                    });
                }
            }

            // Try as provider ID
            if self.catalog.get(&provider_lower).is_some() {
                return Some(ShorthandResolution {
                    provider_id: provider_lower,
                    model,
                    valid: true,
                });
            }
        }

        None
    }

    /// Get family from string.
    fn family_from_str(&self, s: &str) -> Option<Family> {
        match s {
            "claude" | "claude-family" => Some(Family::Claude),
            "openai" | "openai-family" => Some(Family::OpenAI),
            "gemini" | "google-family" => Some(Family::Gemini),
            "codex" | "codex-family" => Some(Family::Codex),
            "nvidia" | "nvidia-family" => Some(Family::Nvidia),
            _ => None,
        }
    }
}

/// Get default provider for a family.
fn default_for_family(family: Family) -> &'static str {
    match family {
        Family::Claude => "anthropic",
        Family::OpenAI => "openai",
        Family::Gemini => "google",
        Family::Codex => "codex",
        Family::Nvidia => "nvidia",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_claude_alias() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.resolve("claude");
        assert!(result.is_some());
        let res = result.unwrap();
        assert_eq!(res.provider_id, "anthropic");
    }

    #[test]
    fn test_resolve_gpt4_alias() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.resolve("gpt4");
        assert!(result.is_some());
        let res = result.unwrap();
        assert_eq!(res.provider_id, "openai");
    }

    #[test]
    fn test_resolve_gemini_alias() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.resolve("gemini");
        assert!(result.is_some());
        let res = result.unwrap();
        assert_eq!(res.provider_id, "google");
    }

    #[test]
    fn test_resolve_provider_id() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.resolve("anthropic");
        assert!(result.is_some());
        let res = result.unwrap();
        assert_eq!(res.provider_id, "anthropic");
    }

    #[test]
    fn test_resolve_family_name() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.resolve("claude-family");
        assert!(result.is_some());
        let res = result.unwrap();
        assert_eq!(res.provider_id, "anthropic");
    }

    #[test]
    fn test_resolve_nvidia_family() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.resolve("nvidia");
        assert!(result.is_some());
        let res = result.unwrap();
        assert_eq!(res.provider_id, "nvidia");
    }

    #[test]
    fn test_resolve_unknown() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.resolve("unknown-shorthand-xyz");
        assert!(result.is_none());
    }

    #[test]
    fn test_is_shorthand_alias() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        assert!(parser.is_shorthand("claude"));
        assert!(parser.is_shorthand("gpt4"));
        assert!(parser.is_shorthand("gemini"));
    }

    #[test]
    fn test_is_shorthand_provider_id() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        assert!(parser.is_shorthand("anthropic"));
        assert!(parser.is_shorthand("openai"));
        assert!(parser.is_shorthand("google"));
    }

    #[test]
    fn test_is_shorthand_family() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        assert!(parser.is_shorthand("claude-family"));
        assert!(parser.is_shorthand("gemini"));
    }

    #[test]
    fn test_is_not_shorthand() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        assert!(!parser.is_shorthand("unknown-string"));
        assert!(!parser.is_shorthand("not-a-provider"));
    }

    #[test]
    fn test_parse_with_model() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.parse_with_model("claude:sonnet");
        assert!(result.is_some());
        let res = result.unwrap();
        assert_eq!(res.provider_id, "anthropic");
        assert_eq!(res.model, Some("sonnet".to_string()));
    }

    #[test]
    fn test_parse_with_model_provider_id() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.parse_with_model("openai:gpt-4-turbo");
        assert!(result.is_some());
        let res = result.unwrap();
        assert_eq!(res.provider_id, "openai");
        assert_eq!(res.model, Some("gpt-4-turbo".to_string()));
    }

    #[test]
    fn test_parse_with_model_no_colon() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.parse_with_model("claude");
        assert!(result.is_none());
    }

    #[test]
    fn test_resolve_case_insensitive() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.resolve("CLAUDE");
        assert!(result.is_some());
        let res = result.unwrap();
        assert_eq!(res.provider_id, "anthropic");
    }

    #[test]
    fn test_resolve_minimax_alias() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.resolve("minimax");
        assert!(result.is_some());
        let res = result.unwrap();
        assert_eq!(res.provider_id, "minimax");
    }

    #[test]
    fn test_resolve_zhipu_alias() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.resolve("zhipu");
        assert!(result.is_some());
        let res = result.unwrap();
        assert_eq!(res.provider_id, "zhipu");
    }

    #[test]
    fn test_resolve_openrouter_alias() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let parser = ShorthandParser::new(&catalog, &alias_parser);
        let result = parser.resolve("openrouter");
        assert!(result.is_some());
        let res = result.unwrap();
        assert_eq!(res.provider_id, "openrouter");
    }
}
