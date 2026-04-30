//! Codex-family provider compatibility crate.
//!
//! Owns: request builders, stream parsers, auth bootstraps, resume parsers for
//! Codex and Nvidia providers. Must NOT own: transport execution.

pub mod auth;
#[cfg(test)]
mod parity;
pub mod request;
pub mod resume;
pub mod stream;

pub use auth::{CodexAuthBootstrap, NvidiaAuthBootstrap};
pub use request::{CodexRequestBuilder, NvidiaRequestBuilder};
pub use resume::CodexResumeParser;
pub use stream::CodexStreamParser;

use thiserror::Error;

/// Errors that can occur in Codex-compat operations.
#[derive(Error, Debug)]
pub enum CodexCompatError {
    #[error("Request build error: {0}")]
    RequestBuild(String),

    #[error("Stream parse error: {0}")]
    StreamParse(String),

    #[error("Auth bootstrap error: {0}")]
    AuthBootstrap(String),

    #[error("Resume parse error: {0}")]
    ResumeParse(String),
}

/// Result type for Codex-compat operations.
pub type Result<T> = std::result::Result<T, CodexCompatError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_codex_compat_error_display() {
        let err = CodexCompatError::RequestBuild("bad param".into());
        assert!(err.to_string().contains("Request build error"));
    }

    #[test]
    fn test_codex_compat_result_is_ok() {
        let result: Result<i32> = Ok(42);
        assert!(result.is_ok());
    }

    #[test]
    fn test_codex_compat_result_is_err() {
        let result: Result<i32> = Err(CodexCompatError::StreamParse("parse failed".into()));
        assert!(result.is_err());
    }
}
