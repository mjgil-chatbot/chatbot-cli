//! Azure OpenAI authentication bootstrap.

use crate::{AzureApiVersion, AzureError, Result};

/// Azure authentication bootstrap configuration.
#[derive(Debug, Clone, Default)]
pub struct AzureAuthConfig {
    /// Azure OpenAI endpoint.
    pub endpoint: Option<String>,
    /// Azure AD token.
    pub ad_token: Option<String>,
    /// API key (alternative to AD token).
    pub api_key: Option<String>,
    /// Azure AD tenant ID.
    pub tenant_id: Option<String>,
    /// Azure resource name.
    pub resource: Option<String>,
    /// API version.
    pub api_version: AzureApiVersion,
}

/// Auth bootstrap for Azure OpenAI.
pub struct AzureAuthBootstrap {
    config: AzureAuthConfig,
}

impl AzureAuthBootstrap {
    /// Create a new auth bootstrap.
    pub fn new(config: AzureAuthConfig) -> Self {
        Self { config }
    }

    /// Create with default config.
    pub fn default_config() -> Self {
        Self::new(AzureAuthConfig::default())
    }

    /// Get the configured endpoint.
    pub fn endpoint(&self) -> Option<&str> {
        self.config.endpoint.as_deref()
    }

    /// Get the configured API version.
    pub fn api_version(&self) -> &AzureApiVersion {
        &self.config.api_version
    }

    /// Check if credentials are available.
    pub fn has_credentials(&self) -> bool {
        self.config.ad_token.is_some()
            || (self.config.api_key.is_some() && self.config.resource.is_some())
    }

    /// Bootstrap authentication and return updated config.
    pub fn bootstrap(&mut self) -> Result<()> {
        // Try to get from environment variables
        if self.config.endpoint.is_none() {
            if let Ok(endpoint) = std::env::var("AZURE_OPENAI_ENDPOINT") {
                self.config.endpoint = Some(endpoint);
            }
        }
        if self.config.ad_token.is_none() {
            if let Ok(token) = std::env::var("AZURE_AD_TOKEN") {
                self.config.ad_token = Some(token);
            }
        }
        if self.config.api_key.is_none() {
            if let Ok(key) = std::env::var("AZURE_OPENAI_API_KEY") {
                self.config.api_key = Some(key);
            }
        }
        if self.config.resource.is_none() {
            if let Ok(resource) = std::env::var("AZURE_OPENAI_RESOURCE") {
                self.config.resource = Some(resource);
            }
        }
        if self.config.tenant_id.is_none() {
            if let Ok(tenant) = std::env::var("AZURE_TENANT_ID") {
                self.config.tenant_id = Some(tenant);
            }
        }

        // Validate that we have at least one valid auth method
        let has_ad_token = self.config.ad_token.is_some();
        let has_api_key = self.config.api_key.is_some() && self.config.resource.is_some();

        if !has_ad_token && !has_api_key {
            return Err(AzureError::AuthBootstrap(
                "No Azure credentials found. Set AZURE_AD_TOKEN or AZURE_OPENAI_API_KEY + AZURE_OPENAI_RESOURCE".to_string(),
            ));
        }

        Ok(())
    }

    /// Get the full Azure OpenAI URL for a deployment.
    pub fn get_deployment_url(&self, deployment: &str) -> Result<String> {
        let endpoint = self
            .config
            .endpoint
            .as_ref()
            .ok_or_else(|| AzureError::Endpoint("No endpoint configured".to_string()))?;

        let base = endpoint.trim_end_matches('/');
        let api_ver = self.config.api_version.as_str();

        Ok(format!(
            "{}/openai/deployments/{}/chat/completions?api-version={}",
            base, deployment, api_ver
        ))
    }
}

impl Default for AzureAuthBootstrap {
    fn default() -> Self {
        Self::default_config()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_azure_auth_config_default() {
        let config = AzureAuthConfig::default();
        assert!(config.endpoint.is_none());
        assert!(config.ad_token.is_none());
        assert!(config.api_key.is_none());
        assert!(config.api_version.as_str() == "2024-02-01");
    }

    #[test]
    fn test_azure_auth_bootstrap_default() {
        let bootstrap = AzureAuthBootstrap::default();
        assert!(!bootstrap.has_credentials());
    }

    #[test]
    fn test_azure_auth_bootstrap_with_ad_token() {
        let config = AzureAuthConfig {
            ad_token: Some("test-token".to_string()),
            endpoint: Some("https://test.openai.azure.com".to_string()),
            api_version: AzureApiVersion::default(),
            ..Default::default()
        };
        let bootstrap = AzureAuthBootstrap::new(config.clone());
        assert!(bootstrap.has_credentials());
    }

    #[test]
    fn test_azure_auth_bootstrap_with_api_key() {
        let config = AzureAuthConfig {
            api_key: Some("test-key".to_string()),
            resource: Some("test-resource".to_string()),
            endpoint: Some("https://test.openai.azure.com".to_string()),
            ..Default::default()
        };
        let bootstrap = AzureAuthBootstrap::new(config.clone());
        assert!(bootstrap.has_credentials());
    }

    #[test]
    fn test_get_deployment_url() {
        let mut bootstrap = AzureAuthBootstrap::default();
        bootstrap.config.endpoint = Some("https://test.openai.azure.com".to_string());
        let url = bootstrap.get_deployment_url("gpt-4");
        assert!(url.is_ok());
        let url_str = url.unwrap();
        assert!(url_str.contains("gpt-4"));
        assert!(url_str.contains("api-version="));
    }

    #[test]
    fn test_get_deployment_url_no_endpoint() {
        let bootstrap = AzureAuthBootstrap::default();
        let url = bootstrap.get_deployment_url("gpt-4");
        assert!(url.is_err());
    }
}
