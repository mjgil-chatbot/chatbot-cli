//! Authentication bootstrap for OpenAI-compatible providers.
//!
//! Handles API key validation and auth header construction for OpenRouter, Qwen, etc.

use chatbot_provider_api::auth::{AuthCredentials, AuthHeaderBuilder};

use crate::{OpenAICompatError, Result};

/// Authentication bootstrap for OpenRouter API.
pub struct OpenRouterAuthBootstrap {
    credentials: AuthCredentials,
}

impl OpenRouterAuthBootstrap {
    /// Create from API key.
    pub fn from_api_key(api_key: impl Into<String>) -> Self {
        Self {
            credentials: AuthCredentials::api_key(api_key),
        }
    }

    /// Validate the credentials.
    pub fn validate(&self) -> Result<()> {
        if self.credentials.api_key.is_empty() {
            return Err(OpenAICompatError::AuthBootstrap(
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

/// Authentication bootstrap for Qwen API.
pub struct QwenAuthBootstrap {
    credentials: AuthCredentials,
}

impl QwenAuthBootstrap {
    /// Create from API key.
    pub fn from_api_key(api_key: impl Into<String>) -> Self {
        Self {
            credentials: AuthCredentials::api_key(api_key),
        }
    }

    /// Validate the credentials.
    pub fn validate(&self) -> Result<()> {
        if self.credentials.api_key.is_empty() {
            return Err(OpenAICompatError::AuthBootstrap(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_openrouter_auth_valid_key() {
        let auth = OpenRouterAuthBootstrap::from_api_key("sk-or-12345");
        assert!(auth.validate().is_ok());
    }

    #[test]
    fn test_openrouter_auth_empty_key() {
        let auth = OpenRouterAuthBootstrap::from_api_key("");
        assert!(auth.validate().is_err());
    }

    #[test]
    fn test_openrouter_auth_header() {
        let auth = OpenRouterAuthBootstrap::from_api_key("sk-or-12345");
        assert_eq!(auth.auth_header(), "Bearer sk-or-12345");
    }

    #[test]
    fn test_qwen_auth_valid_key() {
        let auth = QwenAuthBootstrap::from_api_key("qwen-key-12345");
        assert!(auth.validate().is_ok());
    }

    #[test]
    fn test_qwen_auth_empty_key() {
        let auth = QwenAuthBootstrap::from_api_key("");
        assert!(auth.validate().is_err());
    }

    #[test]
    fn test_qwen_auth_header() {
        let auth = QwenAuthBootstrap::from_api_key("qwen-key-12345");
        assert_eq!(auth.auth_header(), "Bearer qwen-key-12345");
    }

    #[test]
    fn test_openrouter_auth_validation_error_message() {
        let auth = OpenRouterAuthBootstrap::from_api_key("");
        let result = auth.validate();
        assert!(result.is_err());
        let err_msg = result.unwrap_err().to_string();
        assert!(err_msg.contains("empty"));
    }

    #[test]
    fn test_qwen_auth_validation_error_message() {
        let auth = QwenAuthBootstrap::from_api_key("");
        let result = auth.validate();
        assert!(result.is_err());
        let err_msg = result.unwrap_err().to_string();
        assert!(err_msg.contains("empty"));
    }

    #[test]
    fn test_auth_api_key_retrieval() {
        let auth = OpenRouterAuthBootstrap::from_api_key("sk-or-v1-abc123");
        assert_eq!(auth.api_key(), "sk-or-v1-abc123");
    }

    #[test]
    fn test_qwen_auth_api_key_retrieval() {
        let auth = QwenAuthBootstrap::from_api_key("qwen-api-key-xyz");
        assert_eq!(auth.api_key(), "qwen-api-key-xyz");
    }

    #[test]
    fn test_auth_header_format_bearer() {
        // Both should produce "Bearer <key>" format
        let or_auth = OpenRouterAuthBootstrap::from_api_key("key123");
        let qwen_auth = QwenAuthBootstrap::from_api_key("key456");

        let or_header = or_auth.auth_header();
        let qwen_header = qwen_auth.auth_header();

        assert!(or_header.starts_with("Bearer "));
        assert!(qwen_header.starts_with("Bearer "));
        assert!(or_header.contains("key123"));
        assert!(qwen_header.contains("key456"));
    }
}
