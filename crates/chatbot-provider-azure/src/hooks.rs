//! Azure OpenAI provider hooks and configuration overrides.

use serde::{Deserialize, Serialize};

/// Configuration overrides for Azure OpenAI provider.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AzureConfigOverrides {
    /// Override the endpoint URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// Override the API version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_version: Option<String>,
    /// Custom deployment name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
    /// Additional custom parameters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_params: Option<serde_json::Value>,
}

/// Azure OpenAI provider hooks for customization.
#[derive(Debug, Clone, Default)]
pub struct AzureProviderHooks {
    /// Configuration overrides.
    pub config: AzureConfigOverrides,
}

/// Workspace settings for Azure OpenAI.
#[derive(Debug, Clone, Default)]
pub struct AzureWorkspaceSettings {
    /// Custom endpoint to use.
    pub custom_endpoint: Option<String>,
    /// Custom API version to use.
    pub custom_api_version: Option<String>,
}

impl AzureWorkspaceSettings {
    /// Create new workspace settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply workspace settings as config overrides.
    pub fn apply(&self) -> AzureConfigOverrides {
        let mut overrides = AzureConfigOverrides::default();
        if let Some(endpoint) = &self.custom_endpoint {
            overrides.endpoint = Some(endpoint.clone());
        }
        if let Some(api_version) = &self.custom_api_version {
            overrides.api_version = Some(api_version.clone());
        }
        overrides
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_azure_config_overrides_default() {
        let overrides = AzureConfigOverrides::default();
        assert!(overrides.endpoint.is_none());
        assert!(overrides.api_version.is_none());
    }

    #[test]
    fn test_azure_provider_hooks_default() {
        let hooks = AzureProviderHooks::default();
        assert!(hooks.config.endpoint.is_none());
    }

    #[test]
    fn test_azure_workspace_settings() {
        let settings = AzureWorkspaceSettings::new();
        let overrides = settings.apply();
        assert!(overrides.endpoint.is_none());
        assert!(overrides.api_version.is_none());
    }

    #[test]
    fn test_azure_workspace_settings_with_values() {
        let mut settings = AzureWorkspaceSettings::new();
        settings.custom_endpoint = Some("https://custom.azure.com".to_string());
        settings.custom_api_version = Some("2024-05-01".to_string());
        let overrides = settings.apply();
        assert_eq!(
            overrides.endpoint,
            Some("https://custom.azure.com".to_string())
        );
        assert_eq!(overrides.api_version, Some("2024-05-01".to_string()));
    }
}
