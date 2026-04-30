//! Machine exit-code contracts for chatbot CLI.
//!
//! Defines stable exit codes for success, provider failure, policy denial,
//! config error, auth error, interrupted run, and internal error.

use serde::{Deserialize, Serialize};

/// Standardized exit codes for chatbot CLI commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExitCode {
    /// Success — command completed successfully (code 0)
    Success = 0,
    /// General error — generic failure (code 1)
    GeneralError = 1,
    /// Model failure — AI model request or response failed (code 2)
    ModelFailure = 2,
    /// Tool failure — tool execution failed (code 3)
    ToolFailure = 3,
    /// Approval needed — user approval required but not granted (code 4)
    ApprovalNeeded = 4,
    /// Policy denied — action blocked by safety policy (code 5)
    PolicyDenied = 5,
    /// Invalid config — configuration error (code 6)
    InvalidConfig = 6,
    /// Timeout — operation timed out (code 7)
    Timeout = 7,
    /// Protocol error — communication protocol error (code 8)
    ProtocolError = 8,
    /// State error — invalid state or corrupted state (code 9)
    StateError = 9,
    /// Not found — requested resource not found (code 10)
    NotFound = 10,
    /// Permission denied — insufficient permissions (code 11)
    PermissionDenied = 11,
    /// Session not found — session ID does not exist (code 12)
    SessionNotFound = 12,
    /// Checkpoint not found — checkpoint does not exist (code 13)
    CheckpointNotFound = 13,
    /// Skill not found — skill does not exist (code 14)
    SkillNotFound = 14,
    /// Agent not found — agent does not exist (code 15)
    AgentNotFound = 15,
    /// Invalid input — invalid command arguments (code 16)
    InvalidInput = 16,
    /// Network error — network connectivity failure (code 17)
    NetworkError = 17,
    /// Rate limited — rate limit exceeded (code 18)
    RateLimited = 18,
}

impl ExitCode {
    /// Convert exit code to i32.
    pub fn as_i32(self) -> i32 {
        self as i32
    }

    /// Get description for this exit code.
    pub fn description(self) -> &'static str {
        match self {
            ExitCode::Success => "Command completed successfully",
            ExitCode::GeneralError => "Generic failure",
            ExitCode::ModelFailure => "AI model request or response failed",
            ExitCode::ToolFailure => "Tool execution failed",
            ExitCode::ApprovalNeeded => "User approval required but not granted",
            ExitCode::PolicyDenied => "Action blocked by safety policy",
            ExitCode::InvalidConfig => "Configuration error",
            ExitCode::Timeout => "Operation timed out",
            ExitCode::ProtocolError => "Communication protocol error",
            ExitCode::StateError => "Invalid state or corrupted state",
            ExitCode::NotFound => "Requested resource not found",
            ExitCode::PermissionDenied => "Insufficient permissions",
            ExitCode::SessionNotFound => "Session ID does not exist",
            ExitCode::CheckpointNotFound => "Checkpoint does not exist",
            ExitCode::SkillNotFound => "Skill does not exist",
            ExitCode::AgentNotFound => "Agent does not exist",
            ExitCode::InvalidInput => "Invalid command arguments",
            ExitCode::NetworkError => "Network connectivity failure",
            ExitCode::RateLimited => "Rate limit exceeded",
        }
    }

    /// Parse from i32.
    pub fn from_i32(code: i32) -> Option<Self> {
        match code {
            0 => Some(ExitCode::Success),
            1 => Some(ExitCode::GeneralError),
            2 => Some(ExitCode::ModelFailure),
            3 => Some(ExitCode::ToolFailure),
            4 => Some(ExitCode::ApprovalNeeded),
            5 => Some(ExitCode::PolicyDenied),
            6 => Some(ExitCode::InvalidConfig),
            7 => Some(ExitCode::Timeout),
            8 => Some(ExitCode::ProtocolError),
            9 => Some(ExitCode::StateError),
            10 => Some(ExitCode::NotFound),
            11 => Some(ExitCode::PermissionDenied),
            12 => Some(ExitCode::SessionNotFound),
            13 => Some(ExitCode::CheckpointNotFound),
            14 => Some(ExitCode::SkillNotFound),
            15 => Some(ExitCode::AgentNotFound),
            16 => Some(ExitCode::InvalidInput),
            17 => Some(ExitCode::NetworkError),
            18 => Some(ExitCode::RateLimited),
            _ => None,
        }
    }
}

impl std::fmt::Display for ExitCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.description(), self.as_i32())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exit_code_success() {
        assert_eq!(ExitCode::Success.as_i32(), 0);
        assert_eq!(
            ExitCode::Success.description(),
            "Command completed successfully"
        );
    }

    #[test]
    fn test_exit_code_all_values() {
        for code in 0..=18 {
            let ec = ExitCode::from_i32(code);
            assert!(ec.is_some(), "Exit code {} should be defined", code);
        }
    }

    #[test]
    fn test_exit_code_roundtrip() {
        let ec = ExitCode::ModelFailure;
        assert_eq!(
            ExitCode::from_i32(ec.as_i32()),
            Some(ExitCode::ModelFailure)
        );
    }

    #[test]
    fn test_exit_code_invalid() {
        assert_eq!(ExitCode::from_i32(999), None);
    }

    #[test]
    fn test_exit_code_display() {
        let display = format!("{}", ExitCode::PolicyDenied);
        assert!(display.contains("5"));
    }

    #[test]
    fn test_exit_code_serde() {
        let ec = ExitCode::ToolFailure;
        let json = serde_json::to_string(&ec).unwrap();
        assert_eq!(json, "\"tool_failure\"");
        let parsed: ExitCode = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, ExitCode::ToolFailure);
    }
}
