//! Transcript JSONL schema design documentation.
//!
//! This module documents the append-only transcript format used for session
//! persistence. Each line in a transcript file is a valid JSON object
//! representing a single TranscriptEvent.
//!
//! ## Schema Version
//! Current version: 1.0
//! Each event includes schema version via the serde tag.
//!
//! ## Event Types
//!
//! ### Session Boundary Events
//! - `SessionStart`: Marks the beginning of a session with workspace info
//! - `SessionEnd`: Marks the end of a session with reason
//!
//! ### Message Events
//! - `Message`: User or assistant message with role and content
//! - `ModelRequest`: Metadata about model request (model, message_count)
//!
//! ### Tool Events
//! - `ToolUse`: Tool invocation with name, call_id, and arguments
//! - `ToolResult`: Tool execution result with success flag and output
//! - `ApprovalRequired`: Tool requires approval before execution
//! - `Approval`: Approval decision (approved/denied) with reason
//!
//! ### Usage Events
//! - `Usage`: Token usage summary (input, output, total)
//!
//! ### State Events
//! - `Checkpoint`: Named checkpoint with description and files changed
//! - `Error`: Error occurrence with type, message, and recoverability
//! - `FinalResult`: Session completion with summary and total usage
//! - `ShellCommand`: Shell execution with command, cwd, and exit code
//!
//! ## Line Format
//! Each line is a JSON object with a `type` field indicating the variant:
//! ```json
//! {"type":"message","timestamp":"2024-01-01T00:00:00Z","role":"user","content":"Hello"}
//! ```
//!
//! ## Ordering Guarantees
//! Events are append-only and totally ordered by timestamp within a session.
//! SessionStart always appears before any other event in a session.
//! SessionEnd always appears as the last event in a session.
//!
//! ## Tool Call Correlation
//! Tool calls are correlated via tool_call_id:
//! 1. ToolUse includes tool_call_id
//! 2. ToolResult references same tool_call_id
//! 3. ApprovalRequired references tool_name
//! 4. Approval references tool_name and includes decision

use serde::{Deserialize, Serialize};

/// Schema version marker for transcript files.
pub const TRANSCRIPT_SCHEMA_VERSION: &str = "1.0";

/// Metadata header for transcript files.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptHeader {
    /// Schema version.
    pub version: String,
    /// When the transcript was created.
    pub created_at: String,
    /// Session ID.
    pub session_id: String,
}

impl TranscriptHeader {
    /// Create a new header for a session.
    pub fn new(session_id: &str) -> Self {
        Self {
            version: TRANSCRIPT_SCHEMA_VERSION.to_string(),
            created_at: chrono::Utc::now().to_rfc3339(),
            session_id: session_id.to_string(),
        }
    }
}

/// Utility for validating transcript schema compliance.
pub struct TranscriptValidator;

impl TranscriptValidator {
    /// Check if a JSON line is a valid transcript event.
    pub fn validate_line(line: &str) -> bool {
        if line.trim().is_empty() {
            return true; // Empty lines are allowed
        }
        serde_json::from_str::<serde_json::Value>(line).is_ok()
    }

    /// Validate all lines in a transcript.
    pub fn validate_transcript(content: &str) -> Vec<String> {
        let mut errors = Vec::new();
        for (i, line) in content.lines().enumerate() {
            if !line.trim().is_empty() {
                if let Err(e) = serde_json::from_str::<serde_json::Value>(line) {
                    errors.push(format!("Line {}: {}", i + 1, e));
                }
            }
        }
        errors
    }
}

/// Event type enumeration for documentation purposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    SessionStart,
    SessionEnd,
    Message,
    ModelRequest,
    ToolUse,
    ToolResult,
    ApprovalRequired,
    Approval,
    Usage,
    Checkpoint,
    Error,
    FinalResult,
    ShellCommand,
}

impl EventType {
    /// Get all event types.
    pub fn all() -> &'static [EventType] {
        &[
            EventType::SessionStart,
            EventType::SessionEnd,
            EventType::Message,
            EventType::ModelRequest,
            EventType::ToolUse,
            EventType::ToolResult,
            EventType::ApprovalRequired,
            EventType::Approval,
            EventType::Usage,
            EventType::Checkpoint,
            EventType::Error,
            EventType::FinalResult,
            EventType::ShellCommand,
        ]
    }

    /// Human-readable name.
    pub fn name(&self) -> &'static str {
        match self {
            EventType::SessionStart => "session_start",
            EventType::SessionEnd => "session_end",
            EventType::Message => "message",
            EventType::ModelRequest => "model_request",
            EventType::ToolUse => "tool_use",
            EventType::ToolResult => "tool_result",
            EventType::ApprovalRequired => "approval_required",
            EventType::Approval => "approval",
            EventType::Usage => "usage",
            EventType::Checkpoint => "checkpoint",
            EventType::Error => "error",
            EventType::FinalResult => "final_result",
            EventType::ShellCommand => "shell_command",
        }
    }

    /// Description of this event type.
    pub fn description(&self) -> &'static str {
        match self {
            EventType::SessionStart => "Marks the beginning of a session",
            EventType::SessionEnd => "Marks the end of a session",
            EventType::Message => "A user or assistant message",
            EventType::ModelRequest => "Metadata about a model request",
            EventType::ToolUse => "A tool invocation",
            EventType::ToolResult => "Result of tool execution",
            EventType::ApprovalRequired => "Tool requires operator approval",
            EventType::Approval => "Operator approval decision",
            EventType::Usage => "Token usage summary",
            EventType::Checkpoint => "Named checkpoint with files changed",
            EventType::Error => "Error occurrence",
            EventType::FinalResult => "Session completion summary",
            EventType::ShellCommand => "Shell command execution",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transcript_header_new() {
        let header = TranscriptHeader::new("session-123");
        assert_eq!(header.version, "1.0");
        assert_eq!(header.session_id, "session-123");
        assert!(!header.created_at.is_empty());
    }

    #[test]
    fn test_transcript_validator_valid_line() {
        let json = r#"{"type":"message","timestamp":"2024-01-01T00:00:00Z","role":"user","content":"Hello"}"#;
        assert!(TranscriptValidator::validate_line(json));
    }

    #[test]
    fn test_transcript_validator_empty_line() {
        assert!(TranscriptValidator::validate_line(""));
        assert!(TranscriptValidator::validate_line("   "));
    }

    #[test]
    fn test_transcript_validator_invalid_line() {
        let invalid = "{invalid json}";
        assert!(!TranscriptValidator::validate_line(invalid));
    }

    #[test]
    fn test_transcript_validator_validate_transcript() {
        let content = r#"{"type":"message","timestamp":"2024-01-01T00:00:00Z","role":"user","content":"Hello"}
{"type":"message","timestamp":"2024-01-01T00:00:01Z","role":"assistant","content":"Hi"}
{invalid}"#;

        let errors = TranscriptValidator::validate_transcript(content);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("Line 3"));
    }

    #[test]
    fn test_transcript_validator_validate_transcript_all_valid() {
        let content = r#"{"type":"message","timestamp":"2024-01-01T00:00:00Z","role":"user","content":"Hello"}
{"type":"message","timestamp":"2024-01-01T00:00:01Z","role":"assistant","content":"Hi"}"#;

        let errors = TranscriptValidator::validate_transcript(content);
        assert!(errors.is_empty());
    }

    #[test]
    fn test_event_type_all() {
        let all = EventType::all();
        assert_eq!(all.len(), 13);
    }

    #[test]
    fn test_event_type_name() {
        assert_eq!(EventType::Message.name(), "message");
        assert_eq!(EventType::ToolUse.name(), "tool_use");
        assert_eq!(EventType::SessionStart.name(), "session_start");
    }

    #[test]
    fn test_event_type_description() {
        assert_eq!(
            EventType::Message.description(),
            "A user or assistant message"
        );
        assert_eq!(EventType::ToolUse.description(), "A tool invocation");
    }

    #[test]
    fn test_transcript_schema_version() {
        assert_eq!(TRANSCRIPT_SCHEMA_VERSION, "1.0");
    }

    #[test]
    fn test_transcript_header_serde() {
        let header = TranscriptHeader::new("test-session");
        let json = serde_json::to_string(&header).unwrap();
        let loaded: TranscriptHeader = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.session_id, "test-session");
        assert_eq!(loaded.version, "1.0");
    }
}
