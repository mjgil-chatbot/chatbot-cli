use serde::{Deserialize, Serialize};

/// Provider identity enum covering all supported provider families.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderFamily {
    Claude,
    Codex,
    Gemini,
    OpenAi,
    OpenRouter,
    Qwen,
    Nvidia,
    Glm,
    MiniMax,
}

impl ProviderFamily {
    /// Returns the canonical name for this provider family.
    pub fn as_str(&self) -> &'static str {
        match self {
            ProviderFamily::Claude => "claude",
            ProviderFamily::Codex => "codex",
            ProviderFamily::Gemini => "gemini",
            ProviderFamily::OpenAi => "openai",
            ProviderFamily::OpenRouter => "openrouter",
            ProviderFamily::Qwen => "qwen",
            ProviderFamily::Nvidia => "nvidia",
            ProviderFamily::Glm => "glm",
            ProviderFamily::MiniMax => "minimax",
        }
    }

    /// Parse from string case-insensitively.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "claude" => Some(ProviderFamily::Claude),
            "codex" => Some(ProviderFamily::Codex),
            "gemini" => Some(ProviderFamily::Gemini),
            "openai" | "open_ai" => Some(ProviderFamily::OpenAi),
            "openrouter" => Some(ProviderFamily::OpenRouter),
            "qwen" => Some(ProviderFamily::Qwen),
            "nvidia" => Some(ProviderFamily::Nvidia),
            "glm" => Some(ProviderFamily::Glm),
            "minimax" => Some(ProviderFamily::MiniMax),
            _ => None,
        }
    }
}

impl std::fmt::Display for ProviderFamily {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Typed provider identifier combining family and instance.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProviderId {
    pub family: ProviderFamily,
    pub instance: Option<String>,
}

impl ProviderId {
    /// Create a new provider ID with optional instance name.
    pub fn new(family: ProviderFamily, instance: Option<String>) -> Self {
        Self { family, instance }
    }

    /// Create a provider ID with no specific instance (uses default).
    pub fn default(family: ProviderFamily) -> Self {
        Self {
            family,
            instance: None,
        }
    }

    /// Get the full identifier string.
    pub fn as_str(&self) -> String {
        match &self.instance {
            Some(inst) => format!("{}/{}", self.family.as_str(), inst),
            None => self.family.as_str().to_string(),
        }
    }
}

impl std::fmt::Display for ProviderId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provider_family_as_str() {
        assert_eq!(ProviderFamily::Claude.as_str(), "claude");
        assert_eq!(ProviderFamily::OpenRouter.as_str(), "openrouter");
        assert_eq!(ProviderFamily::MiniMax.as_str(), "minimax");
    }

    #[test]
    fn test_provider_family_parse() {
        assert_eq!(
            ProviderFamily::parse("claude"),
            Some(ProviderFamily::Claude)
        );
        assert_eq!(
            ProviderFamily::parse("Claude"),
            Some(ProviderFamily::Claude)
        );
        assert_eq!(
            ProviderFamily::parse("OPENROUTER"),
            Some(ProviderFamily::OpenRouter)
        );
        assert_eq!(ProviderFamily::parse("unknown"), None);
    }

    #[test]
    fn test_provider_id_creation() {
        let id = ProviderId::default(ProviderFamily::Claude);
        assert_eq!(id.family, ProviderFamily::Claude);
        assert_eq!(id.instance, None);
        assert_eq!(id.as_str(), "claude");

        let id2 = ProviderId::new(ProviderFamily::OpenRouter, Some("api-key-ref".into()));
        assert_eq!(id2.as_str(), "openrouter/api-key-ref");
    }

    #[test]
    fn test_provider_id_display() {
        let id = ProviderId::default(ProviderFamily::Gemini);
        assert_eq!(format!("{}", id), "gemini");
    }

    #[test]
    fn test_provider_family_serde() {
        let json = serde_json::to_string(&ProviderFamily::Claude).unwrap();
        assert_eq!(json, "\"claude\"");
        let parsed: ProviderFamily = serde_json::from_str("\"codex\"").unwrap();
        assert_eq!(parsed, ProviderFamily::Codex);
    }
}
