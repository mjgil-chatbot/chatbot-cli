//! Google Cloud Vertex AI authentication bootstrap.

use crate::{Result, VertexApiVersion, VertexError};

/// Vertex AI authentication bootstrap configuration.
#[derive(Debug, Clone, Default)]
pub struct VertexAuthConfig {
    /// GCP project ID.
    pub project_id: Option<String>,
    /// GCP region/location.
    pub location: Option<String>,
    /// OAuth access token.
    pub access_token: Option<String>,
    /// OAuth refresh token.
    pub refresh_token: Option<String>,
    /// Service account JSON key path.
    pub service_account_path: Option<String>,
    /// GCP credentials JSON string.
    pub credentials_json: Option<String>,
    /// API version.
    pub api_version: VertexApiVersion,
}

/// Auth bootstrap for Vertex AI.
pub struct VertexAuthBootstrap {
    config: VertexAuthConfig,
}

impl VertexAuthBootstrap {
    /// Create a new auth bootstrap.
    pub fn new(config: VertexAuthConfig) -> Self {
        Self { config }
    }

    /// Create with default config.
    pub fn default_config() -> Self {
        Self::new(VertexAuthConfig::default())
    }

    /// Get the project ID.
    pub fn project_id(&self) -> Option<&str> {
        self.config.project_id.as_deref()
    }

    /// Get the location.
    pub fn location(&self) -> Option<&str> {
        self.config.location.as_deref()
    }

    /// Get the configured API version.
    pub fn api_version(&self) -> &VertexApiVersion {
        &self.config.api_version
    }

    /// Check if credentials are available.
    pub fn has_credentials(&self) -> bool {
        self.config.access_token.is_some()
            || self.config.service_account_path.is_some()
            || self.config.credentials_json.is_some()
    }

    /// Check if project and location are configured.
    pub fn has_project_and_location(&self) -> bool {
        self.config.project_id.is_some() && self.config.location.is_some()
    }

    /// Bootstrap authentication and return updated config.
    pub fn bootstrap(&mut self) -> Result<()> {
        // Try to get from environment variables
        if self.config.project_id.is_none() {
            if let Ok(project) = std::env::var("GCP_PROJECT_ID") {
                self.config.project_id = Some(project);
            } else if let Ok(project) = std::env::var("GOOGLE_CLOUD_PROJECT") {
                self.config.project_id = Some(project);
            }
        }

        if self.config.location.is_none() {
            if let Ok(location) = std::env::var("GCP_LOCATION") {
                self.config.location = Some(location);
            } else if let Ok(location) = std::env::var("GOOGLE_CLOUD_REGION") {
                self.config.location = Some(location);
            } else if let Ok(location) = std::env::var("VERTEX_LOCATION") {
                self.config.location = Some(location);
            }
        }

        if self.config.access_token.is_none() {
            if let Ok(token) = std::env::var("GCP_ACCESS_TOKEN") {
                self.config.access_token = Some(token);
            }
        }

        if self.config.service_account_path.is_none() {
            if let Ok(path) = std::env::var("GOOGLE_APPLICATION_CREDENTIALS") {
                self.config.service_account_path = Some(path);
            }
        }

        // Validate that we have required configuration
        if !self.has_credentials() {
            return Err(VertexError::AuthBootstrap(
                "No GCP credentials found. Set GOOGLE_APPLICATION_CREDENTIALS, GCP_ACCESS_TOKEN, or GCP_PROJECT_ID+GCP_LOCATION".to_string(),
            ));
        }

        Ok(())
    }

    /// Get the full Vertex AI endpoint URL for a model.
    pub fn get_endpoint_url(&self, model: &str) -> Result<String> {
        let project_id =
            self.config.project_id.as_ref().ok_or_else(|| {
                VertexError::ProjectLocation("No project ID configured".to_string())
            })?;
        let location =
            self.config.location.as_ref().ok_or_else(|| {
                VertexError::ProjectLocation("No location configured".to_string())
            })?;

        let api_ver = self.config.api_version.as_str();

        Ok(format!(
            "https://{location}-aiplatform.googleapis.com/{api_ver}/projects/{project_id}/locations/{location}/publishers/google/models/{model}:predictStream",
            location = location,
            api_ver = api_ver,
            project_id = project_id,
            model = model
        ))
    }

    /// Get the Vertex AI endpoint prefix (for predict).
    pub fn get_predict_endpoint(&self) -> Result<String> {
        let project_id =
            self.config.project_id.as_ref().ok_or_else(|| {
                VertexError::ProjectLocation("No project ID configured".to_string())
            })?;
        let location =
            self.config.location.as_ref().ok_or_else(|| {
                VertexError::ProjectLocation("No location configured".to_string())
            })?;

        let api_ver = self.config.api_version.as_str();

        Ok(format!(
            "https://{location}-aiplatform.googleapis.com/{api_ver}/projects/{project_id}/locations/{location}/publishers/google/models",
            location = location,
            api_ver = api_ver,
            project_id = project_id
        ))
    }
}

impl Default for VertexAuthBootstrap {
    fn default() -> Self {
        Self::default_config()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vertex_auth_config_default() {
        let config = VertexAuthConfig::default();
        assert!(config.project_id.is_none());
        assert!(config.location.is_none());
        assert!(config.access_token.is_none());
        assert!(config.api_version.as_str() == "v1");
    }

    #[test]
    fn test_vertex_auth_bootstrap_default() {
        let bootstrap = VertexAuthBootstrap::default();
        assert!(!bootstrap.has_credentials());
        assert!(!bootstrap.has_project_and_location());
    }

    #[test]
    fn test_vertex_auth_bootstrap_with_access_token() {
        let config = VertexAuthConfig {
            access_token: Some("test-token".to_string()),
            project_id: Some("test-project".to_string()),
            location: Some("us-central1".to_string()),
            api_version: VertexApiVersion::default(),
            ..Default::default()
        };
        let bootstrap = VertexAuthBootstrap::new(config);
        assert!(bootstrap.has_credentials());
        assert!(bootstrap.has_project_and_location());
    }

    #[test]
    fn test_vertex_auth_bootstrap_with_service_account() {
        let config = VertexAuthConfig {
            service_account_path: Some("/path/to/sa.json".to_string()),
            project_id: Some("test-project".to_string()),
            location: Some("us-east1".to_string()),
            ..Default::default()
        };
        let bootstrap = VertexAuthBootstrap::new(config);
        assert!(bootstrap.has_credentials());
        assert!(bootstrap.has_project_and_location());
    }

    #[test]
    fn test_get_endpoint_url() {
        let mut bootstrap = VertexAuthBootstrap::default();
        bootstrap.config.project_id = Some("my-project".to_string());
        bootstrap.config.location = Some("us-central1".to_string());
        let url = bootstrap.get_endpoint_url("gemini-1.5-pro");
        assert!(url.is_ok());
        let url_str = url.unwrap();
        assert!(url_str.contains("us-central1"));
        assert!(url_str.contains("my-project"));
        assert!(url_str.contains("gemini-1.5-pro"));
    }

    #[test]
    fn test_get_endpoint_url_no_project() {
        let bootstrap = VertexAuthBootstrap::default();
        let url = bootstrap.get_endpoint_url("gemini-1.5-pro");
        assert!(url.is_err());
    }

    #[test]
    fn test_get_predict_endpoint() {
        let mut bootstrap = VertexAuthBootstrap::default();
        bootstrap.config.project_id = Some("my-project".to_string());
        bootstrap.config.location = Some("us-central1".to_string());
        let url = bootstrap.get_predict_endpoint();
        assert!(url.is_ok());
        let url_str = url.unwrap();
        assert!(url_str.contains("us-central1"));
        assert!(url_str.contains("my-project"));
        assert!(url_str.contains("publishers/google/models"));
    }
}
