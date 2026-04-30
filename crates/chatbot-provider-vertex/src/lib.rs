//! Google Cloud Vertex AI provider compatibility crate.
//!
//! Owns: auth bootstraps, request builders, stream parsers, resume
//! parsers for Vertex AI. Must NOT own: transport execution.

pub mod auth;
pub mod hooks;
#[cfg(test)]
mod parity;
pub mod request;
pub mod resume;
pub mod stream;

pub use auth::VertexAuthBootstrap;
pub use hooks::{VertexConfigOverrides, VertexProviderHooks, VertexWorkspaceSettings};
pub use request::VertexRequestBuilder;
pub use resume::VertexResumeParser;
pub use stream::VertexStreamParser;

use thiserror::Error;

/// Errors that can occur in Vertex operations.
#[derive(Error, Debug)]
pub enum VertexError {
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

    #[error("Project/Location error: {0}")]
    ProjectLocation(String),
}

/// Result type for Vertex operations.
pub type Result<T> = std::result::Result<T, VertexError>;

/// Vertex AI API version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VertexApiVersion(String);

impl VertexApiVersion {
    /// Create a new API version.
    pub fn new(version: impl Into<String>) -> Self {
        Self(version.into())
    }

    /// Get the API version string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Get the default API version (v1).
    pub fn default_version() -> Self {
        Self("v1".to_string())
    }
}

impl Default for VertexApiVersion {
    fn default() -> Self {
        Self::default_version()
    }
}

impl std::fmt::Display for VertexApiVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::result::Result<(), std::fmt::Error> {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vertex_error_display() {
        let err = VertexError::RequestBuild("bad param".into());
        assert!(err.to_string().contains("Request build error"));
    }

    #[test]
    fn test_vertex_result_is_ok() {
        let result: Result<i32> = Ok(42);
        assert!(result.is_ok());
    }

    #[test]
    fn test_vertex_result_is_err() {
        let result: Result<i32> = Err(VertexError::StreamParse("parse failed".into()));
        assert!(result.is_err());
    }

    #[test]
    fn test_vertex_api_version_default() {
        let version = VertexApiVersion::default();
        assert_eq!(version.as_str(), "v1");
    }

    #[test]
    fn test_vertex_api_version_display() {
        let version = VertexApiVersion::new("v1beta1");
        assert_eq!(format!("{}", version), "v1beta1");
    }
}
