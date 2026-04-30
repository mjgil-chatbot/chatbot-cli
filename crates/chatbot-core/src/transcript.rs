use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TranscriptEvent {
    Message {
        timestamp: String,
        role: String,
        content: String,
    },
    ModelRequest {
        timestamp: String,
        model: String,
        message_count: usize,
        tool_count: Option<usize>,
    },
    ToolUse {
        timestamp: String,
        tool_name: String,
        tool_call_id: String,
        arguments: serde_json::Value,
    },
    ToolResult {
        timestamp: String,
        tool_call_id: String,
        success: bool,
        output: String,
    },
    Approval {
        timestamp: String,
        tool_name: String,
        approved: bool,
        reason: Option<String>,
    },
    Usage {
        timestamp: String,
        input_tokens: usize,
        output_tokens: usize,
        total_tokens: usize,
    },
    Checkpoint {
        timestamp: String,
        checkpoint_id: String,
        description: String,
        files_changed: Vec<String>,
    },
    Error {
        timestamp: String,
        error_type: String,
        message: String,
        recoverable: bool,
    },
    FinalResult {
        timestamp: String,
        summary: String,
        tool_count: usize,
        total_usage: UsageSummary,
    },
    SessionStart {
        timestamp: String,
        session_id: String,
        working_directory: PathBuf,
    },
    SessionEnd {
        timestamp: String,
        session_id: String,
        reason: String,
    },
    ShellCommand {
        timestamp: String,
        command: String,
        cwd: PathBuf,
        exit_code: Option<i32>,
    },
    ApprovalRequired {
        timestamp: String,
        tool_name: String,
        risk_class: String,
        arguments: serde_json::Value,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageSummary {
    pub input_tokens: usize,
    pub output_tokens: usize,
    pub total_tokens: usize,
    pub tool_calls: usize,
}

impl TranscriptEvent {
    pub fn message(role: &str, content: &str) -> Self {
        Self::Message {
            timestamp: chrono::Utc::now().to_rfc3339(),
            role: role.to_string(),
            content: content.to_string(),
        }
    }

    pub fn model_request(model: &str, message_count: usize, tool_count: Option<usize>) -> Self {
        Self::ModelRequest {
            timestamp: chrono::Utc::now().to_rfc3339(),
            model: model.to_string(),
            message_count,
            tool_count,
        }
    }

    pub fn tool_use(tool_name: &str, tool_call_id: &str, arguments: serde_json::Value) -> Self {
        Self::ToolUse {
            timestamp: chrono::Utc::now().to_rfc3339(),
            tool_name: tool_name.to_string(),
            tool_call_id: tool_call_id.to_string(),
            arguments,
        }
    }

    pub fn tool_result(tool_call_id: &str, success: bool, output: &str) -> Self {
        Self::ToolResult {
            timestamp: chrono::Utc::now().to_rfc3339(),
            tool_call_id: tool_call_id.to_string(),
            success,
            output: output.to_string(),
        }
    }

    pub fn approval(tool_name: &str, approved: bool, reason: Option<&str>) -> Self {
        Self::Approval {
            timestamp: chrono::Utc::now().to_rfc3339(),
            tool_name: tool_name.to_string(),
            approved,
            reason: reason.map(|s| s.to_string()),
        }
    }

    pub fn usage(input_tokens: usize, output_tokens: usize, total_tokens: usize) -> Self {
        Self::Usage {
            timestamp: chrono::Utc::now().to_rfc3339(),
            input_tokens,
            output_tokens,
            total_tokens,
        }
    }

    pub fn checkpoint(checkpoint_id: &str, description: &str, files_changed: Vec<String>) -> Self {
        Self::Checkpoint {
            timestamp: chrono::Utc::now().to_rfc3339(),
            checkpoint_id: checkpoint_id.to_string(),
            description: description.to_string(),
            files_changed,
        }
    }

    pub fn error(error_type: &str, message: &str, recoverable: bool) -> Self {
        Self::Error {
            timestamp: chrono::Utc::now().to_rfc3339(),
            error_type: error_type.to_string(),
            message: message.to_string(),
            recoverable,
        }
    }

    pub fn final_result(summary: &str, tool_count: usize, total_usage: UsageSummary) -> Self {
        Self::FinalResult {
            timestamp: chrono::Utc::now().to_rfc3339(),
            summary: summary.to_string(),
            tool_count,
            total_usage,
        }
    }
}

pub struct TranscriptEmitter {
    events: Vec<TranscriptEvent>,
    listener: Option<Arc<dyn Fn(&TranscriptEvent) + Send + Sync>>,
}

impl TranscriptEmitter {
    pub fn new() -> Self {
        Self {
            events: Vec::new(),
            listener: None,
        }
    }

    pub fn with_listener(listener: Arc<dyn Fn(&TranscriptEvent) + Send + Sync>) -> Self {
        Self {
            events: Vec::new(),
            listener: Some(listener),
        }
    }

    pub fn emit(&mut self, event: TranscriptEvent) {
        if let Some(listener) = &self.listener {
            listener(&event);
        }
        self.events.push(event);
    }

    pub fn drain(&mut self) -> Vec<TranscriptEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn events(&self) -> &[TranscriptEvent] {
        &self.events
    }
}

impl Default for TranscriptEmitter {
    fn default() -> Self {
        Self::new()
    }
}

// Task 133: Transcript Store - JSONL-based persistent transcript storage

use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::sync::Mutex;

pub struct TranscriptStore {
    path: PathBuf,
    writer: Mutex<Option<File>>,
}

impl TranscriptStore {
    pub fn new(path: PathBuf) -> io::Result<Self> {
        let store = Self {
            path,
            writer: Mutex::new(None),
        };
        Ok(store)
    }

    pub fn open(&self) -> io::Result<()> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        let mut writer = self.writer.lock().unwrap();
        *writer = Some(file);
        Ok(())
    }

    pub fn append(&self, event: &TranscriptEvent) -> io::Result<()> {
        let mut writer = self.writer.lock().unwrap();
        if let Some(ref mut file) = *writer {
            let json = serde_json::to_string(event).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("JSON serialization failed: {}", e),
                )
            })?;
            writeln!(file, "{}", json)?;
            file.flush()?;
        }
        Ok(())
    }

    pub fn append_atomic(&self, event: &TranscriptEvent) -> io::Result<()> {
        // Write to temp file first, then rename for atomicity
        let temp_path = format!("{}.tmp", self.path.display());
        let json = serde_json::to_string(event).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("JSON serialization failed: {}", e),
            )
        })?;
        let mut temp_file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&temp_path)?;
        writeln!(temp_file, "{}", json)?;
        temp_file.flush()?;
        std::fs::rename(&temp_path, &self.path)?;
        // Re-open for future appends
        drop(temp_file);
        self.open()?;
        Ok(())
    }

    pub fn read_all(&self) -> io::Result<Vec<TranscriptEvent>> {
        let file = File::open(&self.path)?;
        let reader = BufReader::new(file);
        let mut events = Vec::new();
        for line in reader.lines() {
            let line = line?;
            if line.is_empty() {
                continue;
            }
            match serde_json::from_str::<TranscriptEvent>(&line) {
                Ok(event) => events.push(event),
                Err(_) => continue, // Skip malformed lines
            }
        }
        Ok(events)
    }

    pub fn read_with_recovery(&self) -> io::Result<(Vec<TranscriptEvent>, Vec<String>)> {
        // Returns (valid events, corrupted lines for inspection)
        let file = File::open(&self.path)?;
        let reader = BufReader::new(file);
        let mut events = Vec::new();
        let mut corrupted = Vec::new();
        for line in reader.lines() {
            let line = line?;
            if line.is_empty() {
                continue;
            }
            match serde_json::from_str::<TranscriptEvent>(&line) {
                Ok(event) => events.push(event),
                Err(e) => corrupted.push(format!("{}: {}", e, line)),
            }
        }
        Ok((events, corrupted))
    }

    pub fn validate_schema(&self) -> io::Result<Vec<String>> {
        let file = File::open(&self.path)?;
        let reader = BufReader::new(file);
        let mut errors = Vec::new();
        for (i, line) in reader.lines().enumerate() {
            let line = line?;
            if line.is_empty() {
                continue;
            }
            if let Err(e) = serde_json::from_str::<TranscriptEvent>(&line) {
                errors.push(format!("Line {}: {}", i + 1, e));
            }
        }
        Ok(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transcript_event_message() {
        let event = TranscriptEvent::message("user", "Hello world");
        assert!(matches!(event, TranscriptEvent::Message { .. }));
        if let TranscriptEvent::Message { role, content, .. } = event {
            assert_eq!(role, "user");
            assert_eq!(content, "Hello world");
        }
    }

    #[test]
    fn test_transcript_event_tool_use() {
        let args = serde_json::json!({"path": "/src/main.rs"});
        let event = TranscriptEvent::tool_use("ReadFile", "call_123", args.clone());
        assert!(matches!(event, TranscriptEvent::ToolUse { .. }));
        if let TranscriptEvent::ToolUse {
            tool_name,
            tool_call_id,
            arguments,
            ..
        } = event
        {
            assert_eq!(tool_name, "ReadFile");
            assert_eq!(tool_call_id, "call_123");
            assert_eq!(arguments, args);
        }
    }

    #[test]
    fn test_transcript_event_tool_result() {
        let event = TranscriptEvent::tool_result("call_123", true, "File contents");
        assert!(matches!(event, TranscriptEvent::ToolResult { .. }));
        if let TranscriptEvent::ToolResult {
            success, output, ..
        } = event
        {
            assert!(success);
            assert_eq!(output, "File contents");
        }
    }

    #[test]
    fn test_transcript_event_usage() {
        let event = TranscriptEvent::usage(100, 50, 150);
        assert!(matches!(event, TranscriptEvent::Usage { .. }));
        if let TranscriptEvent::Usage {
            input_tokens,
            output_tokens,
            total_tokens,
            ..
        } = event
        {
            assert_eq!(input_tokens, 100);
            assert_eq!(output_tokens, 50);
            assert_eq!(total_tokens, 150);
        }
    }

    #[test]
    fn test_transcript_event_error() {
        let event = TranscriptEvent::error("timeout", "Request timed out", true);
        assert!(matches!(event, TranscriptEvent::Error { .. }));
        if let TranscriptEvent::Error {
            error_type,
            recoverable,
            ..
        } = event
        {
            assert_eq!(error_type, "timeout");
            assert!(recoverable);
        }
    }

    #[test]
    fn test_transcript_event_checkpoint() {
        let files = vec!["src/main.rs".to_string(), "src/lib.rs".to_string()];
        let event = TranscriptEvent::checkpoint("ckpt_1", "Initial implementation", files.clone());
        assert!(matches!(event, TranscriptEvent::Checkpoint { .. }));
        if let TranscriptEvent::Checkpoint { files_changed, .. } = event {
            assert_eq!(files_changed.len(), 2);
        }
    }

    #[test]
    fn test_transcript_emitter() {
        let mut emitter = TranscriptEmitter::new();
        emitter.emit(TranscriptEvent::message("user", "Test"));
        emitter.emit(TranscriptEvent::message("assistant", "Response"));

        assert_eq!(emitter.events().len(), 2);

        let drained = emitter.drain();
        assert_eq!(drained.len(), 2);
        assert_eq!(emitter.events().len(), 0);
    }

    #[test]
    fn test_usage_summary() {
        let usage = UsageSummary {
            input_tokens: 100,
            output_tokens: 50,
            total_tokens: 150,
            tool_calls: 3,
        };
        let json = serde_json::to_string(&usage).unwrap();
        assert!(json.contains("100"));
        assert!(json.contains("3"));
    }

    #[test]
    fn test_final_result_event() {
        let usage = UsageSummary {
            input_tokens: 100,
            output_tokens: 50,
            total_tokens: 150,
            tool_calls: 3,
        };
        let event = TranscriptEvent::final_result("Task completed successfully", 5, usage);
        assert!(matches!(event, TranscriptEvent::FinalResult { .. }));
    }

    #[test]
    fn test_session_events() {
        let start = TranscriptEvent::SessionStart {
            timestamp: "2024-01-01T00:00:00Z".to_string(),
            session_id: "sess_123".to_string(),
            working_directory: PathBuf::from("/workspace"),
        };
        assert!(matches!(start, TranscriptEvent::SessionStart { .. }));

        let end = TranscriptEvent::SessionEnd {
            timestamp: "2024-01-01T00:05:00Z".to_string(),
            session_id: "sess_123".to_string(),
            reason: "completed".to_string(),
        };
        assert!(matches!(end, TranscriptEvent::SessionEnd { .. }));
    }

    // Task 133: Transcript Store tests

    #[test]
    fn test_transcript_store_append() {
        let temp_path = std::env::temp_dir().join("test_transcript_append.jsonl");
        let store = TranscriptStore::new(temp_path.clone()).unwrap();
        store.open().unwrap();

        let event = TranscriptEvent::message("user", "Hello");
        store.append(&event).unwrap();

        drop(store);

        // Verify file was written
        let content = std::fs::read_to_string(&temp_path).unwrap();
        assert!(content.contains("Hello"));
        std::fs::remove_file(&temp_path).ok();
    }

    #[test]
    fn test_transcript_store_read_all() {
        let temp_path = std::env::temp_dir().join("test_transcript_read.jsonl");
        std::fs::write(&temp_path, "").ok();

        {
            let store = TranscriptStore::new(temp_path.clone()).unwrap();
            store.open().unwrap();

            let event1 = TranscriptEvent::message("user", "First");
            let event2 = TranscriptEvent::message("assistant", "Second");
            store.append(&event1).unwrap();
            store.append(&event2).unwrap();
        }

        let store = TranscriptStore::new(temp_path.clone()).unwrap();
        let events = store.read_all().unwrap();
        assert_eq!(events.len(), 2);
        std::fs::remove_file(&temp_path).ok();
    }

    #[test]
    fn test_transcript_store_corrupt_recovery() {
        let temp_path = std::env::temp_dir().join("test_transcript_corrupt.jsonl");

        // Write valid and invalid lines
        let valid_event = TranscriptEvent::message("user", "Valid");
        let valid_json = serde_json::to_string(&valid_event).unwrap();
        std::fs::write(&temp_path, format!("{}\n{{ invalid json\n", valid_json)).ok();

        let store = TranscriptStore::new(temp_path.clone()).unwrap();
        let (events, corrupted) = store.read_with_recovery().unwrap();

        assert_eq!(events.len(), 1); // Only valid event parsed
        assert_eq!(corrupted.len(), 1); // One corrupted line
        std::fs::remove_file(&temp_path).ok();
    }

    #[test]
    fn test_transcript_store_validate_schema() {
        let temp_path = std::env::temp_dir().join("test_transcript_validate.jsonl");

        let valid_event = TranscriptEvent::message("user", "Valid");
        let valid_json = serde_json::to_string(&valid_event).unwrap();
        std::fs::write(&temp_path, format!("{}\n{{ bad line\n", valid_json)).ok();

        let store = TranscriptStore::new(temp_path.clone()).unwrap();
        let errors = store.validate_schema().unwrap();

        assert_eq!(errors.len(), 1);
        std::fs::remove_file(&temp_path).ok();
    }

    #[test]
    fn test_transcript_store_empty_file() {
        let temp_path = std::env::temp_dir().join("test_transcript_empty.jsonl");
        std::fs::write(&temp_path, "").ok();

        let store = TranscriptStore::new(temp_path.clone()).unwrap();
        let events = store.read_all().unwrap();

        assert_eq!(events.len(), 0);
        std::fs::remove_file(&temp_path).ok();
    }

    #[test]
    fn test_transcript_store_multiple_event_types() {
        let temp_path = std::env::temp_dir().join("test_transcript_types.jsonl");
        {
            let store = TranscriptStore::new(temp_path.clone()).unwrap();
            store.open().unwrap();

            let msg = TranscriptEvent::message("user", "Test");
            let usage = TranscriptEvent::usage(100, 50, 150);
            let ckpt = TranscriptEvent::checkpoint("c1", "Test checkpoint", vec![]);

            store.append(&msg).unwrap();
            store.append(&usage).unwrap();
            store.append(&ckpt).unwrap();
        }

        let store = TranscriptStore::new(temp_path.clone()).unwrap();
        let events = store.read_all().unwrap();
        assert_eq!(events.len(), 3);
        std::fs::remove_file(&temp_path).ok();
    }
}
