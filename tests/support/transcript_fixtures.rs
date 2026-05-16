//! Transcript fixtures for testing.
//!
//! Provides sample transcripts for testing replay, export, and parsing.

use chatbot_core::TranscriptEvent;

/// A transcript fixture with a simple conversation.
pub fn simple_conversation() -> Vec<TranscriptEvent> {
    vec![
        TranscriptEvent::SessionStart {
            timestamp: "2024-01-01T00:00:00Z".to_string(),
            session_id: "test-session-1".to_string(),
            working_directory: std::path::PathBuf::from("/tmp/test"),
        },
        TranscriptEvent::message("user", "Hello"),
        TranscriptEvent::message("assistant", "Hi there!"),
        TranscriptEvent::message("user", "How are you?"),
        TranscriptEvent::message("assistant", "I'm doing well, thank you!"),
        TranscriptEvent::SessionEnd {
            timestamp: "2024-01-01T00:01:00Z".to_string(),
            session_id: "test-session-1".to_string(),
            reason: "completed".to_string(),
        },
    ]
}

/// A transcript fixture with tool calls.
pub fn tool_call_conversation() -> Vec<TranscriptEvent> {
    vec![
        TranscriptEvent::SessionStart {
            timestamp: "2024-01-01T00:00:00Z".to_string(),
            session_id: "test-session-2".to_string(),
            working_directory: std::path::PathBuf::from("/tmp/test"),
        },
        TranscriptEvent::message("user", "List files in current directory"),
        TranscriptEvent::model_request("claude-sonnet", 1, Some(1)),
        TranscriptEvent::tool_use("list_dir", "tc-123", serde_json::json!({"path": "."})),
        TranscriptEvent::tool_result("tc-123", true, "file1.txt\nfile2.rs"),
        TranscriptEvent::message("assistant", "I found 2 files: file1.txt and file2.rs"),
        TranscriptEvent::SessionEnd {
            timestamp: "2024-01-01T00:01:00Z".to_string(),
            session_id: "test-session-2".to_string(),
            reason: "completed".to_string(),
        },
    ]
}

/// A transcript fixture with approval flow.
pub fn approval_conversation() -> Vec<TranscriptEvent> {
    vec![
        TranscriptEvent::SessionStart {
            timestamp: "2024-01-01T00:00:00Z".to_string(),
            session_id: "test-session-3".to_string(),
            working_directory: std::path::PathBuf::from("/tmp/test"),
        },
        TranscriptEvent::message("user", "Delete all files"),
        TranscriptEvent::model_request("claude-sonnet", 1, Some(1)),
        TranscriptEvent::ApprovalRequired {
            timestamp: "2024-01-01T00:00:01Z".to_string(),
            tool_name: "shell".to_string(),
            risk_class: "high".to_string(),
            arguments: serde_json::json!({"command": "rm -rf *"}),
        },
        TranscriptEvent::approval("shell", false, Some("Dangerous command denied")),
        TranscriptEvent::message(
            "assistant",
            "I cannot delete all files as this would be destructive.",
        ),
        TranscriptEvent::SessionEnd {
            timestamp: "2024-01-01T00:01:00Z".to_string(),
            session_id: "test-session-3".to_string(),
            reason: "completed".to_string(),
        },
    ]
}

/// Convert transcript events to JSON lines format.
pub fn to_jsonl(events: &[TranscriptEvent]) -> String {
    events
        .iter()
        .map(|e| serde_json::to_string(e).unwrap())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Parse JSON lines back into transcript events.
pub fn from_jsonl(jsonl: &str) -> Vec<TranscriptEvent> {
    jsonl
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_conversation() {
        let events = simple_conversation();
        assert_eq!(events.len(), 6);
    }

    #[test]
    fn test_tool_call_conversation() {
        let events = tool_call_conversation();
        assert!(events
            .iter()
            .any(|e| matches!(e, TranscriptEvent::ToolUse { .. })));
    }

    #[test]
    fn test_approval_conversation() {
        let events = approval_conversation();
        assert!(events
            .iter()
            .any(|e| matches!(e, TranscriptEvent::ApprovalRequired { .. })));
    }

    #[test]
    fn test_jsonl_roundtrip() {
        let events = simple_conversation();
        let jsonl = to_jsonl(&events);
        let parsed = from_jsonl(&jsonl);
        assert_eq!(events.len(), parsed.len());
    }
}
