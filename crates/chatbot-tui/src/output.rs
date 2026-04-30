use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunConfig {
    pub prompt: String,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub approval_policy: ApprovalPolicy,
    pub timeout_seconds: Option<u64>,
    pub output_mode: OutputMode,
    pub workspace_root: Option<PathBuf>,
}

impl RunConfig {
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            prompt: prompt.into(),
            model: None,
            provider: None,
            approval_policy: ApprovalPolicy::AutoDeny,
            timeout_seconds: None,
            output_mode: OutputMode::PlainText,
            workspace_root: None,
        }
    }

    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn with_provider(mut self, provider: impl Into<String>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    pub fn with_timeout(mut self, seconds: u64) -> Self {
        self.timeout_seconds = Some(seconds);
        self
    }

    pub fn with_workspace(mut self, path: PathBuf) -> Self {
        self.workspace_root = Some(path);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ApprovalPolicy {
    AutoDeny,
    AutoAllow,
    #[default]
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OutputMode {
    #[default]
    PlainText,
    Json,
    StreamJson,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonOutput {
    pub success: bool,
    pub result: Option<String>,
    pub error: Option<String>,
    pub usage: Option<UsageInfo>,
    pub files_changed: Vec<String>,
    pub tests_run: Option<TestRunResult>,
    pub session_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageInfo {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_tokens: Option<u64>,
    pub total_tokens: u64,
    pub cost_estimate: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestRunResult {
    pub passed: u32,
    pub failed: u32,
    pub skipped: u32,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamEvent {
    pub event_type: StreamEventType,
    pub timestamp: DateTime<Utc>,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamEventType {
    Init,
    Message,
    ToolUse,
    ToolResult,
    Approval,
    Error,
    Usage,
    Result,
}

impl StreamEvent {
    pub fn new(event_type: StreamEventType, data: impl Into<serde_json::Value>) -> Self {
        Self {
            event_type,
            timestamp: Utc::now(),
            data: data.into(),
        }
    }

    pub fn init() -> Self {
        Self::new(StreamEventType::Init, serde_json::json!({}))
    }

    pub fn message(content: &str) -> Self {
        Self::new(
            StreamEventType::Message,
            serde_json::json!({ "content": content }),
        )
    }

    pub fn tool_use(tool: &str, args: &HashMap<String, serde_json::Value>) -> Self {
        Self::new(
            StreamEventType::ToolUse,
            serde_json::json!({
                "tool": tool,
                "arguments": args
            }),
        )
    }

    pub fn tool_result(tool: &str, success: bool, output: &str) -> Self {
        Self::new(
            StreamEventType::ToolResult,
            serde_json::json!({
                "tool": tool,
                "success": success,
                "output": output
            }),
        )
    }

    pub fn approval(request: &str, reason: &str) -> Self {
        Self::new(
            StreamEventType::Approval,
            serde_json::json!({
                "request": request,
                "reason": reason
            }),
        )
    }

    pub fn error(message: &str) -> Self {
        Self::new(
            StreamEventType::Error,
            serde_json::json!({ "message": message }),
        )
    }

    pub fn usage(input_tokens: u64, output_tokens: u64) -> Self {
        Self::new(
            StreamEventType::Usage,
            serde_json::json!({
                "input_tokens": input_tokens,
                "output_tokens": output_tokens
            }),
        )
    }

    pub fn result(success: bool, summary: &str) -> Self {
        Self::new(
            StreamEventType::Result,
            serde_json::json!({
                "success": success,
                "summary": summary
            }),
        )
    }

    pub fn to_json_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

pub struct OutputManager {
    mode: OutputMode,
    stream_enabled: bool,
    event_buffer: Vec<StreamEvent>,
}

impl OutputManager {
    pub fn new(mode: OutputMode) -> Self {
        Self {
            mode,
            stream_enabled: matches!(mode, OutputMode::StreamJson),
            event_buffer: Vec::new(),
        }
    }

    pub fn emit(&mut self, event: StreamEvent) {
        if self.stream_enabled {
            println!("{}", event.to_json_line());
        }
        self.event_buffer.push(event);
    }

    pub fn emit_init(&mut self, _session_id: &str) {
        self.emit(StreamEvent::init());
    }

    pub fn emit_message(&mut self, content: &str) {
        self.emit(StreamEvent::message(content));
    }

    pub fn emit_tool_use(&mut self, tool: &str, args: &HashMap<String, serde_json::Value>) {
        self.emit(StreamEvent::tool_use(tool, args));
    }

    pub fn emit_tool_result(&mut self, tool: &str, success: bool, output: &str) {
        self.emit(StreamEvent::tool_result(tool, success, output));
    }

    pub fn emit_approval(&mut self, request: &str, reason: &str) {
        self.emit(StreamEvent::approval(request, reason));
    }

    pub fn emit_error(&mut self, message: &str) {
        self.emit(StreamEvent::error(message));
    }

    pub fn emit_result(&mut self, success: bool, summary: &str) {
        self.emit(StreamEvent::result(success, summary));
    }

    pub fn get_json_output(&self, success: bool, error: Option<String>) -> JsonOutput {
        JsonOutput {
            success,
            result: Some("Task completed".to_string()),
            error,
            usage: None,
            files_changed: Vec::new(),
            tests_run: None,
            session_id: "run-1".to_string(),
        }
    }

    pub fn print_json_output(&self, output: &JsonOutput) {
        if matches!(self.mode, OutputMode::Json) {
            println!(
                "{}",
                serde_json::to_string_pretty(output).unwrap_or_default()
            );
        }
    }
}

impl Default for OutputManager {
    fn default() -> Self {
        Self::new(OutputMode::PlainText)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_run_config_new() {
        let config = RunConfig::new("Hello world");
        assert_eq!(config.prompt, "Hello world");
        assert!(config.model.is_none());
    }

    #[test]
    fn test_run_config_with_options() {
        let config = RunConfig::new("test")
            .with_model("claude-opus-4-7")
            .with_provider("anthropic")
            .with_timeout(300)
            .with_workspace(PathBuf::from("/tmp"));

        assert_eq!(config.model, Some("claude-opus-4-7".to_string()));
        assert_eq!(config.provider, Some("anthropic".to_string()));
        assert_eq!(config.timeout_seconds, Some(300));
        assert!(config.workspace_root.is_some());
    }

    #[test]
    fn test_approval_policy_default() {
        assert_eq!(ApprovalPolicy::default(), ApprovalPolicy::Manual);
    }

    #[test]
    fn test_output_mode_default() {
        assert_eq!(OutputMode::default(), OutputMode::PlainText);
    }

    #[test]
    fn test_stream_event_init() {
        let event = StreamEvent::init();
        assert_eq!(event.event_type, StreamEventType::Init);
    }

    #[test]
    fn test_stream_event_message() {
        let event = StreamEvent::message("Hello");
        assert_eq!(event.event_type, StreamEventType::Message);
        let data = event.data.as_object().unwrap();
        assert_eq!(data["content"], "Hello");
    }

    #[test]
    fn test_stream_event_tool_use() {
        let mut args = HashMap::new();
        args.insert("path".to_string(), serde_json::json!("/tmp/test"));

        let event = StreamEvent::tool_use("ReadFile", &args);
        assert_eq!(event.event_type, StreamEventType::ToolUse);
    }

    #[test]
    fn test_stream_event_to_json_line() {
        let event = StreamEvent::message("test");
        let json = event.to_json_line();
        assert!(json.contains("Message"));
    }

    #[test]
    fn test_output_manager_new() {
        let manager = OutputManager::new(OutputMode::Json);
        assert!(!manager.stream_enabled);
    }

    #[test]
    fn test_output_manager_stream_enabled() {
        let manager = OutputManager::new(OutputMode::StreamJson);
        assert!(manager.stream_enabled);
    }

    #[test]
    fn test_json_output_serialization() {
        let output = JsonOutput {
            success: true,
            result: Some("done".to_string()),
            error: None,
            usage: None,
            files_changed: vec!["main.rs".to_string()],
            tests_run: None,
            session_id: "test-1".to_string(),
        };

        let json = serde_json::to_string(&output).unwrap();
        assert!(json.contains("test-1"));
        assert!(json.contains("main.rs"));
    }

    #[test]
    fn test_usage_info() {
        let usage = UsageInfo {
            input_tokens: 100,
            output_tokens: 50,
            cached_tokens: Some(20),
            total_tokens: 150,
            cost_estimate: Some(0.01),
        };

        let json = serde_json::to_string(&usage).unwrap();
        assert!(json.contains("100"));
        assert!(json.contains("0.01"));
    }

    #[test]
    fn test_test_run_result() {
        let result = TestRunResult {
            passed: 10,
            failed: 1,
            skipped: 2,
            duration_ms: 5000,
        };

        assert_eq!(result.passed, 10);
        assert_eq!(result.failed, 1);
    }

    // Task 177: JSON and stream-JSON output stabilization tests

    #[test]
    fn test_stream_event_types_all_variants() {
        // Verify all StreamEventType variants exist
        let types = [
            StreamEventType::Init,
            StreamEventType::Message,
            StreamEventType::ToolUse,
            StreamEventType::ToolResult,
            StreamEventType::Approval,
            StreamEventType::Error,
            StreamEventType::Usage,
            StreamEventType::Result,
        ];
        assert_eq!(types.len(), 8);
    }

    #[test]
    fn test_stream_event_serialization_all_types() {
        // Test that all event types serialize correctly
        let events = vec![
            StreamEvent::init(),
            StreamEvent::message("test"),
            StreamEvent::tool_use("ReadFile", &HashMap::new()),
            StreamEvent::tool_result("ReadFile", true, "content"),
            StreamEvent::approval("WriteFile", "modifying files"),
            StreamEvent::error("something failed"),
            StreamEvent::usage(100, 50),
            StreamEvent::result(true, "completed"),
        ];

        for event in events {
            let json = serde_json::to_string(&event).unwrap();
            assert!(!json.is_empty(), "Event should serialize to non-empty JSON");
            // Verify it's valid JSON by parsing it back
            let parsed: StreamEvent = serde_json::from_str(&json).unwrap();
            assert_eq!(event.event_type, parsed.event_type);
        }
    }

    #[test]
    fn test_stream_event_json_format() {
        let event = StreamEvent::message("Hello, world!");
        let json = event.to_json_line();

        // Should be a single line JSON
        assert!(!json.contains("\n"));
        // Should parse as JSON
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(parsed.is_object());
        assert!(parsed.get("event_type").is_some());
        assert!(parsed.get("timestamp").is_some());
        assert!(parsed.get("data").is_some());
    }

    #[test]
    fn test_stream_event_timestamp_is_valid() {
        let event = StreamEvent::message("test");
        // Timestamp should be a valid ISO 8601 string
        let ts_str = event.timestamp.to_rfc3339();
        assert!(ts_str.contains("-"));
        assert!(ts_str.contains(":"));
    }

    #[test]
    fn test_json_output_all_fields() {
        let output = JsonOutput {
            success: true,
            result: Some("operation completed".to_string()),
            error: None,
            usage: Some(UsageInfo {
                input_tokens: 1000,
                output_tokens: 500,
                cached_tokens: Some(100),
                total_tokens: 1500,
                cost_estimate: Some(0.05),
            }),
            files_changed: vec!["src/main.rs".to_string(), "src/lib.rs".to_string()],
            tests_run: Some(TestRunResult {
                passed: 50,
                failed: 0,
                skipped: 5,
                duration_ms: 30000,
            }),
            session_id: "sess-abc123".to_string(),
        };

        let json = serde_json::to_string(&output).unwrap();

        // Verify all fields are present
        assert!(json.contains("\"success\":true"));
        assert!(json.contains("\"result\":"));
        assert!(json.contains("\"usage\":"));
        assert!(json.contains("\"files_changed\":"));
        assert!(json.contains("\"tests_run\":"));
        assert!(json.contains("\"session_id\":\"sess-abc123\""));
    }

    #[test]
    fn test_json_output_failure_case() {
        let output = JsonOutput {
            success: false,
            result: None,
            error: Some("Permission denied".to_string()),
            usage: None,
            files_changed: Vec::new(),
            tests_run: None,
            session_id: "sess-err".to_string(),
        };

        let json = serde_json::to_string(&output).unwrap();
        assert!(json.contains("\"success\":false"));
        assert!(json.contains("\"error\":\"Permission denied\""));
    }

    #[test]
    fn test_run_config_complete() {
        let config = RunConfig::new("analyze code")
            .with_model("claude-opus-4-7")
            .with_provider("anthropic")
            .with_timeout(600)
            .with_workspace(PathBuf::from("/project"));

        // Verify all fields
        assert_eq!(config.prompt, "analyze code");
        assert_eq!(config.model, Some("claude-opus-4-7".to_string()));
        assert_eq!(config.provider, Some("anthropic".to_string()));
        assert_eq!(config.timeout_seconds, Some(600));
        assert_eq!(config.workspace_root, Some(PathBuf::from("/project")));
    }

    #[test]
    fn test_output_mode_serialization() {
        let modes = vec![
            OutputMode::PlainText,
            OutputMode::Json,
            OutputMode::StreamJson,
        ];
        for mode in modes {
            let json = serde_json::to_string(&mode).unwrap();
            let parsed: OutputMode = serde_json::from_str(&json).unwrap();
            assert_eq!(mode, parsed);
        }
    }

    #[test]
    fn test_approval_policy_serialization() {
        let policies = vec![
            ApprovalPolicy::AutoDeny,
            ApprovalPolicy::AutoAllow,
            ApprovalPolicy::Manual,
        ];
        for policy in policies {
            let json = serde_json::to_string(&policy).unwrap();
            let parsed: ApprovalPolicy = serde_json::from_str(&json).unwrap();
            assert_eq!(policy, parsed);
        }
    }

    #[test]
    fn test_stream_event_approval_data() {
        let event = StreamEvent::approval("WriteFile", "Creating new file");
        let data = event.data;
        let obj = data.as_object().unwrap();
        assert_eq!(obj.get("request").unwrap(), "WriteFile");
        assert_eq!(obj.get("reason").unwrap(), "Creating new file");
    }

    #[test]
    fn test_stream_event_error_data() {
        let event = StreamEvent::error("Connection timeout");
        let data = event.data;
        let obj = data.as_object().unwrap();
        assert_eq!(obj.get("message").unwrap(), "Connection timeout");
    }

    #[test]
    fn test_stream_event_usage_data() {
        let event = StreamEvent::usage(5000, 2500);
        let data = event.data;
        let obj = data.as_object().unwrap();
        assert_eq!(obj.get("input_tokens").unwrap(), 5000);
        assert_eq!(obj.get("output_tokens").unwrap(), 2500);
    }

    #[test]
    fn test_stream_event_result_data() {
        let event = StreamEvent::result(true, "All tests passed");
        let data = event.data;
        let obj = data.as_object().unwrap();
        assert_eq!(obj.get("success").unwrap(), true);
        assert_eq!(obj.get("summary").unwrap(), "All tests passed");
    }

    #[test]
    fn test_output_manager_emit_all_event_types() {
        let mut manager = OutputManager::new(OutputMode::StreamJson);

        // All events should be buffered
        manager.emit_init("test-session");
        manager.emit_message("test");
        manager.emit_tool_use("ReadFile", &HashMap::new());
        manager.emit_tool_result("ReadFile", true, "ok");
        manager.emit_approval("WriteFile", "test");
        manager.emit_error("failed");
        manager.emit_result(true, "done");

        assert_eq!(manager.event_buffer.len(), 7);
    }

    #[test]
    fn test_output_manager_plain_text_mode_no_stream() {
        let mut manager = OutputManager::new(OutputMode::PlainText);
        assert!(!manager.stream_enabled);

        // Events should still be buffered but not printed
        manager.emit_message("test");
        assert_eq!(manager.event_buffer.len(), 1);
    }

    #[test]
    fn test_json_output_deserialization() {
        let json = r#"{
            "success": true,
            "result": "completed",
            "error": null,
            "usage": {"input_tokens": 100, "output_tokens": 50, "cached_tokens": null, "total_tokens": 150, "cost_estimate": null},
            "files_changed": ["a.txt"],
            "tests_run": null,
            "session_id": "test"
        }"#;

        let output: JsonOutput = serde_json::from_str(json).unwrap();
        assert!(output.success);
        assert_eq!(output.result.unwrap(), "completed");
        assert_eq!(output.usage.unwrap().input_tokens, 100);
    }
}
