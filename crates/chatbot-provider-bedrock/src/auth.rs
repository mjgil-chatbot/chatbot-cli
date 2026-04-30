//! AWS Bedrock authentication bootstrap.

use crate::{AwsRegion, BedrockError, Result};

/// Bedrock authentication bootstrap configuration.
#[derive(Debug, Clone)]
pub struct BedrockAuthConfig {
    /// AWS Access Key ID.
    pub access_key_id: Option<String>,
    /// AWS Secret Access Key.
    pub secret_access_key: Option<String>,
    /// AWS Session Token (for temporary credentials).
    pub session_token: Option<String>,
    /// AWS Region.
    pub region: AwsRegion,
    /// Whether to use SigV4 signing.
    pub use_sigv4: bool,
}

impl Default for BedrockAuthConfig {
    fn default() -> Self {
        Self {
            access_key_id: None,
            secret_access_key: None,
            session_token: None,
            region: AwsRegion::default(),
            use_sigv4: true,
        }
    }
}

/// Auth bootstrap for Bedrock.
pub struct BedrockAuthBootstrap {
    config: BedrockAuthConfig,
}

impl BedrockAuthBootstrap {
    /// Create a new auth bootstrap.
    pub fn new(config: BedrockAuthConfig) -> Self {
        Self { config }
    }

    /// Create with default config.
    pub fn default_config() -> Self {
        Self::new(BedrockAuthConfig::default())
    }

    /// Get the configured region.
    pub fn region(&self) -> &AwsRegion {
        &self.config.region
    }

    /// Check if credentials are available.
    pub fn has_credentials(&self) -> bool {
        self.config.access_key_id.is_some() && self.config.secret_access_key.is_some()
    }

    /// Bootstrap authentication and return updated config.
    pub fn bootstrap(&mut self) -> Result<()> {
        // Check if credentials are available from environment
        if self.config.access_key_id.is_none() {
            // Try to get from environment
            if let Ok(access_key) = std::env::var("AWS_ACCESS_KEY_ID") {
                self.config.access_key_id = Some(access_key);
            }
        }
        if self.config.secret_access_key.is_none() {
            if let Ok(secret) = std::env::var("AWS_SECRET_ACCESS_KEY") {
                self.config.secret_access_key = Some(secret);
            }
        }
        if self.config.session_token.is_none() {
            if let Ok(token) = std::env::var("AWS_SESSION_TOKEN") {
                self.config.session_token = Some(token);
            }
        }

        // Validate credentials if present
        if let (Some(access_key), Some(secret)) =
            (&self.config.access_key_id, &self.config.secret_access_key)
        {
            if access_key.is_empty() {
                return Err(BedrockError::AuthBootstrap(
                    "AWS Access Key ID is empty".to_string(),
                ));
            }
            if secret.is_empty() {
                return Err(BedrockError::AuthBootstrap(
                    "AWS Secret Access Key is empty".to_string(),
                ));
            }
        }

        Ok(())
    }
}

impl Default for BedrockAuthBootstrap {
    fn default() -> Self {
        Self::default_config()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bedrock_auth_config_default() {
        let config = BedrockAuthConfig::default();
        assert!(config.access_key_id.is_none());
        assert!(config.secret_access_key.is_none());
        assert!(config.use_sigv4);
    }

    #[test]
    fn test_bedrock_auth_bootstrap_default() {
        let bootstrap = BedrockAuthBootstrap::default();
        assert!(!bootstrap.has_credentials());
    }

    #[test]
    fn test_bedrock_auth_bootstrap_with_credentials() {
        let config = BedrockAuthConfig {
            access_key_id: Some("AKIAIOSFODNN7EXAMPLE".to_string()),
            secret_access_key: Some("wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".to_string()),
            region: AwsRegion::new("us-west-2"),
            ..Default::default()
        };
        let bootstrap = BedrockAuthBootstrap::new(config.clone());
        assert!(bootstrap.has_credentials());
        assert_eq!(bootstrap.region().as_str(), "us-west-2");
    }
}
