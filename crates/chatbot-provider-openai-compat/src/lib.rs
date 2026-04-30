//! OpenAI-compatible provider compatibility crate.
//!
//! Owns: request builders, stream parsers, auth bootstraps, resume parsers for
//! OpenRouter, Qwen, and future compatible providers. Must NOT own: transport execution.

pub mod auth;
pub mod request;
pub mod resume;
pub mod stream;

pub use auth::{OpenRouterAuthBootstrap, QwenAuthBootstrap};
pub use request::{OpenRouterRequestBuilder, QwenRequestBuilder};
pub use resume::OpenAICompatResumeParser;
pub use stream::OpenAIStreamParser;

use thiserror::Error;

/// Errors that can occur in OpenAI-compat operations.
#[derive(Error, Debug)]
pub enum OpenAICompatError {
    #[error("Request build error: {0}")]
    RequestBuild(String),

    #[error("Stream parse error: {0}")]
    StreamParse(String),

    #[error("Auth bootstrap error: {0}")]
    AuthBootstrap(String),

    #[error("Resume parse error: {0}")]
    ResumeParse(String),
}

/// Result type for OpenAI-compat operations.
pub type Result<T> = std::result::Result<T, OpenAICompatError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_openai_compat_error_display() {
        let err = OpenAICompatError::RequestBuild("bad param".into());
        assert!(err.to_string().contains("Request build error"));
    }

    #[test]
    fn test_openai_compat_result_is_ok() {
        let result: Result<i32> = Ok(42);
        assert!(result.is_ok());
    }

    #[test]
    fn test_openai_compat_result_is_err() {
        let result: Result<i32> = Err(OpenAICompatError::StreamParse("parse failed".into()));
        assert!(result.is_err());
    }
}
