use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Audit event for tracking tool calls and operator decisions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEvent {
    /// Unix timestamp in milliseconds.
    pub timestamp: u64,
    /// Name of the tool or operation.
    pub tool_name: String,
    /// Type of audit event.
    pub event_type: AuditEventType,
    /// Whether the operation succeeded.
    pub success: bool,
    /// Paths that were changed by the operation.
    pub changed_paths: Vec<String>,
    /// Redacted sensitive arguments.
    pub redacted_args: HashMap<String, String>,
    /// Duration of the operation in milliseconds.
    pub duration_ms: Option<u64>,
    /// Error message if the operation failed.
    pub error: Option<String>,
    /// Workspace root when the event was recorded.
    pub workspace_root: Option<String>,
    /// Session ID this event belongs to.
    pub session_id: Option<String>,
    /// Run ID this event belongs to.
    pub run_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum AuditEventType {
    Start,
    ApprovalRequested,
    ApprovalGranted,
    ApprovalDenied,
    Success,
    Failure,
}

impl AuditEvent {
    pub fn new(tool_name: String, event_type: AuditEventType) -> Self {
        Self {
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64,
            tool_name,
            event_type,
            success: false,
            changed_paths: vec![],
            redacted_args: HashMap::new(),
            duration_ms: None,
            error: None,
            workspace_root: None,
            session_id: None,
            run_id: None,
        }
    }

    pub fn start(tool_name: String) -> Self {
        Self::new(tool_name, AuditEventType::Start)
    }

    pub fn approval_requested(tool_name: String) -> Self {
        Self::new(tool_name, AuditEventType::ApprovalRequested)
    }

    pub fn approval_granted(tool_name: String) -> Self {
        Self::new(tool_name, AuditEventType::ApprovalGranted)
    }

    pub fn approval_denied(tool_name: String) -> Self {
        Self::new(tool_name, AuditEventType::ApprovalDenied)
    }

    pub fn success(mut self) -> Self {
        self.success = true;
        self.event_type = AuditEventType::Success;
        self
    }

    pub fn failure(mut self, error: String) -> Self {
        self.success = false;
        self.event_type = AuditEventType::Failure;
        self.error = Some(error);
        self
    }

    pub fn with_changed_paths(mut self, paths: Vec<String>) -> Self {
        self.changed_paths = paths;
        self
    }

    pub fn with_redacted_args(mut self, args: HashMap<String, String>) -> Self {
        self.redacted_args = args;
        self
    }

    pub fn with_duration_ms(mut self, ms: u64) -> Self {
        self.duration_ms = Some(ms);
        self
    }

    pub fn with_workspace_root(mut self, root: String) -> Self {
        self.workspace_root = Some(root);
        self
    }

    pub fn with_session_id(mut self, session_id: String) -> Self {
        self.session_id = Some(session_id);
        self
    }

    pub fn with_run_id(mut self, run_id: String) -> Self {
        self.run_id = Some(run_id);
        self
    }
}

pub struct AuditLogger {
    events: Vec<AuditEvent>,
    enabled: bool,
}

impl AuditLogger {
    pub fn new() -> Self {
        Self {
            events: Vec::new(),
            enabled: true,
        }
    }

    pub fn disabled() -> Self {
        Self {
            events: Vec::new(),
            enabled: false,
        }
    }

    pub fn log(&mut self, event: AuditEvent) {
        if self.enabled {
            self.events.push(event);
        }
    }

    pub fn get_events(&self) -> &[AuditEvent] {
        &self.events
    }

    pub fn clear(&mut self) {
        self.events.clear();
    }

    pub fn get_events_by_type(&self, event_type: AuditEventType) -> Vec<&AuditEvent> {
        self.events
            .iter()
            .filter(|e| e.event_type == event_type)
            .collect()
    }

    pub fn get_tool_events(&self, tool_name: &str) -> Vec<&AuditEvent> {
        self.events
            .iter()
            .filter(|e| e.tool_name == tool_name)
            .collect()
    }

    pub fn has_failures(&self) -> bool {
        self.events
            .iter()
            .any(|e| e.event_type == AuditEventType::Failure)
    }

    pub fn has_successes(&self) -> bool {
        self.events
            .iter()
            .any(|e| e.event_type == AuditEventType::Success)
    }

    /// Persist audit events to a file.
    /// Uses atomic write (temp file + rename) for crash safety.
    pub fn persist(&self, path: &PathBuf) -> std::io::Result<()> {
        if self.events.is_empty() {
            return Ok(());
        }

        let temp_path = path.with_extension("tmp");
        let file = File::create(&temp_path)?;
        let mut writer = BufWriter::new(file);

        for event in &self.events {
            let json = serde_json::to_string(event)?;
            writeln!(writer, "{}", json)?;
        }

        writer.flush()?;
        drop(writer);

        // Atomic rename
        fs::rename(&temp_path, path)?;

        Ok(())
    }

    /// Load audit events from a file.
    pub fn load(path: &PathBuf) -> std::io::Result<Vec<AuditEvent>> {
        if !path.exists() {
            return Ok(Vec::new());
        }

        let content = fs::read_to_string(path)?;
        let mut events = Vec::new();

        for line in content.lines() {
            if !line.trim().is_empty() {
                if let Ok(event) = serde_json::from_str(line) {
                    events.push(event);
                }
            }
        }

        Ok(events)
    }
}

impl Default for AuditLogger {
    fn default() -> Self {
        Self::new()
    }
}

pub fn redact_sensitive_args(args: &HashMap<String, String>) -> HashMap<String, String> {
    let sensitive_keys = [
        "password",
        "secret",
        "token",
        "key",
        "api_key",
        "credential",
        "auth",
    ];
    let mut redacted = HashMap::new();

    for (key, value) in args {
        if sensitive_keys
            .iter()
            .any(|s| key.to_lowercase().contains(s))
        {
            redacted.insert(key.clone(), "[REDACTED]".to_string());
        } else {
            redacted.insert(key.clone(), value.clone());
        }
    }

    redacted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audit_event_start() {
        let event = AuditEvent::start("read_file".to_string());
        assert_eq!(event.tool_name, "read_file");
        assert_eq!(event.event_type, AuditEventType::Start);
        assert!(!event.success);
    }

    #[test]
    fn test_audit_event_success() {
        let event = AuditEvent::new("shell".to_string(), AuditEventType::Start).success();
        assert!(event.success);
        assert_eq!(event.event_type, AuditEventType::Success);
    }

    #[test]
    fn test_audit_event_failure() {
        let event = AuditEvent::new("write_file".to_string(), AuditEventType::Start)
            .failure("Permission denied".to_string());
        assert!(!event.success);
        assert_eq!(event.event_type, AuditEventType::Failure);
        assert_eq!(event.error, Some("Permission denied".to_string()));
    }

    #[test]
    fn test_audit_logger_records_events() {
        let mut logger = AuditLogger::new();
        logger.log(AuditEvent::start("test".to_string()));
        assert_eq!(logger.get_events().len(), 1);
    }

    #[test]
    fn test_audit_logger_disabled() {
        let mut logger = AuditLogger::disabled();
        logger.log(AuditEvent::start("test".to_string()));
        assert_eq!(logger.get_events().len(), 0);
    }

    #[test]
    fn test_get_events_by_type() {
        let mut logger = AuditLogger::new();
        logger.log(AuditEvent::start("test".to_string()));
        logger.log(AuditEvent::start("test".to_string()).success());
        logger.log(AuditEvent::start("test".to_string()).failure("error".to_string()));

        let successes = logger.get_events_by_type(AuditEventType::Success);
        assert_eq!(successes.len(), 1);

        let failures = logger.get_events_by_type(AuditEventType::Failure);
        assert_eq!(failures.len(), 1);
    }

    #[test]
    fn test_get_tool_events() {
        let mut logger = AuditLogger::new();
        logger.log(AuditEvent::start("read_file".to_string()));
        logger.log(AuditEvent::start("write_file".to_string()));
        logger.log(AuditEvent::start("read_file".to_string()).success());

        let read_events = logger.get_tool_events("read_file");
        assert_eq!(read_events.len(), 2);
    }

    #[test]
    fn test_redact_sensitive_args() {
        let mut args = HashMap::new();
        args.insert("path".to_string(), "/some/path".to_string());
        args.insert("OPENAI_API_KEY".to_string(), "secret-key-123".to_string());
        args.insert("password".to_string(), "supersecret".to_string());

        let redacted = redact_sensitive_args(&args);

        assert_eq!(redacted.get("path"), Some(&"/some/path".to_string()));
        assert_eq!(
            redacted.get("OPENAI_API_KEY"),
            Some(&"[REDACTED]".to_string())
        );
        assert_eq!(redacted.get("password"), Some(&"[REDACTED]".to_string()));
    }

    #[test]
    fn test_audit_event_with_changed_paths() {
        let event = AuditEvent::start("str_replace".to_string())
            .with_changed_paths(vec!["/path/to/file.txt".to_string()]);
        assert_eq!(event.changed_paths.len(), 1);
        assert_eq!(event.changed_paths[0], "/path/to/file.txt");
    }

    #[test]
    fn test_audit_event_with_duration() {
        let event = AuditEvent::start("shell".to_string()).with_duration_ms(150);
        assert_eq!(event.duration_ms, Some(150));
    }

    #[test]
    fn test_audit_event_with_session_and_run_ids() {
        let event = AuditEvent::start("shell".to_string())
            .with_session_id("session-123".to_string())
            .with_run_id("run-456".to_string());
        assert_eq!(event.session_id, Some("session-123".to_string()));
        assert_eq!(event.run_id, Some("run-456".to_string()));
    }

    #[test]
    fn test_audit_logger_persist_and_load() {
        let temp_dir = tempfile::tempdir().unwrap();
        let audit_path = temp_dir.path().join("audit.jsonl");

        let mut logger = AuditLogger::new();
        logger.log(AuditEvent::start("test".to_string()).success());
        logger.log(AuditEvent::start("shell".to_string()).with_session_id("s1".to_string()));

        logger.persist(&audit_path).unwrap();
        assert!(audit_path.exists());

        let loaded = AuditLogger::load(&audit_path).unwrap();
        assert_eq!(loaded.len(), 2);
    }

    #[test]
    fn test_audit_logger_persist_empty() {
        let temp_dir = tempfile::tempdir().unwrap();
        let audit_path = temp_dir.path().join("audit.jsonl");

        let logger = AuditLogger::new();
        // Empty logger should not create file
        let result = logger.persist(&audit_path);
        assert!(result.is_ok());
        assert!(!audit_path.exists());
    }
}
