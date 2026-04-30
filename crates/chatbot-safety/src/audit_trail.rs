use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEvent {
    pub timestamp: u64,
    pub event_type: AuditEventType,
    pub session_id: String,
    pub details: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditEventType {
    ToolUsed,
    ToolApproved,
    ToolDenied,
    FileRead,
    FileWritten,
    FileDeleted,
    ShellExecuted,
    NetworkRequest,
    ApprovalRequested,
    ApprovalGranted,
    ApprovalDenied,
    PolicyDenied,
    CheckpointCreated,
    CheckpointRestored,
    SessionStarted,
    SessionEnded,
}

pub struct AuditTrail {
    log_path: PathBuf,
    buffer: Mutex<Vec<AuditEvent>>,
    max_buffer_size: usize,
}

impl AuditTrail {
    pub fn new(log_path: PathBuf) -> Self {
        Self {
            log_path,
            buffer: Mutex::new(Vec::new()),
            max_buffer_size: 100,
        }
    }

    pub fn with_max_buffer_size(mut self, size: usize) -> Self {
        self.max_buffer_size = size;
        self
    }

    pub fn log_event(&self, event: AuditEvent) -> Result<()> {
        let mut buffer = self.buffer.lock().unwrap();
        buffer.push(event.clone());

        if buffer.len() >= self.max_buffer_size {
            self.flush_internal(&buffer)?;
            buffer.clear();
        }

        Ok(())
    }

    pub fn log_tool_used(&self, session_id: &str, tool_name: &str, args: &[String]) -> Result<()> {
        let mut details = HashMap::new();
        details.insert("tool_name".to_string(), serde_json::json!(tool_name));
        details.insert("args".to_string(), serde_json::json!(args));

        self.log_event(AuditEvent {
            timestamp: current_timestamp(),
            event_type: AuditEventType::ToolUsed,
            session_id: session_id.to_string(),
            details,
        })
    }

    pub fn log_approval_request(
        &self,
        session_id: &str,
        tool_name: &str,
        reason: &str,
    ) -> Result<()> {
        let mut details = HashMap::new();
        details.insert("tool_name".to_string(), serde_json::json!(tool_name));
        details.insert("reason".to_string(), serde_json::json!(reason));

        self.log_event(AuditEvent {
            timestamp: current_timestamp(),
            event_type: AuditEventType::ApprovalRequested,
            session_id: session_id.to_string(),
            details,
        })
    }

    pub fn log_policy_denial(&self, session_id: &str, tool_name: &str, reason: &str) -> Result<()> {
        let mut details = HashMap::new();
        details.insert("tool_name".to_string(), serde_json::json!(tool_name));
        details.insert("reason".to_string(), serde_json::json!(reason));

        self.log_event(AuditEvent {
            timestamp: current_timestamp(),
            event_type: AuditEventType::PolicyDenied,
            session_id: session_id.to_string(),
            details,
        })
    }

    pub fn log_file_operation(
        &self,
        session_id: &str,
        operation: AuditEventType,
        path: &str,
    ) -> Result<()> {
        let mut details = HashMap::new();
        details.insert("path".to_string(), serde_json::json!(path));

        self.log_event(AuditEvent {
            timestamp: current_timestamp(),
            event_type: operation,
            session_id: session_id.to_string(),
            details,
        })
    }

    fn flush_internal(&self, events: &[AuditEvent]) -> Result<()> {
        if self.log_path.exists() {
            let mut file = OpenOptions::new()
                .append(true)
                .open(&self.log_path)
                .map_err(|e| {
                    crate::error::Error::Safety(format!("Failed to open audit log: {}", e))
                })?;

            for event in events {
                let line = serde_json::to_string(event).map_err(|e| {
                    crate::error::Error::Safety(format!("Failed to serialize event: {}", e))
                })?;
                writeln!(file, "{}", line).map_err(|e| {
                    crate::error::Error::Safety(format!("Failed to write event: {}", e))
                })?;
            }
        } else {
            if let Some(parent) = self.log_path.parent() {
                fs::create_dir_all(parent).map_err(|e| {
                    crate::error::Error::Safety(format!("Failed to create audit directory: {}", e))
                })?;
            }

            let mut file = File::create(&self.log_path).map_err(|e| {
                crate::error::Error::Safety(format!("Failed to create audit log: {}", e))
            })?;

            for event in events {
                let line = serde_json::to_string(event).map_err(|e| {
                    crate::error::Error::Safety(format!("Failed to serialize event: {}", e))
                })?;
                writeln!(file, "{}", line).map_err(|e| {
                    crate::error::Error::Safety(format!("Failed to write event: {}", e))
                })?;
            }
        }

        Ok(())
    }

    pub fn flush(&self) -> Result<()> {
        let buffer = self.buffer.lock().unwrap();
        if !buffer.is_empty() {
            self.flush_internal(&buffer)?;
        }
        Ok(())
    }

    pub fn get_events(&self, session_id: Option<&str>) -> Result<Vec<AuditEvent>> {
        if !self.log_path.exists() {
            return Ok(vec![]);
        }

        let content = fs::read_to_string(&self.log_path)
            .map_err(|e| crate::error::Error::Safety(format!("Failed to read audit log: {}", e)))?;

        let mut events = Vec::new();
        for line in content.lines() {
            if let Ok(event) = serde_json::from_str::<AuditEvent>(line) {
                if let Some(sid) = session_id {
                    if event.session_id == sid {
                        events.push(event);
                    }
                } else {
                    events.push(event);
                }
            }
        }

        Ok(events)
    }

    pub fn redact_sensitive_events(&self, events: &[AuditEvent]) -> Vec<AuditEvent> {
        events
            .iter()
            .map(|event| {
                let mut redacted = event.clone();
                if let Some(args) = redacted.details.get("args") {
                    if let Some(arr) = args.as_array() {
                        let redacted_args: Vec<String> = arr
                            .iter()
                            .filter_map(|v| {
                                v.as_str().map(|s| {
                                    if contains_secret(s) {
                                        "[REDACTED]".to_string()
                                    } else {
                                        s.to_string()
                                    }
                                })
                            })
                            .collect();
                        redacted
                            .details
                            .insert("args".to_string(), serde_json::json!(redacted_args));
                    }
                }
                redacted
            })
            .collect()
    }
}

fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn contains_secret(s: &str) -> bool {
    let secret_patterns = [
        "password",
        "token",
        "api_key",
        "secret",
        "key",
        "credential",
        "sk-",
        "ghp_",
        "gho_",
        "glpat-",
        "xox",
    ];
    let s_lower = s.to_lowercase();
    secret_patterns.iter().any(|p| s_lower.contains(*p))
}

impl Default for AuditTrail {
    fn default() -> Self {
        Self::new(PathBuf::from(".chatbot/audit.log"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_log_event() {
        let temp = tempfile::TempDir::new().unwrap();
        let trail = AuditTrail::new(temp.path().join("audit.log"));

        let event = AuditEvent {
            timestamp: 1234567890,
            event_type: AuditEventType::ToolUsed,
            session_id: "test-session".to_string(),
            details: HashMap::new(),
        };

        let result = trail.log_event(event);
        assert!(result.is_ok());
    }

    #[test]
    fn test_log_tool_used() {
        let temp = tempfile::TempDir::new().unwrap();
        let trail = AuditTrail::new(temp.path().join("audit.log"));

        let result = trail.log_tool_used("session-1", "list_dir", &[]);
        assert!(result.is_ok());
    }

    #[test]
    fn test_redact_sensitive() {
        let events = vec![AuditEvent {
            timestamp: 1234567890,
            event_type: AuditEventType::ToolUsed,
            session_id: "test".to_string(),
            details: {
                let mut d = HashMap::new();
                d.insert(
                    "args".to_string(),
                    serde_json::json!(["password=secret123"]),
                );
                d
            },
        }];

        let trail = AuditTrail::new(PathBuf::from("/tmp/test.log"));
        let redacted = trail.redact_sensitive_events(&events);
        assert!(
            redacted[0].details.get("args").unwrap().as_array().unwrap()[0]
                .as_str()
                .unwrap()
                .contains("REDACTED")
        );
    }

    // Task 125: Audit trail tests

    #[test]
    fn test_audit_trail_append_and_flush() {
        let temp = tempfile::TempDir::new().unwrap();
        let trail = AuditTrail::new(temp.path().join("audit.jsonl"));

        trail
            .log_event(AuditEvent {
                timestamp: 1000,
                event_type: AuditEventType::ToolUsed,
                session_id: "session-1".to_string(),
                details: HashMap::new(),
            })
            .unwrap();

        trail.flush().unwrap();

        // Verify file exists and has content
        let content = std::fs::read_to_string(temp.path().join("audit.jsonl")).unwrap();
        assert!(content.contains("session-1"));
    }

    #[test]
    fn test_audit_trail_read_events() {
        let temp = tempfile::TempDir::new().unwrap();
        let trail = AuditTrail::new(temp.path().join("audit.jsonl"));

        trail
            .log_event(AuditEvent {
                timestamp: 1000,
                event_type: AuditEventType::ToolUsed,
                session_id: "session-1".to_string(),
                details: HashMap::new(),
            })
            .unwrap();
        trail.flush().unwrap();

        let events = trail.get_events(None).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].session_id, "session-1");
    }

    #[test]
    fn test_audit_trail_read_filtered_by_session() {
        let temp = tempfile::TempDir::new().unwrap();
        let trail = AuditTrail::new(temp.path().join("audit.jsonl"));

        trail
            .log_event(AuditEvent {
                timestamp: 1000,
                event_type: AuditEventType::ToolUsed,
                session_id: "session-1".to_string(),
                details: HashMap::new(),
            })
            .unwrap();
        trail
            .log_event(AuditEvent {
                timestamp: 1001,
                event_type: AuditEventType::ToolApproved,
                session_id: "session-2".to_string(),
                details: HashMap::new(),
            })
            .unwrap();
        trail.flush().unwrap();

        let events = trail.get_events(Some("session-1")).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].session_id, "session-1");
    }

    #[test]
    fn test_audit_trail_corrupt_line_recovery() {
        let temp = tempfile::TempDir::new().unwrap();
        let log_path = temp.path().join("audit.jsonl");

        // Write valid and invalid JSON lines
        let valid_event = AuditEvent {
            timestamp: 1000,
            event_type: AuditEventType::ToolUsed,
            session_id: "session-1".to_string(),
            details: HashMap::new(),
        };
        let valid_json = serde_json::to_string(&valid_event).unwrap();
        std::fs::write(&log_path, format!("{}\n{{ invalid json\n", valid_json)).ok();

        let trail = AuditTrail::new(log_path);
        let events = trail.get_events(None).unwrap();

        // Should recover the valid event, skip the corrupt line
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn test_audit_trail_empty_log_file() {
        let temp = tempfile::TempDir::new().unwrap();
        let trail = AuditTrail::new(temp.path().join("audit.jsonl"));

        std::fs::write(temp.path().join("audit.jsonl"), "").ok();

        let events = trail.get_events(None).unwrap();
        assert_eq!(events.len(), 0);
    }

    #[test]
    fn test_audit_trail_nonexistent_log_file() {
        let temp = tempfile::TempDir::new().unwrap();
        let trail = AuditTrail::new(temp.path().join("audit.jsonl"));

        let events = trail.get_events(None).unwrap();
        assert_eq!(events.len(), 0);
    }

    #[test]
    fn test_audit_trail_log_approval_request() {
        let temp = tempfile::TempDir::new().unwrap();
        let trail = AuditTrail::new(temp.path().join("audit.log"));

        let result = trail.log_approval_request("session-1", "DeleteFile", "deleting /etc/passwd");
        assert!(result.is_ok());
    }

    #[test]
    fn test_audit_trail_log_policy_denial() {
        let temp = tempfile::TempDir::new().unwrap();
        let trail = AuditTrail::new(temp.path().join("audit.log"));

        let result = trail.log_policy_denial("session-1", "DeleteFile", "protected path");
        assert!(result.is_ok());
    }

    #[test]
    fn test_audit_trail_log_file_operation() {
        let temp = tempfile::TempDir::new().unwrap();
        let trail = AuditTrail::new(temp.path().join("audit.log"));

        let result =
            trail.log_file_operation("session-1", AuditEventType::FileRead, "/home/user/file.txt");
        assert!(result.is_ok());
    }

    #[test]
    fn test_audit_trail_redact_skips_non_secret() {
        let events = vec![AuditEvent {
            timestamp: 1234567890,
            event_type: AuditEventType::ToolUsed,
            session_id: "test".to_string(),
            details: {
                let mut d = HashMap::new();
                d.insert(
                    "args".to_string(),
                    serde_json::json!(["path=/home/user/file.txt"]),
                );
                d
            },
        }];

        let trail = AuditTrail::new(PathBuf::from("/tmp/test.log"));
        let redacted = trail.redact_sensitive_events(&events);
        // Should NOT be redacted since it doesn't contain secret patterns
        let arg = redacted[0].details.get("args").unwrap().as_array().unwrap()[0]
            .as_str()
            .unwrap();
        assert_eq!(arg, "path=/home/user/file.txt");
    }

    #[test]
    fn test_audit_trail_multiple_events_same_session() {
        let temp = tempfile::TempDir::new().unwrap();
        let trail = AuditTrail::new(temp.path().join("audit.jsonl"));

        for i in 0..5 {
            trail
                .log_event(AuditEvent {
                    timestamp: 1000 + i,
                    event_type: AuditEventType::ToolUsed,
                    session_id: "session-1".to_string(),
                    details: HashMap::new(),
                })
                .unwrap();
        }
        trail.flush().unwrap();

        let events = trail.get_events(Some("session-1")).unwrap();
        assert_eq!(events.len(), 5);
    }

    #[test]
    fn test_audit_trail_with_max_buffer_size() {
        let temp = tempfile::TempDir::new().unwrap();
        let trail = AuditTrail::new(temp.path().join("audit.jsonl")).with_max_buffer_size(3);

        // Add 3 events - should auto-flush due to buffer size
        for i in 0..3 {
            trail
                .log_event(AuditEvent {
                    timestamp: 1000 + i,
                    event_type: AuditEventType::ToolUsed,
                    session_id: format!("session-{}", i),
                    details: HashMap::new(),
                })
                .unwrap();
        }

        // Buffer should have flushed and be empty now
        let content = std::fs::read_to_string(temp.path().join("audit.jsonl")).unwrap();
        assert!(content.contains("session-0"));
        assert!(content.contains("session-1"));
        assert!(content.contains("session-2"));
    }

    #[test]
    fn test_audit_event_types() {
        // Verify all event types can be serialized
        let event_types = [
            AuditEventType::ToolUsed,
            AuditEventType::ToolApproved,
            AuditEventType::ToolDenied,
            AuditEventType::FileRead,
            AuditEventType::FileWritten,
            AuditEventType::FileDeleted,
            AuditEventType::ShellExecuted,
            AuditEventType::NetworkRequest,
            AuditEventType::ApprovalRequested,
            AuditEventType::ApprovalGranted,
            AuditEventType::ApprovalDenied,
            AuditEventType::PolicyDenied,
            AuditEventType::CheckpointCreated,
            AuditEventType::CheckpointRestored,
            AuditEventType::SessionStarted,
            AuditEventType::SessionEnded,
        ];

        for et in event_types {
            let event = AuditEvent {
                timestamp: 1234567890,
                event_type: et,
                session_id: "test".to_string(),
                details: HashMap::new(),
            };
            let json = serde_json::to_string(&event).unwrap();
            assert!(json.contains("test"));
        }
    }

    #[test]
    fn test_audit_trail_buffering() {
        let temp = tempfile::TempDir::new().unwrap();
        // Create with larger buffer so it doesn't auto-flush
        let trail = AuditTrail::new(temp.path().join("audit.jsonl")).with_max_buffer_size(100);

        for i in 0..10 {
            trail
                .log_event(AuditEvent {
                    timestamp: 1000 + i,
                    event_type: AuditEventType::ToolUsed,
                    session_id: format!("session-{}", i),
                    details: HashMap::new(),
                })
                .unwrap();
        }

        // Without explicit flush, events should be in buffer only
        let content = std::fs::read_to_string(temp.path().join("audit.jsonl"));
        // File may not exist yet or be empty since we haven't flushed
        assert!(content.is_err() || content.unwrap().is_empty());
    }
}
