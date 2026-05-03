//! Bedrock provider hooks and configuration overrides.

use serde::{Deserialize, Serialize};

/// Configuration overrides for Bedrock provider.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BedrockConfigOverrides {
    /// Override the endpoint URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// Override the region.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// Custom inference profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inference_profile: Option<String>,
    /// Additional custom parameters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_params: Option<serde_json::Value>,
}

/// Bedrock provider hooks for customization.
#[derive(Debug, Clone, Default)]
pub struct BedrockProviderHooks {
    /// Configuration overrides.
    pub config: BedrockConfigOverrides,
}

/// Workspace settings for Bedrock.
#[derive(Debug, Clone, Default)]
pub struct BedrockWorkspaceSettings {
    /// Custom endpoint to use.
    pub custom_endpoint: Option<String>,
    /// Custom region to use.
    pub custom_region: Option<String>,
}

impl BedrockWorkspaceSettings {
    /// Create new workspace settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply workspace settings as config overrides.
    pub fn apply(&self) -> BedrockConfigOverrides {
        let mut overrides = BedrockConfigOverrides::default();
        if let Some(endpoint) = &self.custom_endpoint {
            overrides.endpoint = Some(endpoint.clone());
        }
        if let Some(region) = &self.custom_region {
            overrides.region = Some(region.clone());
        }
        overrides
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bedrock_config_overrides_default() {
        let overrides = BedrockConfigOverrides::default();
        assert!(overrides.endpoint.is_none());
        assert!(overrides.region.is_none());
    }

    #[test]
    fn test_bedrock_provider_hooks_default() {
        let hooks = BedrockProviderHooks::default();
        assert!(hooks.config.endpoint.is_none());
    }

    #[test]
    fn test_bedrock_workspace_settings() {
        let settings = BedrockWorkspaceSettings::new();
        let overrides = settings.apply();
        assert!(overrides.endpoint.is_none());
        assert!(overrides.region.is_none());
    }

    #[test]
    fn test_bedrock_workspace_settings_with_values() {
        let mut settings = BedrockWorkspaceSettings::new();
        settings.custom_endpoint = Some("https://custom.endpoint.com".to_string());
        settings.custom_region = Some("eu-central-1".to_string());
        let overrides = settings.apply();
        assert_eq!(
            overrides.endpoint,
            Some("https://custom.endpoint.com".to_string())
        );
        assert_eq!(overrides.region, Some("eu-central-1".to_string()));
    }
}
