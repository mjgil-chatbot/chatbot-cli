//! Provider-specific overrides for Claude-family providers.
//!
//! Handles MiniMax and GLM-specific configuration including base URL
//! normalization, auth headers, reasoning settings, and instruction files.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Provider override configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderOverrides {
    /// Provider ID this override applies to.
    pub provider_id: String,
    /// Custom base URL (if different from catalog default).
    pub base_url: Option<String>,
    /// Custom auth header format.
    pub auth_format: Option<String>,
    /// Enable reasoning mode.
    pub reasoning_enabled: bool,
    /// Instruction file path (if any).
    pub instruction_file: Option<String>,
    /// Additional provider-specific settings.
    pub extra: Value,
}

/// MiniMax-specific override settings.
pub struct MiniMaxOverrides;

impl MiniMaxOverrides {
    /// Get the MiniMax API base URL.
    pub fn base_url() -> &'static str {
        "https://api.minimax.io/anthropic"
    }

    /// Normalize base URL for MiniMax (removes trailing slashes, normalizes API path).
    pub fn normalize_base_url(url: &str) -> String {
        let mut normalized = url.trim_end_matches('/').to_string();
        if normalized == "https://api.minimax.io" || normalized == "https://api.minimax.io/v1" {
            return "https://api.minimax.io/anthropic/v1".to_string();
        }
        if normalized.ends_with("/anthropic") {
            return format!("{normalized}/v1");
        }
        if !normalized.ends_with("/v1") {
            normalized = format!("{}/v1", normalized.trim_end_matches('/'));
        }
        normalized
    }

    /// Build auth header for MiniMax.
    pub fn build_auth_header(api_key: &str) -> String {
        format!("Bearer {}", api_key)
    }

    /// Create overrides for MiniMax.
    pub fn overrides() -> ProviderOverrides {
        ProviderOverrides {
            provider_id: "minimax".to_string(),
            base_url: Some(Self::base_url().to_string()),
            auth_format: Some("Bearer".to_string()),
            reasoning_enabled: false,
            instruction_file: None,
            extra: Value::Null,
        }
    }
}

/// GLM (Zhipu)-specific override settings.
pub struct GlmOverrides;

impl GlmOverrides {
    /// Get the GLM API base URL.
    pub fn base_url() -> &'static str {
        "https://open.bigmodel.cn/api/paas/v4"
    }

    /// Normalize base URL for GLM.
    pub fn normalize_base_url(url: &str) -> String {
        let mut normalized = url.trim_end_matches('/').to_string();
        if !normalized.ends_with("/v4") {
            if normalized.ends_with("/v1") || normalized.ends_with("/v1beta") {
                // Upgrade from older API version
                normalized = normalized.trim_end_matches('/').to_string();
                normalized = format!("{}/v4", normalized);
            } else {
                normalized = format!("{}/v4", normalized);
            }
        }
        normalized
    }

    /// Build auth header for GLM.
    pub fn build_auth_header(api_key: &str) -> String {
        format!("Bearer {}", api_key)
    }

    /// Create overrides for GLM.
    pub fn overrides() -> ProviderOverrides {
        ProviderOverrides {
            provider_id: "zhipu".to_string(),
            base_url: Some(Self::base_url().to_string()),
            auth_format: Some("Bearer".to_string()),
            reasoning_enabled: false,
            instruction_file: None,
            extra: Value::Null,
        }
    }
}

/// Get overrides for a specific provider.
pub fn get_overrides(provider_id: &str) -> Option<ProviderOverrides> {
    match provider_id {
        "minimax" => Some(MiniMaxOverrides::overrides()),
        "zhipu" | "glm" => Some(GlmOverrides::overrides()),
        _ => None,
    }
}

/// Normalize base URL for a provider.
pub fn normalize_provider_url(provider_id: &str, url: &str) -> String {
    match provider_id {
        "minimax" => MiniMaxOverrides::normalize_base_url(url),
        "zhipu" | "glm" => GlmOverrides::normalize_base_url(url),
        _ => url.trim_end_matches('/').to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_minimax_base_url() {
        assert_eq!(
            MiniMaxOverrides::base_url(),
            "https://api.minimax.io/anthropic"
        );
    }

    #[test]
    fn test_glm_base_url() {
        assert_eq!(
            GlmOverrides::base_url(),
            "https://open.bigmodel.cn/api/paas/v4"
        );
    }

    #[test]
    fn test_minimax_normalize_base_url() {
        assert_eq!(
            MiniMaxOverrides::normalize_base_url("https://api.minimax.io/anthropic/"),
            "https://api.minimax.io/anthropic/v1"
        );
        assert_eq!(
            MiniMaxOverrides::normalize_base_url("https://api.minimax.io"),
            "https://api.minimax.io/anthropic/v1"
        );
    }

    #[test]
    fn test_glm_normalize_base_url() {
        assert_eq!(
            GlmOverrides::normalize_base_url("https://open.bigmodel.cn/api/paas/v4/"),
            "https://open.bigmodel.cn/api/paas/v4"
        );
        assert_eq!(
            GlmOverrides::normalize_base_url("https://open.bigmodel.cn/api/paas"),
            "https://open.bigmodel.cn/api/paas/v4"
        );
    }

    #[test]
    fn test_minimax_auth_header() {
        let header = MiniMaxOverrides::build_auth_header("minimax_key_123");
        assert_eq!(header, "Bearer minimax_key_123");
    }

    #[test]
    fn test_glm_auth_header() {
        let header = GlmOverrides::build_auth_header("glm_key_456");
        assert_eq!(header, "Bearer glm_key_456");
    }

    #[test]
    fn test_get_minimax_overrides() {
        let overrides = get_overrides("minimax").unwrap();
        assert_eq!(overrides.provider_id, "minimax");
        assert!(overrides.base_url.is_some());
        assert!(overrides.auth_format.is_some());
    }

    #[test]
    fn test_get_glm_overrides() {
        let overrides = get_overrides("zhipu").unwrap();
        assert_eq!(overrides.provider_id, "zhipu");
        assert!(overrides.base_url.is_some());
    }

    #[test]
    fn test_get_unknown_provider_overrides() {
        let overrides = get_overrides("unknown_provider");
        assert!(overrides.is_none());
    }

    #[test]
    fn test_normalize_provider_url_minimax() {
        assert_eq!(
            normalize_provider_url("minimax", "https://api.minimax.io"),
            "https://api.minimax.io/anthropic/v1"
        );
    }

    #[test]
    fn test_normalize_provider_url_glm() {
        assert_eq!(
            normalize_provider_url("zhipu", "https://open.bigmodel.cn/api/paas"),
            "https://open.bigmodel.cn/api/paas/v4"
        );
    }

    #[test]
    fn test_normalize_provider_url_unknown() {
        assert_eq!(
            normalize_provider_url("anthropic", "https://api.anthropic.com"),
            "https://api.anthropic.com"
        );
    }
}
