//! Gemini provider compatibility crate.
//!
//! Owns: request builders, stream parsers, auth bootstraps, resume parsers for
//! Google Gemini. Must NOT own: transport execution.

pub mod auth;
pub mod hooks;
#[cfg(test)]
mod parity;
pub mod request;
pub mod resume;
pub mod stream;

pub use auth::GeminiAuthBootstrap;
pub use hooks::{GeminiConfigOverrides, GeminiProviderHooks, GeminiWorkspaceSettings};
pub use request::GeminiRequestBuilder;
pub use resume::GeminiResumeParser;
pub use stream::GeminiStreamParser;

use thiserror::Error;

/// Errors that can occur in Gemini operations.
#[derive(Error, Debug)]
pub enum GeminiError {
    #[error("Request build error: {0}")]
    RequestBuild(String),

    #[error("Stream parse error: {0}")]
    StreamParse(String),

    #[error("Auth bootstrap error: {0}")]
    AuthBootstrap(String),

    #[error("Resume parse error: {0}")]
    ResumeParse(String),
}

/// Result type for Gemini operations.
pub type Result<T> = std::result::Result<T, GeminiError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gemini_error_display() {
        let err = GeminiError::RequestBuild("bad param".into());
        assert!(err.to_string().contains("Request build error"));
    }

    #[test]
    fn test_gemini_result_is_ok() {
        let result: Result<i32> = Ok(42);
        assert!(result.is_ok());
    }

    #[test]
    fn test_gemini_result_is_err() {
        let result: Result<i32> = Err(GeminiError::StreamParse("parse failed".into()));
        assert!(result.is_err());
    }
}
