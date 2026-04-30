//! Claude-family provider compatibility crate.
//!
//! Owns: request builders, stream parsers, auth bootstraps, resume parsers for
//! Claude, MiniMax, and GLM providers. Must NOT own: transport execution.

pub mod auth;
pub mod overrides;
#[cfg(test)]
mod parity;
pub mod request;
pub mod resume;
pub mod stream;

pub use auth::ClaudeAuthBootstrap;
pub use overrides::{get_overrides, normalize_provider_url, GlmOverrides, MiniMaxOverrides};
pub use request::{ClaudeRequestBuilder, GlmRequestBuilder, MiniMaxRequestBuilder};
pub use resume::ClaudeResumeParser;
pub use stream::ClaudeStreamParser;

use thiserror::Error;

/// Errors that can occur in Claude-compat operations.
#[derive(Error, Debug)]
pub enum ClaudeCompatError {
    #[error("Request build error: {0}")]
    RequestBuild(String),

    #[error("Stream parse error: {0}")]
    StreamParse(String),

    #[error("Auth bootstrap error: {0}")]
    AuthBootstrap(String),

    #[error("Resume parse error: {0}")]
    ResumeParse(String),
}

/// Result type for Claude-compat operations.
pub type Result<T> = std::result::Result<T, ClaudeCompatError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_claude_compat_error_display() {
        let err = ClaudeCompatError::RequestBuild("bad param".into());
        assert!(err.to_string().contains("Request build error"));
    }

    #[test]
    fn test_claude_compat_result_is_ok() {
        let result: Result<i32> = Ok(42);
        assert!(result.is_ok());
    }

    #[test]
    fn test_claude_compat_result_is_err() {
        let result: Result<i32> = Err(ClaudeCompatError::StreamParse("parse failed".into()));
        assert!(result.is_err());
    }
}
