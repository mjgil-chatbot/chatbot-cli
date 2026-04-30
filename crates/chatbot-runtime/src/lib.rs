//! Central runtime crate for chatbot.
//!
//! Owns: config, catalog, session, policy, MCP, tools, provider streams, event fanout.
//! Must NOT own: transport implementation (delegates to provider crates).

pub mod config;
pub mod event;
pub mod executor;
pub mod policy;
pub mod session;

pub use config::RuntimeConfig;
pub use event::{ClosureListener, EventBus};
pub use executor::{ExecutorError, RuntimeExecutor};
pub use policy::PolicyEngine;
pub use session::SessionManager;

use thiserror::Error;

/// Errors that can occur in runtime operations.
#[derive(Error, Debug)]
pub enum RuntimeError {
    #[error("Config error: {0}")]
    Config(String),

    #[error("Catalog error: {0}")]
    Catalog(String),

    #[error("Session error: {0}")]
    Session(String),

    #[error("Policy error: {0}")]
    Policy(String),

    #[error("Event error: {0}")]
    Event(String),
}

/// Result type for runtime operations.
pub type Result<T> = std::result::Result<T, RuntimeError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_runtime_error_display() {
        let err = RuntimeError::Config("missing api key".into());
        assert!(err.to_string().contains("Config error"));
    }

    #[test]
    fn test_runtime_result_is_ok() {
        let result: Result<i32> = Ok(42);
        assert!(result.is_ok());
    }

    #[test]
    fn test_runtime_result_is_err() {
        let result: Result<i32> = Err(RuntimeError::Catalog("not found".into()));
        assert!(result.is_err());
    }
}
