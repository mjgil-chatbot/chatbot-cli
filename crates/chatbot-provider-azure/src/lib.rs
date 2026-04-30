//! Azure OpenAI provider compatibility crate.
//!
//! Owns: request builders, stream parsers, auth bootstraps, resume parsers for
//! Azure OpenAI. Must NOT own: transport execution.

pub mod auth;
pub mod hooks;
#[cfg(test)]
mod parity;
pub mod request;
pub mod resume;
pub mod stream;

pub use auth::AzureAuthBootstrap;
pub use hooks::{AzureConfigOverrides, AzureProviderHooks, AzureWorkspaceSettings};
pub use request::AzureRequestBuilder;
pub use resume::AzureResumeParser;
pub use stream::AzureStreamParser;

use thiserror::Error;

/// Errors that can occur in Azure operations.
#[derive(Error, Debug)]
pub enum AzureError {
    #[error("Request build error: {0}")]
    RequestBuild(String),

    #[error("Stream parse error: {0}")]
    StreamParse(String),

    #[error("Auth bootstrap error: {0}")]
    AuthBootstrap(String),

    #[error("Resume parse error: {0}")]
    ResumeParse(String),

    #[error("API endpoint error: {0}")]
    Endpoint(String),

    #[error("Deployment error: {0}")]
    Deployment(String),
}

/// Result type for Azure operations.
pub type Result<T> = std::result::Result<T, AzureError>;

/// Azure OpenAI API version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AzureApiVersion(String);

impl AzureApiVersion {
    /// Create a new API version.
    pub fn new(version: impl Into<String>) -> Self {
        Self(version.into())
    }

    /// Get the API version string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Get the default API version (2024-02-01).
    pub fn default_version() -> Self {
        Self("2024-02-01".to_string())
    }
}

impl Default for AzureApiVersion {
    fn default() -> Self {
        Self::default_version()
    }
}

impl std::fmt::Display for AzureApiVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::result::Result<(), std::fmt::Error> {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_azure_error_display() {
        let err = AzureError::RequestBuild("bad param".into());
        assert!(err.to_string().contains("Request build error"));
    }

    #[test]
    fn test_azure_result_is_ok() {
        let result: Result<i32> = Ok(42);
        assert!(result.is_ok());
    }

    #[test]
    fn test_azure_result_is_err() {
        let result: Result<i32> = Err(AzureError::StreamParse("parse failed".into()));
        assert!(result.is_err());
    }

    #[test]
    fn test_azure_api_version_default() {
        let version = AzureApiVersion::default();
        assert_eq!(version.as_str(), "2024-02-01");
    }

    #[test]
    fn test_azure_api_version_display() {
        let version = AzureApiVersion::new("2024-05-01");
        assert_eq!(format!("{}", version), "2024-05-01");
    }
}
