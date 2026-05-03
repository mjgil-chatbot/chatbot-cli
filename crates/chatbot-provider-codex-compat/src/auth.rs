//! Authentication bootstrap for Codex-family providers.
//!
//! Handles API key validation and auth header construction for Codex and Nvidia.

use chatbot_provider_api::auth::{AuthCredentials, AuthHeaderBuilder};

use crate::{CodexCompatError, Result};

/// Authentication bootstrap for Codex (Azure OpenAI).
pub struct CodexAuthBootstrap {
    credentials: AuthCredentials,
}

impl CodexAuthBootstrap {
    /// Create from API key.
    pub fn from_api_key(api_key: impl Into<String>) -> Self {
        Self {
            credentials: AuthCredentials::api_key(api_key),
        }
    }

    /// Create from credentials.
    pub fn from_credentials(credentials: AuthCredentials) -> Self {
        Self { credentials }
    }

    /// Validate the credentials.
    pub fn validate(&self) -> Result<()> {
        if self.credentials.api_key.is_empty() {
            return Err(CodexCompatError::AuthBootstrap(
                "API key is empty".to_string(),
            ));
        }
        Ok(())
    }

    /// Build the Authorization header.
    pub fn auth_header(&self) -> String {
        AuthHeaderBuilder::new(self.credentials.clone()).build()
    }

    /// Get the API key.
    pub fn api_key(&self) -> &str {
        &self.credentials.api_key
    }
}

/// Authentication bootstrap for Nvidia API.
pub struct NvidiaAuthBootstrap {
    credentials: AuthCredentials,
}

impl NvidiaAuthBootstrap {
    /// Create from API key.
    pub fn from_api_key(api_key: impl Into<String>) -> Self {
        Self {
            credentials: AuthCredentials::api_key(api_key),
        }
    }

    /// Validate the credentials.
    pub fn validate(&self) -> Result<()> {
        if self.credentials.api_key.is_empty() {
            return Err(CodexCompatError::AuthBootstrap(
                "API key is empty".to_string(),
            ));
        }
        Ok(())
    }

    /// Build the Authorization header.
    pub fn auth_header(&self) -> String {
        format!("Bearer {}", self.credentials.api_key)
    }

    /// Get the API key.
    pub fn api_key(&self) -> &str {
        &self.credentials.api_key
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_codex_auth_bootstrap_valid_key() {
        let auth = CodexAuthBootstrap::from_api_key("sk-codex-12345");
        assert!(auth.validate().is_ok());
    }

    #[test]
    fn test_codex_auth_bootstrap_empty_key() {
        let auth = CodexAuthBootstrap::from_api_key("");
        assert!(auth.validate().is_err());
    }

    #[test]
    fn test_codex_auth_header() {
        let auth = CodexAuthBootstrap::from_api_key("sk-codex-12345");
        assert_eq!(auth.auth_header(), "Bearer sk-codex-12345");
    }

    #[test]
    fn test_nvidia_auth_bootstrap_valid_key() {
        let auth = NvidiaAuthBootstrap::from_api_key("nvapi-key-12345");
        assert!(auth.validate().is_ok());
    }

    #[test]
    fn test_nvidia_auth_bootstrap_empty_key() {
        let auth = NvidiaAuthBootstrap::from_api_key("");
        assert!(auth.validate().is_err());
    }

    #[test]
    fn test_nvidia_auth_header() {
        let auth = NvidiaAuthBootstrap::from_api_key("nvapi-key-12345");
        assert_eq!(auth.auth_header(), "Bearer nvapi-key-12345");
    }
}
