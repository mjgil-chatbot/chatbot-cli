//! AWS Bedrock provider compatibility crate.
//!
//! Owns: request builders, stream parsers, auth bootstraps, resume parsers for
//! AWS Bedrock (Claude models). Must NOT own: transport execution.

pub mod auth;
pub mod hooks;
#[cfg(test)]
mod parity;
pub mod request;
pub mod resume;
pub mod stream;

pub use auth::BedrockAuthBootstrap;
pub use hooks::{BedrockConfigOverrides, BedrockProviderHooks, BedrockWorkspaceSettings};
pub use request::BedrockRequestBuilder;
pub use resume::BedrockResumeParser;
pub use stream::BedrockStreamParser;

use thiserror::Error;

/// Errors that can occur in Bedrock operations.
#[derive(Error, Debug)]
pub enum BedrockError {
    #[error("Request build error: {0}")]
    RequestBuild(String),

    #[error("Stream parse error: {0}")]
    StreamParse(String),

    #[error("Auth bootstrap error: {0}")]
    AuthBootstrap(String),

    #[error("Resume parse error: {0}")]
    ResumeParse(String),

    #[error("AWS region error: {0}")]
    Region(String),
}

/// Result type for Bedrock operations.
pub type Result<T> = std::result::Result<T, BedrockError>;

/// AWS Region for Bedrock endpoints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AwsRegion(String);

impl AwsRegion {
    /// Create a new AWS region.
    pub fn new(region: impl Into<String>) -> Self {
        Self(region.into())
    }

    /// Get the region string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Get the Bedrock endpoint for this region.
    pub fn bedrock_endpoint(&self) -> String {
        format!("bedrock.{}.amazonaws.com", self.0)
    }
}

impl Default for AwsRegion {
    fn default() -> Self {
        Self("us-east-1".to_string())
    }
}

impl std::fmt::Display for AwsRegion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::result::Result<(), std::fmt::Error> {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bedrock_error_display() {
        let err = BedrockError::RequestBuild("bad param".into());
        assert!(err.to_string().contains("Request build error"));
    }

    #[test]
    fn test_bedrock_result_is_ok() {
        let result: Result<i32> = Ok(42);
        assert!(result.is_ok());
    }

    #[test]
    fn test_bedrock_result_is_err() {
        let result: Result<i32> = Err(BedrockError::StreamParse("parse failed".into()));
        assert!(result.is_err());
    }

    #[test]
    fn test_aws_region_default() {
        let region = AwsRegion::default();
        assert_eq!(region.as_str(), "us-east-1");
    }

    #[test]
    fn test_aws_region_bedrock_endpoint() {
        let region = AwsRegion::new("eu-west-1");
        assert_eq!(region.bedrock_endpoint(), "bedrock.eu-west-1.amazonaws.com");
    }

    #[test]
    fn test_aws_region_display() {
        let region = AwsRegion::new("us-west-2");
        assert_eq!(format!("{}", region), "us-west-2");
    }
}
