//! Alias parsing for provider identifiers.
//!
//! Handles parsing of provider aliases like "claude", "gpt4", "gemini", etc.

use std::collections::HashMap;

use crate::{CatalogError, Result};

/// Alias parser for mapping short aliases to provider IDs.
pub struct AliasParser {
    /// Map from alias to provider ID.
    aliases: HashMap<String, String>,
}

impl AliasParser {
    /// Create a new alias parser with default aliases.
    pub fn new() -> Self {
        Self {
            aliases: default_aliases(),
        }
    }

    /// Parse an alias and return the provider ID.
    pub fn parse(&self, alias: &str) -> Result<&str> {
        self.aliases
            .get(alias.to_lowercase().as_str())
            .map(|s| s.as_str())
            .ok_or_else(|| CatalogError::AliasParse(format!("unknown alias: {}", alias)))
    }

    /// Register a new alias.
    pub fn register(&mut self, alias: &str, provider_id: &str) {
        self.aliases
            .insert(alias.to_lowercase(), provider_id.to_string());
    }

    /// Check if an alias exists.
    pub fn contains(&self, alias: &str) -> bool {
        self.aliases.contains_key(alias.to_lowercase().as_str())
    }

    /// Get all registered aliases.
    pub fn aliases(&self) -> Vec<&str> {
        self.aliases.keys().map(|s| s.as_str()).collect()
    }
}

impl Default for AliasParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Get the default alias map.
fn default_aliases() -> HashMap<String, String> {
    let mut aliases = HashMap::new();

    // Claude family aliases
    aliases.insert("claude".to_string(), "anthropic".to_string());
    aliases.insert("anthropic".to_string(), "anthropic".to_string());
    aliases.insert("minimax".to_string(), "minimax".to_string());
    aliases.insert("glm".to_string(), "zhipu".to_string());
    aliases.insert("zhipu".to_string(), "zhipu".to_string());

    // OpenAI family aliases
    aliases.insert("openai".to_string(), "openai".to_string());
    aliases.insert("gpt".to_string(), "openai".to_string());
    aliases.insert("gpt4".to_string(), "openai".to_string());
    aliases.insert("gpt-4".to_string(), "openai".to_string());
    aliases.insert("openrouter".to_string(), "openrouter".to_string());
    aliases.insert("or".to_string(), "openrouter".to_string());
    aliases.insert("pioneer".to_string(), "pioneer".to_string());
    aliases.insert("pio".to_string(), "pioneer".to_string());
    aliases.insert("packet".to_string(), "packet".to_string());
    aliases.insert("packetai".to_string(), "packet".to_string());
    aliases.insert("tokenfactory".to_string(), "packet".to_string());

    // Gemini family aliases
    aliases.insert("google".to_string(), "google".to_string());
    aliases.insert("gemini".to_string(), "google".to_string());
    aliases.insert("geminipro".to_string(), "google".to_string());

    // Codex family aliases (when added)
    aliases.insert("codex".to_string(), "openai".to_string()); // Codex uses OpenAI API

    // Qwen aliases
    aliases.insert("qwen".to_string(), "qwen".to_string());

    aliases
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_alias_parser_new() {
        let parser = AliasParser::new();
        assert!(!parser.aliases().is_empty());
    }

    #[test]
    fn test_alias_parser_parse() {
        let parser = AliasParser::new();
        assert_eq!(parser.parse("claude").unwrap(), "anthropic");
        assert_eq!(parser.parse("gpt4").unwrap(), "openai");
    }

    #[test]
    fn test_alias_parser_parse_case_insensitive() {
        let parser = AliasParser::new();
        assert_eq!(parser.parse("Claude").unwrap(), "anthropic");
        assert_eq!(parser.parse("GPT4").unwrap(), "openai");
    }

    #[test]
    fn test_alias_parser_unknown_alias() {
        let parser = AliasParser::new();
        let result = parser.parse("unknown_alias_xyz");
        assert!(result.is_err());
    }

    #[test]
    fn test_alias_parser_register() {
        let mut parser = AliasParser::new();
        parser.register("myalias", "custom_provider");
        assert_eq!(parser.parse("myalias").unwrap(), "custom_provider");
    }

    #[test]
    fn test_alias_parser_contains() {
        let parser = AliasParser::new();
        assert!(parser.contains("claude"));
        assert!(!parser.contains("nonexistent_alias"));
    }

    #[test]
    fn test_packet_aliases() {
        let parser = AliasParser::new();
        assert!(parser.contains("packet"));
        assert!(parser.contains("packetai"));
        assert!(parser.contains("tokenfactory"));
    }

    #[test]
    fn test_pioneer_aliases() {
        let parser = AliasParser::new();
        assert!(parser.contains("pioneer"));
        assert!(parser.contains("pio"));
    }

    #[test]
    fn test_default_aliases_coverage() {
        let parser = AliasParser::new();
        // Test that key aliases work
        assert!(parser.contains("claude"));
        assert!(parser.contains("openai"));
        assert!(parser.contains("gemini"));
        assert!(parser.contains("minimax"));
        assert!(parser.contains("zhipu"));
    }
}
