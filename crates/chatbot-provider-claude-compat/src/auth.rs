//! Authentication bootstrap for Claude-family providers.
//!
//! Handles API key validation and auth header construction for Claude, MiniMax, and GLM.

use chatbot_provider_api::auth::{AuthCredentials, AuthHeaderBuilder};

use crate::{ClaudeCompatError, Result};

/// Authentication bootstrap for Claude API.
pub struct ClaudeAuthBootstrap {
    credentials: AuthCredentials,
}

impl ClaudeAuthBootstrap {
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
            return Err(ClaudeCompatError::AuthBootstrap(
                "API key is empty".to_string(),
            ));
        }

        // Claude API keys typically start with "sk-" or "anthropic-"
        let key = &self.credentials.api_key;
        if !key.starts_with("sk-") && !key.starts_with("anthropic-") {
            return Err(ClaudeCompatError::AuthBootstrap(
                "Invalid Claude API key format: key should start with 'sk-' or 'anthropic-'"
                    .to_string(),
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

/// MiniMax authentication bootstrap.
pub struct MiniMaxAuthBootstrap {
    credentials: AuthCredentials,
}

impl MiniMaxAuthBootstrap {
    /// Create from API key.
    pub fn from_api_key(api_key: impl Into<String>) -> Self {
        Self {
            credentials: AuthCredentials::api_key(api_key),
        }
    }

    /// Validate the credentials.
    pub fn validate(&self) -> Result<()> {
        if self.credentials.api_key.is_empty() {
            return Err(ClaudeCompatError::AuthBootstrap(
                "API key is empty".to_string(),
            ));
        }
        Ok(())
    }

    /// Build the Authorization header.
    pub fn auth_header(&self) -> String {
        format!("Bearer {}", self.credentials.api_key)
    }
}

/// GLM (Zhipu) authentication bootstrap.
pub struct GlmAuthBootstrap {
    credentials: AuthCredentials,
}

impl GlmAuthBootstrap {
    /// Create from API key.
    pub fn from_api_key(api_key: impl Into<String>) -> Self {
        Self {
            credentials: AuthCredentials::api_key(api_key),
        }
    }

    /// Validate the credentials.
    pub fn validate(&self) -> Result<()> {
        if self.credentials.api_key.is_empty() {
            return Err(ClaudeCompatError::AuthBootstrap(
                "API key is empty".to_string(),
            ));
        }
        Ok(())
    }

    /// Build the Authorization header.
    pub fn auth_header(&self) -> String {
        format!("Bearer {}", self.credentials.api_key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_claude_auth_bootstrap_valid_key() {
        let auth = ClaudeAuthBootstrap::from_api_key("sk-ant-12345");
        assert!(auth.validate().is_ok());
    }

    #[test]
    fn test_claude_auth_bootstrap_invalid_key() {
        let auth = ClaudeAuthBootstrap::from_api_key("invalid_key");
        assert!(auth.validate().is_err());
    }

    #[test]
    fn test_claude_auth_bootstrap_empty_key() {
        let auth = ClaudeAuthBootstrap::from_api_key("");
        assert!(auth.validate().is_err());
    }

    #[test]
    fn test_claude_auth_header() {
        let auth = ClaudeAuthBootstrap::from_api_key("sk-ant-12345");
        assert_eq!(auth.auth_header(), "Bearer sk-ant-12345");
    }

    #[test]
    fn test_minimax_auth_bootstrap() {
        let auth = MiniMaxAuthBootstrap::from_api_key("minimax-key-123");
        assert!(auth.validate().is_ok());
        assert_eq!(auth.auth_header(), "Bearer minimax-key-123");
    }

    #[test]
    fn test_glm_auth_bootstrap() {
        let auth = GlmAuthBootstrap::from_api_key("glm-key-456");
        assert!(auth.validate().is_ok());
        assert_eq!(auth.auth_header(), "Bearer glm-key-456");
    }

    #[test]
    fn test_minimax_auth_bootstrap_empty_key() {
        let auth = MiniMaxAuthBootstrap::from_api_key("");
        assert!(auth.validate().is_err());
    }

    #[test]
    fn test_glm_auth_bootstrap_empty_key() {
        let auth = GlmAuthBootstrap::from_api_key("");
        assert!(auth.validate().is_err());
    }

    #[test]
    fn test_auth_bootstrap_missing_credentials_reporting() {
        // When key is missing/empty, validate returns specific error
        let auth = ClaudeAuthBootstrap::from_api_key("");
        let result = auth.validate();
        assert!(result.is_err());
        let err_msg = result.unwrap_err().to_string();
        assert!(err_msg.contains("empty") || err_msg.contains("Invalid"));
    }

    #[test]
    fn test_auth_status_check() {
        // Test that we can check auth status via validate
        let valid_auth = ClaudeAuthBootstrap::from_api_key("sk-ant-12345");
        assert!(valid_auth.validate().is_ok());

        let invalid_auth = ClaudeAuthBootstrap::from_api_key("");
        assert!(invalid_auth.validate().is_err());
    }

    #[test]
    fn test_minimax_key_auth_header_format() {
        let auth = MiniMaxAuthBootstrap::from_api_key("minimax_test_key_abc123");
        let header = auth.auth_header();
        assert!(header.starts_with("Bearer "));
        assert!(header.contains("minimax_test_key_abc123"));
    }

    #[test]
    fn test_glm_key_auth_header_format() {
        let auth = GlmAuthBootstrap::from_api_key("glm_test_key_xyz789");
        let header = auth.auth_header();
        assert!(header.starts_with("Bearer "));
        assert!(header.contains("glm_test_key_xyz789"));
    }
}
