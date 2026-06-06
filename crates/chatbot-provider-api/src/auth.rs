//! Authentication models for provider API.
//!
//! Defines auth credentials, token management, and auth flows.

use serde::{Deserialize, Serialize};

/// Authentication credentials for providers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthCredentials {
    /// API key or token.
    pub api_key: String,
    /// Optional API secret for certain providers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_secret: Option<String>,
    /// Optional organization ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub org_id: Option<String>,
    /// Optional project ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}

impl AuthCredentials {
    /// Create new API key credentials.
    pub fn api_key(key: impl Into<String>) -> Self {
        Self {
            api_key: key.into(),
            api_secret: None,
            org_id: None,
            project_id: None,
        }
    }

    /// Set the API secret.
    pub fn with_secret(mut self, secret: impl Into<String>) -> Self {
        self.api_secret = Some(secret.into());
        self
    }

    /// Set the organization ID.
    pub fn with_org(mut self, org: impl Into<String>) -> Self {
        self.org_id = Some(org.into());
        self
    }

    /// Set the project ID.
    pub fn with_project(mut self, project: impl Into<String>) -> Self {
        self.project_id = Some(project.into());
        self
    }
}

/// Auth token representation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthToken {
    /// The access token.
    pub access_token: String,
    /// Token type (e.g., "Bearer").
    #[serde(default = "default_token_type")]
    pub token_type: String,
    /// Optional expiry timestamp (seconds since epoch).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
}

fn default_token_type() -> String {
    "Bearer".to_string()
}

impl AuthToken {
    /// Create a new auth token.
    pub fn new(access_token: impl Into<String>) -> Self {
        Self {
            access_token: access_token.into(),
            token_type: default_token_type(),
            expires_at: None,
        }
    }

    /// Check if token is expired.
    pub fn is_expired(&self) -> bool {
        if let Some(expiry) = self.expires_at {
            std::time::SystemTime::now()
                .duration_since(std::time::SystemTime::UNIX_EPOCH)
                .map(|now| now.as_secs() >= expiry)
                .unwrap_or(false)
        } else {
            false
        }
    }

    /// Check if token is valid (not expired).
    pub fn is_valid(&self) -> bool {
        !self.is_expired()
    }
}

/// Auth header builder.
pub struct AuthHeaderBuilder {
    credentials: AuthCredentials,
}

impl AuthHeaderBuilder {
    /// Create a new header builder from credentials.
    pub fn new(credentials: AuthCredentials) -> Self {
        Self { credentials }
    }

    /// Build the Authorization header value.
    pub fn build(&self) -> String {
        format!("Bearer {}", self.credentials.api_key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auth_credentials_api_key() {
        let creds = AuthCredentials::api_key("sk-test123");
        assert_eq!(creds.api_key, "sk-test123");
        assert!(creds.api_secret.is_none());
        assert!(creds.org_id.is_none());
    }

    #[test]
    fn test_auth_credentials_with_options() {
        let creds = AuthCredentials::api_key("sk-test")
            .with_secret("secret123")
            .with_org("org-abc")
            .with_project("proj-xyz");

        assert_eq!(creds.api_key, "sk-test");
        assert_eq!(creds.api_secret, Some("secret123".to_string()));
        assert_eq!(creds.org_id, Some("org-abc".to_string()));
        assert_eq!(creds.project_id, Some("proj-xyz".to_string()));
    }

    #[test]
    fn test_auth_token_new() {
        let token = AuthToken::new("token123");
        assert_eq!(token.access_token, "token123");
        assert_eq!(token.token_type, "Bearer");
        assert!(token.expires_at.is_none());
    }

    #[test]
    fn test_auth_token_valid_without_expiry() {
        let token = AuthToken::new("token123");
        assert!(token.is_valid());
        assert!(!token.is_expired());
    }

    #[test]
    fn test_auth_header_builder() {
        let creds = AuthCredentials::api_key("sk-test123");
        let header = AuthHeaderBuilder::new(creds).build();
        assert_eq!(header, "Bearer sk-test123");
    }
}
