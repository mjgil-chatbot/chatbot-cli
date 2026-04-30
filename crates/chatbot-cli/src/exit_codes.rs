//! CLI Exit Codes
//!
//! This module defines the standardized exit codes for chatbot CLI commands.
//!
//! ## Exit Code Table
//!
//! | Code | Name                  | Description                                      |
//! | ---- | --------------------- | ------------------------------------------------ |
//! | 0    | Success               | Command completed successfully                     |
//! | 1    | General Error         | Generic failure                                  |
//! | 2    | Model Failure         | AI model request or response failed              |
//! | 3    | Tool Failure          | Tool execution failed                            |
//! | 4    | Approval Needed       | User approval required but not granted           |
//! | 5    | Policy Denied         | Action blocked by safety policy                  |
//! | 6    | Invalid Config        | Configuration error                              |
//! | 7    | Timeout               | Operation timed out                              |
//! | 8    | Protocol Error        | Communication protocol error                      |
//! | 9    | State Error           | Invalid state or corrupted state                |
//! | 10   | Not Found             | Requested resource not found                      |
//! | 11   | Permission Denied    | Insufficient permissions                         |
//! | 12   | Session Not Found     | Session ID does not exist                        |
//! | 13   | Checkpoint Not Found  | Checkpoint does not exist                        |
//! | 14   | Skill Not Found       | Skill does not exist                             |
//! | 15   | Agent Not Found       | Agent does not exist                             |
//! | 16   | Invalid Input         | Invalid command arguments                        |
//! | 17   | Network Error         | Network connectivity failure                     |
//! | 18   | Rate Limited          | Rate limit exceeded                             |
//!
//! ## Usage
//!
//! ```rust
//! use chatbot_cli::exit_codes::*;
//!
//! fn my_command() -> i32 {
//!     let result: Result<(), &'static str> = Ok(());
//!     match result {
//!         Ok(_) => EXIT_SUCCESS,
//!         Err(e) => {
//!             eprintln!("Error: {}", e);
//!             EXIT_GENERAL_ERROR
//!         }
//!     }
//! }
//! ```

/// Success - Command completed successfully
pub const EXIT_SUCCESS: i32 = 0;

/// General Error - Generic failure
pub const EXIT_GENERAL_ERROR: i32 = 1;

/// Model Failure - AI model request or response failed
pub const EXIT_MODEL_FAILURE: i32 = 2;

/// Tool Failure - Tool execution failed
pub const EXIT_TOOL_FAILURE: i32 = 3;

/// Approval Needed - User approval required but not granted
pub const EXIT_APPROVAL_NEEDED: i32 = 4;

/// Policy Denied - Action blocked by safety policy
pub const EXIT_POLICY_DENIED: i32 = 5;

/// Invalid Config - Configuration error
pub const EXIT_INVALID_CONFIG: i32 = 6;

/// Timeout - Operation timed out
pub const EXIT_TIMEOUT: i32 = 7;

/// Protocol Error - Communication protocol error
pub const EXIT_PROTOCOL_ERROR: i32 = 8;

/// State Error - Invalid state or corrupted state
pub const EXIT_STATE_ERROR: i32 = 9;

/// Not Found - Requested resource not found
pub const EXIT_NOT_FOUND: i32 = 10;

/// Permission Denied - Insufficient permissions
pub const EXIT_PERMISSION_DENIED: i32 = 11;

/// Session Not Found - Session ID does not exist
pub const EXIT_SESSION_NOT_FOUND: i32 = 12;

/// Checkpoint Not Found - Checkpoint does not exist
pub const EXIT_CHECKPOINT_NOT_FOUND: i32 = 13;

/// Skill Not Found - Skill does not exist
pub const EXIT_SKILL_NOT_FOUND: i32 = 14;

/// Agent Not Found - Agent does not exist
pub const EXIT_AGENT_NOT_FOUND: i32 = 15;

/// Invalid Input - Invalid command arguments
pub const EXIT_INVALID_INPUT: i32 = 16;

/// Network Error - Network connectivity failure
pub const EXIT_NETWORK_ERROR: i32 = 17;

/// Rate Limited - Rate limit exceeded
pub const EXIT_RATE_LIMITED: i32 = 18;

#[derive(Debug, Clone)]
pub struct ExitCode {
    pub code: i32,
    pub name: &'static str,
    pub description: &'static str,
}

impl ExitCode {
    pub fn from_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(Self {
                code: EXIT_SUCCESS,
                name: "Success",
                description: "Command completed successfully",
            }),
            1 => Some(Self {
                code: EXIT_GENERAL_ERROR,
                name: "General Error",
                description: "Generic failure",
            }),
            2 => Some(Self {
                code: EXIT_MODEL_FAILURE,
                name: "Model Failure",
                description: "AI model request or response failed",
            }),
            3 => Some(Self {
                code: EXIT_TOOL_FAILURE,
                name: "Tool Failure",
                description: "Tool execution failed",
            }),
            4 => Some(Self {
                code: EXIT_APPROVAL_NEEDED,
                name: "Approval Needed",
                description: "User approval required but not granted",
            }),
            5 => Some(Self {
                code: EXIT_POLICY_DENIED,
                name: "Policy Denied",
                description: "Action blocked by safety policy",
            }),
            6 => Some(Self {
                code: EXIT_INVALID_CONFIG,
                name: "Invalid Config",
                description: "Configuration error",
            }),
            7 => Some(Self {
                code: EXIT_TIMEOUT,
                name: "Timeout",
                description: "Operation timed out",
            }),
            8 => Some(Self {
                code: EXIT_PROTOCOL_ERROR,
                name: "Protocol Error",
                description: "Communication protocol error",
            }),
            9 => Some(Self {
                code: EXIT_STATE_ERROR,
                name: "State Error",
                description: "Invalid state or corrupted state",
            }),
            10 => Some(Self {
                code: EXIT_NOT_FOUND,
                name: "Not Found",
                description: "Requested resource not found",
            }),
            11 => Some(Self {
                code: EXIT_PERMISSION_DENIED,
                name: "Permission Denied",
                description: "Insufficient permissions",
            }),
            12 => Some(Self {
                code: EXIT_SESSION_NOT_FOUND,
                name: "Session Not Found",
                description: "Session ID does not exist",
            }),
            13 => Some(Self {
                code: EXIT_CHECKPOINT_NOT_FOUND,
                name: "Checkpoint Not Found",
                description: "Checkpoint does not exist",
            }),
            14 => Some(Self {
                code: EXIT_SKILL_NOT_FOUND,
                name: "Skill Not Found",
                description: "Skill does not exist",
            }),
            15 => Some(Self {
                code: EXIT_AGENT_NOT_FOUND,
                name: "Agent Not Found",
                description: "Agent does not exist",
            }),
            16 => Some(Self {
                code: EXIT_INVALID_INPUT,
                name: "Invalid Input",
                description: "Invalid command arguments",
            }),
            17 => Some(Self {
                code: EXIT_NETWORK_ERROR,
                name: "Network Error",
                description: "Network connectivity failure",
            }),
            18 => Some(Self {
                code: EXIT_RATE_LIMITED,
                name: "Rate Limited",
                description: "Rate limit exceeded",
            }),
            _ => None,
        }
    }
}

pub fn get_exit_code_description(code: i32) -> &'static str {
    ExitCode::from_code(code)
        .map(|e| e.description)
        .unwrap_or("Unknown exit code")
}

pub fn get_exit_code_name(code: i32) -> &'static str {
    ExitCode::from_code(code)
        .map(|e| e.name)
        .unwrap_or("Unknown")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exit_success() {
        assert_eq!(EXIT_SUCCESS, 0);
    }

    #[test]
    fn test_exit_codes_range() {
        for code in 0..=18 {
            let exit_code = ExitCode::from_code(code);
            assert!(exit_code.is_some(), "Exit code {} should be defined", code);
        }
    }

    #[test]
    fn test_exit_code_from_code() {
        let ec = ExitCode::from_code(EXIT_MODEL_FAILURE);
        assert!(ec.is_some());
        let ec = ec.unwrap();
        assert_eq!(ec.code, EXIT_MODEL_FAILURE);
        assert_eq!(ec.name, "Model Failure");
    }

    #[test]
    fn test_invalid_exit_code() {
        let ec = ExitCode::from_code(999);
        assert!(ec.is_none());
    }

    #[test]
    fn test_get_exit_code_description() {
        assert_eq!(
            get_exit_code_description(0),
            "Command completed successfully"
        );
        assert_eq!(get_exit_code_description(1), "Generic failure");
        assert_eq!(get_exit_code_description(999), "Unknown exit code");
    }

    #[test]
    fn test_exit_code_constants() {
        assert_eq!(EXIT_SESSION_NOT_FOUND, 12);
        assert_eq!(EXIT_CHECKPOINT_NOT_FOUND, 13);
        assert_eq!(EXIT_SKILL_NOT_FOUND, 14);
        assert_eq!(EXIT_AGENT_NOT_FOUND, 15);
    }
}
