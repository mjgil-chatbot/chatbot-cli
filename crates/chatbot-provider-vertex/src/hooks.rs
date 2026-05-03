//! Google Cloud Vertex AI provider hooks and configuration overrides.

use serde::{Deserialize, Serialize};

/// Configuration overrides for Vertex AI provider.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VertexConfigOverrides {
    /// Override the project ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// Override the location/region.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// Override the API version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_version: Option<String>,
    /// Custom endpoint URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// Additional custom parameters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_params: Option<serde_json::Value>,
}

/// Vertex AI provider hooks for customization.
#[derive(Debug, Clone, Default)]
pub struct VertexProviderHooks {
    /// Configuration overrides.
    pub config: VertexConfigOverrides,
}

/// Workspace settings for Vertex AI.
#[derive(Debug, Clone, Default)]
pub struct VertexWorkspaceSettings {
    /// Custom project ID.
    pub custom_project_id: Option<String>,
    /// Custom location/region.
    pub custom_location: Option<String>,
    /// Custom API version.
    pub custom_api_version: Option<String>,
}

impl VertexWorkspaceSettings {
    /// Create new workspace settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply workspace settings as config overrides.
    pub fn apply(&self) -> VertexConfigOverrides {
        let mut overrides = VertexConfigOverrides::default();
        if let Some(project_id) = &self.custom_project_id {
            overrides.project_id = Some(project_id.clone());
        }
        if let Some(location) = &self.custom_location {
            overrides.location = Some(location.clone());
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
    fn test_vertex_config_overrides_default() {
        let overrides = VertexConfigOverrides::default();
        assert!(overrides.project_id.is_none());
        assert!(overrides.location.is_none());
        assert!(overrides.api_version.is_none());
    }

    #[test]
    fn test_vertex_provider_hooks_default() {
        let hooks = VertexProviderHooks::default();
        assert!(hooks.config.project_id.is_none());
    }

    #[test]
    fn test_vertex_workspace_settings() {
        let settings = VertexWorkspaceSettings::new();
        let overrides = settings.apply();
        assert!(overrides.project_id.is_none());
        assert!(overrides.location.is_none());
    }

    #[test]
    fn test_vertex_workspace_settings_with_values() {
        let mut settings = VertexWorkspaceSettings::new();
        settings.custom_project_id = Some("my-project".to_string());
        settings.custom_location = Some("us-east1".to_string());
        settings.custom_api_version = Some("v1beta1".to_string());
        let overrides = settings.apply();
        assert_eq!(overrides.project_id, Some("my-project".to_string()));
        assert_eq!(overrides.location, Some("us-east1".to_string()));
        assert_eq!(overrides.api_version, Some("v1beta1".to_string()));
    }
}
