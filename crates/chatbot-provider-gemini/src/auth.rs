//! Authentication bootstrap for Gemini provider.
//!
//! Handles API key validation and auth header construction for Gemini.

use chatbot_provider_api::auth::AuthCredentials;

use crate::{GeminiError, Result};

/// Authentication bootstrap for Gemini API.
pub struct GeminiAuthBootstrap {
    credentials: AuthCredentials,
}

impl GeminiAuthBootstrap {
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
            return Err(GeminiError::AuthBootstrap("API key is empty".to_string()));
        }
        Ok(())
    }

    /// Build the API key query parameter.
    pub fn api_key_param(&self) -> String {
        format!("key={}", self.credentials.api_key)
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
    fn test_gemini_auth_bootstrap_valid_key() {
        let auth = GeminiAuthBootstrap::from_api_key("AIza1234567890abcdef");
        assert!(auth.validate().is_ok());
    }

    #[test]
    fn test_gemini_auth_bootstrap_empty_key() {
        let auth = GeminiAuthBootstrap::from_api_key("");
        assert!(auth.validate().is_err());
    }

    #[test]
    fn test_gemini_auth_api_key_param() {
        let auth = GeminiAuthBootstrap::from_api_key("AIza1234567890abcdef");
        assert_eq!(auth.api_key_param(), "key=AIza1234567890abcdef");
    }

    #[test]
    fn test_gemini_auth_api_key() {
        let auth = GeminiAuthBootstrap::from_api_key("AIza1234567890abcdef");
        assert_eq!(auth.api_key(), "AIza1234567890abcdef");
    }

    #[test]
    fn test_gemini_auth_bootstrap_from_credentials() {
        use chatbot_provider_api::auth::AuthCredentials;
        let credentials = AuthCredentials::api_key("test_key_123");
        let auth = GeminiAuthBootstrap::from_credentials(credentials);
        assert!(auth.validate().is_ok());
        assert_eq!(auth.api_key(), "test_key_123");
    }

    #[test]
    fn test_gemini_auth_validation_error_message() {
        let auth = GeminiAuthBootstrap::from_api_key("");
        let result = auth.validate();
        assert!(result.is_err());
        let err_msg = result.unwrap_err().to_string();
        assert!(err_msg.contains("empty"));
    }

    #[test]
    fn test_gemini_auth_api_key_param_format() {
        let auth = GeminiAuthBootstrap::from_api_key("my_test_key");
        let param = auth.api_key_param();
        assert!(param.starts_with("key="));
        assert!(param.contains("my_test_key"));
    }

    #[test]
    fn test_gemini_auth_different_key_formats() {
        // Gemini keys often start with AIza
        let auth1 = GeminiAuthBootstrap::from_api_key("AIzaSyD...");
        assert!(auth1.validate().is_ok());

        // But any non-empty key should work for the API
        let auth2 = GeminiAuthBootstrap::from_api_key("abc123def456");
        assert!(auth2.validate().is_ok());
    }
}
