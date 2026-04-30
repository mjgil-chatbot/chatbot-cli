//! Transcript replay functionality.
//!
//! Provides APIs for replaying transcript JSONL files into normalized
//! conversation views suitable for TUI, export, and compatibility consumers.

use std::path::Path;

use crate::error::Result;
use crate::transcript::{TranscriptEvent, TranscriptStore};

/// Reconstructed conversation from a transcript.
#[derive(Debug, Clone)]
pub struct Conversation {
    /// Session ID.
    pub session_id: String,
    /// Messages in chronological order.
    pub messages: Vec<ConversationMessage>,
    /// Tool calls in chronological order.
    pub tool_calls: Vec<ToolCallRecord>,
    /// Approvals in chronological order.
    pub approvals: Vec<ApprovalRecord>,
    /// Total usage if available.
    pub total_usage: Option<crate::transcript::UsageSummary>,
}

/// A message in a conversation.
#[derive(Debug, Clone)]
pub struct ConversationMessage {
    /// Message index.
    pub index: usize,
    /// Role (user, assistant, system).
    pub role: String,
    /// Content.
    pub content: String,
    /// Timestamp.
    pub timestamp: String,
}

/// A tool call record.
#[derive(Debug, Clone)]
pub struct ToolCallRecord {
    /// Tool call index.
    pub index: usize,
    /// Tool name.
    pub tool_name: String,
    /// Tool call ID.
    pub call_id: String,
    /// Arguments.
    pub arguments: serde_json::Value,
    /// Result output.
    pub output: Option<String>,
    /// Success flag.
    pub success: Option<bool>,
    /// Timestamp.
    pub timestamp: String,
}

/// An approval record.
#[derive(Debug, Clone)]
pub struct ApprovalRecord {
    /// Approval index.
    pub index: usize,
    /// Tool name requiring approval.
    pub tool_name: String,
    /// Whether approved.
    pub approved: bool,
    /// Reason if provided.
    pub reason: Option<String>,
    /// Timestamp.
    pub timestamp: String,
}

/// Replay a transcript into a conversation view.
pub fn replay_transcript(transcript_path: &Path) -> Result<Conversation> {
    let store = TranscriptStore::new(transcript_path.to_path_buf())?;
    let events = store.read_all()?;

    let mut messages = Vec::new();
    let mut tool_calls = Vec::new();
    let mut approvals = Vec::new();
    let mut total_usage = None;
    let mut session_id = String::new();
    let mut msg_idx = 0;
    let mut tool_idx = 0;
    let mut approval_idx = 0;

    for event in events {
        match event {
            TranscriptEvent::Message {
                timestamp,
                role,
                content,
            } => {
                messages.push(ConversationMessage {
                    index: msg_idx,
                    role,
                    content,
                    timestamp,
                });
                msg_idx += 1;
            }
            TranscriptEvent::ToolUse {
                timestamp,
                tool_name,
                tool_call_id,
                arguments,
            } => {
                tool_calls.push(ToolCallRecord {
                    index: tool_idx,
                    tool_name,
                    call_id: tool_call_id,
                    arguments,
                    output: None,
                    success: None,
                    timestamp,
                });
                tool_idx += 1;
            }
            TranscriptEvent::ToolResult {
                timestamp: _,
                tool_call_id,
                success,
                output,
            } => {
                if let Some(record) = tool_calls.iter_mut().find(|r| r.call_id == tool_call_id) {
                    record.output = Some(output);
                    record.success = Some(success);
                }
            }
            TranscriptEvent::Approval {
                timestamp,
                tool_name,
                approved,
                reason,
            } => {
                approvals.push(ApprovalRecord {
                    index: approval_idx,
                    tool_name,
                    approved,
                    reason,
                    timestamp,
                });
                approval_idx += 1;
            }
            TranscriptEvent::ApprovalRequired {
                timestamp,
                tool_name,
                ..
            } => {
                approvals.push(ApprovalRecord {
                    index: approval_idx,
                    tool_name,
                    approved: false, // Not yet decided
                    reason: None,
                    timestamp,
                });
                approval_idx += 1;
            }
            TranscriptEvent::Usage {
                timestamp,
                input_tokens,
                output_tokens,
                total_tokens,
            } => {
                // Only capture the final usage
                if total_usage.is_none() {
                    total_usage = Some(crate::transcript::UsageSummary {
                        input_tokens,
                        output_tokens,
                        total_tokens,
                        tool_calls: tool_idx,
                    });
                }
                let _ = timestamp; // Silence unused warning
            }
            TranscriptEvent::FinalResult {
                total_usage: usage, ..
            } => {
                total_usage = Some(usage);
            }
            TranscriptEvent::SessionStart {
                session_id: sid, ..
            } => {
                session_id = sid;
            }
            _ => {}
        }
    }

    Ok(Conversation {
        session_id,
        messages,
        tool_calls,
        approvals,
        total_usage,
    })
}

/// Replay from a TranscriptStore directly.
pub fn replay_store(store: &TranscriptStore) -> Result<Conversation> {
    let events = store.read_all()?;

    let mut messages = Vec::new();
    let mut tool_calls = Vec::new();
    let mut approvals = Vec::new();
    let mut total_usage = None;
    let mut session_id = String::new();
    let mut msg_idx = 0;
    let mut tool_idx = 0;
    let mut approval_idx = 0;

    for event in events {
        match event {
            TranscriptEvent::Message {
                timestamp,
                role,
                content,
            } => {
                messages.push(ConversationMessage {
                    index: msg_idx,
                    role,
                    content,
                    timestamp,
                });
                msg_idx += 1;
            }
            TranscriptEvent::ToolUse {
                timestamp,
                tool_name,
                tool_call_id,
                arguments,
            } => {
                tool_calls.push(ToolCallRecord {
                    index: tool_idx,
                    tool_name,
                    call_id: tool_call_id,
                    arguments,
                    output: None,
                    success: None,
                    timestamp,
                });
                tool_idx += 1;
            }
            TranscriptEvent::ToolResult {
                timestamp,
                tool_call_id,
                success,
                output,
            } => {
                if let Some(record) = tool_calls.iter_mut().find(|r| r.call_id == tool_call_id) {
                    record.output = Some(output);
                    record.success = Some(success);
                }
                let _ = timestamp;
            }
            TranscriptEvent::Approval {
                timestamp,
                tool_name,
                approved,
                reason,
            } => {
                approvals.push(ApprovalRecord {
                    index: approval_idx,
                    tool_name,
                    approved,
                    reason,
                    timestamp,
                });
                approval_idx += 1;
            }
            TranscriptEvent::ApprovalRequired {
                timestamp,
                tool_name,
                ..
            } => {
                approvals.push(ApprovalRecord {
                    index: approval_idx,
                    tool_name,
                    approved: false,
                    reason: None,
                    timestamp,
                });
                approval_idx += 1;
            }
            TranscriptEvent::Usage {
                input_tokens,
                output_tokens,
                total_tokens,
                ..
            } => {
                if total_usage.is_none() {
                    total_usage = Some(crate::transcript::UsageSummary {
                        input_tokens,
                        output_tokens,
                        total_tokens,
                        tool_calls: tool_idx,
                    });
                }
            }
            TranscriptEvent::FinalResult {
                total_usage: usage, ..
            } => {
                total_usage = Some(usage);
            }
            TranscriptEvent::SessionStart {
                session_id: sid, ..
            } => {
                session_id = sid;
            }
            _ => {}
        }
    }

    Ok(Conversation {
        session_id,
        messages,
        tool_calls,
        approvals,
        total_usage,
    })
}

/// Get message summary for display.
pub fn message_summary(conversation: &Conversation, max_len: usize) -> String {
    let last_msg = conversation.messages.last();
    match last_msg {
        Some(msg) => {
            let content = &msg.content;
            if content.len() > max_len {
                format!("{}...", &content[..max_len - 3])
            } else {
                content.clone()
            }
        }
        None => "No messages".to_string(),
    }
}

/// Get tool call summary.
pub fn tool_summary(conversation: &Conversation) -> String {
    let count = conversation.tool_calls.len();
    let completed = conversation
        .tool_calls
        .iter()
        .filter(|t| t.output.is_some())
        .count();
    format!("{} tool calls ({} completed)", count, completed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;
    use std::io::Write;
    use std::path::PathBuf;

    fn create_test_transcript(path: &PathBuf, events: &[TranscriptEvent]) {
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
            .unwrap();
        let mut writer = std::io::BufWriter::new(file);
        for event in events {
            let json = serde_json::to_string(event).unwrap();
            writeln!(writer, "{}", json).unwrap();
        }
    }

    #[test]
    fn test_replay_empty_transcript() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("empty.jsonl");
        std::fs::write(&path, "").ok();

        let conv = replay_transcript(&path).unwrap();
        assert!(conv.messages.is_empty());
        assert!(conv.tool_calls.is_empty());
    }

    #[test]
    fn test_replay_messages_only() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("messages.jsonl");
        let events = vec![
            TranscriptEvent::message("user", "Hello"),
            TranscriptEvent::message("assistant", "Hi there"),
        ];
        create_test_transcript(&path, &events);

        let conv = replay_transcript(&path).unwrap();
        assert_eq!(conv.messages.len(), 2);
        assert_eq!(conv.messages[0].role, "user");
        assert_eq!(conv.messages[0].content, "Hello");
        assert_eq!(conv.messages[1].role, "assistant");
        assert_eq!(conv.messages[1].content, "Hi there");
    }

    #[test]
    fn test_replay_with_tool_calls() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("tools.jsonl");
        let events = vec![
            TranscriptEvent::message("user", "Read a file"),
            TranscriptEvent::tool_use("ReadFile", "call1", serde_json::json!({"path": "/test"})),
            TranscriptEvent::tool_result("call1", true, "file contents"),
            TranscriptEvent::message("assistant", "Here it is"),
        ];
        create_test_transcript(&path, &events);

        let conv = replay_transcript(&path).unwrap();
        assert_eq!(conv.messages.len(), 2);
        assert_eq!(conv.tool_calls.len(), 1);
        assert_eq!(conv.tool_calls[0].tool_name, "ReadFile");
        assert_eq!(conv.tool_calls[0].output, Some("file contents".to_string()));
        assert_eq!(conv.tool_calls[0].success, Some(true));
    }

    #[test]
    fn test_replay_with_approvals() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("approvals.jsonl");
        let events = vec![
            TranscriptEvent::message("user", "Delete everything"),
            TranscriptEvent::approval_required(
                "DeleteFile",
                "high_risk",
                serde_json::json!({"path": "/"}),
            ),
            TranscriptEvent::approval("DeleteFile", true, Some("OK")),
            TranscriptEvent::message("assistant", "Done"),
        ];
        create_test_transcript(&path, &events);

        let conv = replay_transcript(&path).unwrap();
        // ApprovalRequired creates a pending approval, Approval creates a decision
        // Together they form the approval lifecycle
        assert_eq!(conv.approvals.len(), 2);
        assert_eq!(conv.messages.len(), 2);
    }

    #[test]
    fn test_replay_session_start_sets_session_id() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("session.jsonl");
        let events = vec![
            TranscriptEvent::SessionStart {
                timestamp: "2024-01-01T00:00:00Z".to_string(),
                session_id: "sess_123".to_string(),
                working_directory: PathBuf::from("/workspace"),
            },
            TranscriptEvent::message("user", "Hello"),
        ];
        create_test_transcript(&path, &events);

        let conv = replay_transcript(&path).unwrap();
        assert_eq!(conv.session_id, "sess_123");
    }

    #[test]
    fn test_message_summary() {
        let conv = Conversation {
            session_id: "test".to_string(),
            messages: vec![ConversationMessage {
                index: 0,
                role: "user".to_string(),
                content: "Short message".to_string(),
                timestamp: "2024-01-01T00:00:00Z".to_string(),
            }],
            tool_calls: vec![],
            approvals: vec![],
            total_usage: None,
        };

        assert_eq!(message_summary(&conv, 20), "Short message");
        assert_eq!(message_summary(&conv, 5), "Sh...");
    }

    #[test]
    fn test_tool_summary() {
        let conv = Conversation {
            session_id: "test".to_string(),
            messages: vec![],
            tool_calls: vec![
                ToolCallRecord {
                    index: 0,
                    tool_name: "Read".to_string(),
                    call_id: "c1".to_string(),
                    arguments: serde_json::json!({}),
                    output: Some("result".to_string()),
                    success: Some(true),
                    timestamp: "2024-01-01T00:00:00Z".to_string(),
                },
                ToolCallRecord {
                    index: 1,
                    tool_name: "Write".to_string(),
                    call_id: "c2".to_string(),
                    arguments: serde_json::json!({}),
                    output: None,
                    success: None,
                    timestamp: "2024-01-01T00:00:01Z".to_string(),
                },
            ],
            approvals: vec![],
            total_usage: None,
        };

        assert_eq!(tool_summary(&conv), "2 tool calls (1 completed)");
    }
}
