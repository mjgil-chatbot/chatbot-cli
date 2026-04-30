//! System operator crate for chatbot.
//!
//! Owns: subcommand parsing, command wiring for `chatbot system` subcommands.
//! Must NOT own: runtime execution (delegates to runtime crate).

pub mod commands;
pub mod subcommand;

pub use subcommand::{SystemCommand, SystemSubcommand};

use thiserror::Error;

/// Errors that can occur in system operations.
#[derive(Error, Debug)]
pub enum SystemError {
    #[error("Parse error: {0}")]
    Parse(String),

    #[error("Command error: {0}")]
    Command(String),

    #[error("IO error: {0}")]
    Io(String),
}

/// Result type for system operations.
pub type Result<T> = std::result::Result<T, SystemError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_error_display() {
        let err = SystemError::Parse("invalid argument".into());
        assert!(err.to_string().contains("Parse error"));
    }

    #[test]
    fn test_system_result_is_ok() {
        let result: Result<i32> = Ok(42);
        assert!(result.is_ok());
    }

    #[test]
    fn test_system_result_is_err() {
        let result: Result<i32> = Err(SystemError::Command("not found".into()));
        assert!(result.is_err());
    }

    #[test]
    fn test_workspace_manifest_has_all_provider_crates() {
        let manifest = std::fs::read_to_string("../../Cargo.toml")
            .expect("failed to read workspace Cargo.toml");

        let provider_crates = [
            "chatbot-provider-api",
            "chatbot-provider-catalog",
            "chatbot-provider-claude-compat",
            "chatbot-provider-codex-compat",
            "chatbot-provider-gemini",
            "chatbot-provider-openai-compat",
        ];

        for crate_name in provider_crates {
            let crate_path = format!("\"crates/{}\"", crate_name);
            assert!(
                manifest.contains(&crate_path),
                "provider crate {} not found in workspace manifest",
                crate_name
            );
        }
    }

    #[test]
    fn test_workspace_manifest_has_runtime_and_system() {
        let manifest = std::fs::read_to_string("../../Cargo.toml")
            .expect("failed to read workspace Cargo.toml");

        assert!(
            manifest.contains("\"crates/chatbot-runtime\""),
            "chatbot-runtime not found"
        );
        assert!(
            manifest.contains("\"crates/chatbot-system\""),
            "chatbot-system not found"
        );
    }

    #[test]
    fn test_lint_configuration_present() {
        // Verify clippy.toml exists for lint configuration
        let clippy_path = std::path::Path::new("../../clippy.toml");
        assert!(
            clippy_path.exists(),
            "clippy.toml not found for lint configuration"
        );
    }
}
