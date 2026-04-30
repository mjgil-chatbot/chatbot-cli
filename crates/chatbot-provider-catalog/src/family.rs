//! Provider family lookup and utilities.
//!
//! Provides family-related lookup and utilities for provider families.

use serde::{Deserialize, Serialize};

pub use crate::catalog::Family;

/// Family lookup for finding providers by family.
pub struct FamilyLookup;

impl FamilyLookup {
    /// Get all provider IDs for a family.
    pub fn providers_for_family(family: Family) -> Vec<&'static str> {
        match family {
            Family::Claude => vec!["anthropic", "minimax", "zhipu"],
            Family::OpenAI => vec!["openai", "openrouter"],
            Family::Gemini => vec!["google"],
            Family::Codex => vec!["codex"],
            Family::Nvidia => vec!["nvidia"],
        }
    }

    /// Check if a provider belongs to a family.
    pub fn is_in_family(provider_id: &str, family: Family) -> bool {
        Self::providers_for_family(family).contains(&provider_id)
    }

    /// Get the default provider for a family.
    pub fn default_for_family(family: Family) -> &'static str {
        match family {
            Family::Claude => "anthropic",
            Family::OpenAI => "openai",
            Family::Gemini => "google",
            Family::Codex => "codex",
            Family::Nvidia => "nvidia",
        }
    }

    /// Get family from provider ID.
    pub fn family_of(provider_id: &str) -> Option<Family> {
        match provider_id {
            "anthropic" | "minimax" | "zhipu" => Some(Family::Claude),
            "openai" | "openrouter" | "qwen" => Some(Family::OpenAI),
            "google" => Some(Family::Gemini),
            "codex" => Some(Family::Codex),
            "nvidia" => Some(Family::Nvidia),
            _ => None,
        }
    }
}

/// Family detection from string.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FamilyHint {
    /// The detected family.
    pub family: Option<Family>,
    /// The original string that was analyzed.
    pub original: String,
    /// Confidence level (high, medium, low).
    pub confidence: Confidence,
}

/// Confidence level for family detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Confidence {
    High,
    Medium,
    Low,
}

impl FamilyHint {
    /// Detect family from a string (model name, provider ID, etc.)
    pub fn detect(text: &str) -> Self {
        let text_lower = text.to_lowercase();

        // Check for explicit family markers
        if text_lower.contains("claude") {
            return Self {
                family: Some(Family::Claude),
                original: text.to_string(),
                confidence: Confidence::High,
            };
        }
        if text_lower.contains("gpt") || text_lower.contains("openai") {
            return Self {
                family: Some(Family::OpenAI),
                original: text.to_string(),
                confidence: Confidence::High,
            };
        }
        if text_lower.contains("gemini") || text_lower.contains("google") {
            return Self {
                family: Some(Family::Gemini),
                original: text.to_string(),
                confidence: Confidence::High,
            };
        }
        if text_lower.contains("codex") {
            return Self {
                family: Some(Family::Codex),
                original: text.to_string(),
                confidence: Confidence::High,
            };
        }
        if text_lower.contains("nvidia") {
            return Self {
                family: Some(Family::Nvidia),
                original: text.to_string(),
                confidence: Confidence::High,
            };
        }

        // Check for implicit markers
        if text_lower.contains("anthropic") {
            return Self {
                family: Some(Family::Claude),
                original: text.to_string(),
                confidence: Confidence::Medium,
            };
        }

        Self {
            family: None,
            original: text.to_string(),
            confidence: Confidence::Low,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_providers_for_family() {
        let claude_providers = FamilyLookup::providers_for_family(Family::Claude);
        assert!(claude_providers.contains(&"anthropic"));
        assert!(claude_providers.contains(&"minimax"));
    }

    #[test]
    fn test_is_in_family() {
        assert!(FamilyLookup::is_in_family("anthropic", Family::Claude));
        assert!(!FamilyLookup::is_in_family("openai", Family::Claude));
    }

    #[test]
    fn test_default_for_family() {
        assert_eq!(
            FamilyLookup::default_for_family(Family::Claude),
            "anthropic"
        );
        assert_eq!(FamilyLookup::default_for_family(Family::OpenAI), "openai");
    }

    #[test]
    fn test_family_of() {
        assert_eq!(FamilyLookup::family_of("anthropic"), Some(Family::Claude));
        assert_eq!(FamilyLookup::family_of("openai"), Some(Family::OpenAI));
        assert_eq!(FamilyLookup::family_of("unknown"), None);
    }

    #[test]
    fn test_family_hint_detect_claude() {
        let hint = FamilyHint::detect("claude-3-5-sonnet");
        assert_eq!(hint.family, Some(Family::Claude));
        assert_eq!(hint.confidence, Confidence::High);
    }

    #[test]
    fn test_family_hint_detect_gpt() {
        let hint = FamilyHint::detect("gpt-4-turbo");
        assert_eq!(hint.family, Some(Family::OpenAI));
        assert_eq!(hint.confidence, Confidence::High);
    }

    #[test]
    fn test_family_hint_detect_gemini() {
        let hint = FamilyHint::detect("gemini-1.5-pro");
        assert_eq!(hint.family, Some(Family::Gemini));
        assert_eq!(hint.confidence, Confidence::High);
    }

    #[test]
    fn test_family_hint_detect_unknown() {
        let hint = FamilyHint::detect("unknown-model");
        assert!(hint.family.is_none());
        assert_eq!(hint.confidence, Confidence::Low);
    }

    #[test]
    fn test_all_builtin_providers_family_mapping() {
        // Verify every built-in provider maps to a family via FamilyLookup
        let all_providers = vec![
            ("anthropic", Family::Claude),
            ("openai", Family::OpenAI),
            ("openrouter", Family::OpenAI),
            ("google", Family::Gemini),
            ("minimax", Family::Claude),
            ("zhipu", Family::Claude),
            ("codex", Family::Codex),
            ("nvidia", Family::Nvidia),
        ];

        for (provider_id, expected_family) in all_providers {
            assert_eq!(
                FamilyLookup::family_of(provider_id),
                Some(expected_family),
                "provider {} should map to {:?}",
                provider_id,
                expected_family
            );
            assert!(
                FamilyLookup::is_in_family(provider_id, expected_family),
                "provider {} should be in family {:?}",
                provider_id,
                expected_family
            );
        }
    }

    #[test]
    fn test_each_family_has_default_provider() {
        for family in &[
            Family::Claude,
            Family::OpenAI,
            Family::Gemini,
            Family::Codex,
            Family::Nvidia,
        ] {
            let default = FamilyLookup::default_for_family(*family);
            assert!(
                FamilyLookup::is_in_family(default, *family),
                "default provider {} for family {:?} should be in that family",
                default,
                family
            );
        }
    }

    #[test]
    fn test_family_hint_case_insensitive() {
        // FamilyHint should detect regardless of case
        let hint_upper = FamilyHint::detect("CLAUDE-3-5-SONNET");
        assert_eq!(hint_upper.family, Some(Family::Claude));

        let hint_mixed = FamilyHint::detect("Gpt-4-Turbo");
        assert_eq!(hint_mixed.family, Some(Family::OpenAI));
    }
}
