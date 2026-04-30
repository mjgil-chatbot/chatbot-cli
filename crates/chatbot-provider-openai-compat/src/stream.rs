//! Stream parsing for OpenAI-compatible providers.
//!
//! Handles SSE and chunked response parsing for streaming responses.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Stream event types from OpenAI-compatible APIs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StreamEvent {
    Content(ContentEvent),
    ToolCall(ToolCallEvent),
    Done,
    Error(StreamError),
    Usage(UsageEvent),
    Unknown(Value),
}

/// Tool call event from streaming response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallEvent {
    pub id: String,
    pub name: String,
    pub arguments: Value,
    pub index: Option<u32>,
}

/// Usage event for tracking token consumption.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageEvent {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentEvent {
    pub delta: String,
    pub index: Option<u32>,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamError {
    pub code: Option<String>,
    pub message: String,
}

/// Parser for OpenAI-compatible streaming responses.
pub struct OpenAIStreamParser {
    buffer: String,
}

impl OpenAIStreamParser {
    /// Create a new stream parser.
    pub fn new() -> Self {
        Self {
            buffer: String::new(),
        }
    }

    /// Parse a single SSE line.
    pub fn parse_line(&mut self, line: &str) -> Option<StreamEvent> {
        if line.is_empty() || !line.starts_with("data:") {
            return None;
        }

        let data = line.trim_start_matches("data:").trim();
        if data.is_empty() || data == "[DONE]" {
            return Some(StreamEvent::Done);
        }

        let json: Value = serde_json::from_str(data).ok()?;

        // Check for error
        if let Some(error_obj) = json.get("error") {
            return Some(StreamEvent::Error(StreamError {
                code: error_obj
                    .get("code")
                    .and_then(|v| v.as_str())
                    .map(String::from),
                message: error_obj
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Unknown error")
                    .to_string(),
            }));
        }

        // Extract delta content
        let delta = json
            .get("choices")
            .and_then(|c| c.as_array())
            .and_then(|c| c.first())
            .and_then(|choice| choice.get("delta"))
            .and_then(|d| d.get("content"))
            .and_then(|v| v.as_str())
            .map(String::from);

        let index = json
            .get("choices")
            .and_then(|c| c.as_array())
            .and_then(|c| c.first())
            .and_then(|choice| choice.get("index"))
            .and_then(|v| v.as_u64())
            .map(|v| v as u32);

        let finish_reason = json
            .get("choices")
            .and_then(|c| c.as_array())
            .and_then(|c| c.first())
            .and_then(|choice| choice.get("finish_reason"))
            .and_then(|v| v.as_str())
            .map(String::from);

        if let Some(text) = delta {
            return Some(StreamEvent::Content(ContentEvent {
                delta: text,
                index,
                finish_reason,
            }));
        }

        // Extract tool call
        if let Some(tool_call) = self.parse_tool_call(&json, index) {
            return Some(StreamEvent::ToolCall(tool_call));
        }

        // Extract usage
        if let Some(usage) = self.parse_usage(&json) {
            return Some(StreamEvent::Usage(usage));
        }

        Some(StreamEvent::Unknown(json))
    }

    /// Parse a tool call from JSON.
    fn parse_tool_call(&self, json: &Value, index: Option<u32>) -> Option<ToolCallEvent> {
        let choices = json.get("choices")?.as_array()?.first()?;
        let delta = choices.get("delta")?;
        let tool_calls = delta.get("tool_calls")?.as_array()?.first()?;

        let id = tool_calls.get("id")?.as_str()?.to_string();
        let name = tool_calls
            .get("function")?
            .get("name")?
            .as_str()?
            .to_string();
        let arguments = tool_calls
            .get("function")?
            .get("arguments")
            .cloned()
            .unwrap_or(Value::Null);

        Some(ToolCallEvent {
            id,
            name,
            arguments,
            index,
        })
    }

    /// Parse usage from JSON.
    fn parse_usage(&self, json: &Value) -> Option<UsageEvent> {
        let usage = json.get("usage")?;

        Some(UsageEvent {
            prompt_tokens: usage.get("prompt_tokens")?.as_u64()? as u32,
            completion_tokens: usage.get("completion_tokens")?.as_u64()? as u32,
            total_tokens: usage.get("total_tokens")?.as_u64()? as u32,
        })
    }

    /// Parse a complete SSE message (multiple lines).
    pub fn parse_sse(&mut self, sse_data: &str) -> Vec<StreamEvent> {
        let mut events = Vec::new();
        for line in sse_data.lines() {
            if let Some(event) = self.parse_line(line) {
                events.push(event);
            }
        }
        events
    }

    /// Reset the parser buffer.
    pub fn reset(&mut self) {
        self.buffer.clear();
    }
}

impl Default for OpenAIStreamParser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stream_parser_new() {
        let parser = OpenAIStreamParser::new();
        assert!(parser.buffer.is_empty());
    }

    #[test]
    fn test_parse_content_delta() {
        let mut parser = OpenAIStreamParser::new();
        let line = r#"data: {"choices": [{"delta": {"content": "Hello"}, "index": 0}]}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::Content(content) = event.unwrap() {
            assert_eq!(content.delta, "Hello");
            assert_eq!(content.index, Some(0));
        }
    }

    #[test]
    fn test_parse_done_marker() {
        let mut parser = OpenAIStreamParser::new();
        let line = "data: [DONE]";
        let event = parser.parse_line(line);
        assert!(event.is_some());
        assert!(matches!(event.unwrap(), StreamEvent::Done));
    }

    #[test]
    fn test_parse_non_data_line() {
        let mut parser = OpenAIStreamParser::new();
        let event = parser.parse_line("not a data line");
        assert!(event.is_none());
    }

    #[test]
    fn test_parse_error_event() {
        let mut parser = OpenAIStreamParser::new();
        let line = r#"data: {"error": {"code": "invalid_request", "message": "bad request"}}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::Error(err) = event.unwrap() {
            assert_eq!(err.code, Some("invalid_request".to_string()));
            assert_eq!(err.message, "bad request");
        }
    }

    #[test]
    fn test_parse_sse() {
        let mut parser = OpenAIStreamParser::new();
        let sse_data = r#"data: {"choices": [{"delta": {"content": "Hello"}, "index": 0}]}
data: {"choices": [{"delta": {"content": " World"}, "index": 0}]}
data: [DONE]"#;

        let events = parser.parse_sse(sse_data);
        assert_eq!(events.len(), 3);
    }

    #[test]
    fn test_parse_tool_call_event() {
        let mut parser = OpenAIStreamParser::new();
        let line = r#"data: {"choices": [{"delta": {"tool_calls": [{"id": "call_abc", "function": {"name": "read_file", "arguments": {"path": "/src/main.rs"}}}]}, "index": 0}]}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::ToolCall(tc) = event.unwrap() {
            assert_eq!(tc.id, "call_abc");
            assert_eq!(tc.name, "read_file");
            assert!(tc.arguments.is_object());
            assert_eq!(tc.index, Some(0));
        }
    }

    #[test]
    fn test_parse_usage_event() {
        let mut parser = OpenAIStreamParser::new();
        let line = r#"data: {"usage": {"prompt_tokens": 100, "completion_tokens": 50, "total_tokens": 150}}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::Usage(usage) = event.unwrap() {
            assert_eq!(usage.prompt_tokens, 100);
            assert_eq!(usage.completion_tokens, 50);
            assert_eq!(usage.total_tokens, 150);
        }
    }

    #[test]
    fn test_parse_content_with_finish_reason() {
        let mut parser = OpenAIStreamParser::new();
        let line = r#"data: {"choices": [{"delta": {"content": "Hello"}, "finish_reason": "stop", "index": 0}]}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::Content(content) = event.unwrap() {
            assert_eq!(content.delta, "Hello");
            assert_eq!(content.finish_reason, Some("stop".to_string()));
        }
    }

    #[test]
    fn test_parse_unknown_event_type() {
        let mut parser = OpenAIStreamParser::new();
        let line = r#"data: {"type": "ping", "time": 1234567890}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());
        assert!(matches!(event.unwrap(), StreamEvent::Unknown(_)));
    }

    #[test]
    fn test_parser_reset() {
        let mut parser = OpenAIStreamParser::new();
        parser.buffer.push_str("some data");
        parser.reset();
        assert!(parser.buffer.is_empty());
    }
}
