//! Stream parsing for Gemini provider.
//!
//! Handles server-sent events and JSON stream parsing for Gemini.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Stream event types from Gemini.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StreamEvent {
    Chunk(ChunkEvent),
    ToolCall(ToolCallEvent),
    Done,
    Error(GeminiError_),
    Usage(UsageEvent),
    Unknown(Value),
}

/// Tool call event from streaming response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallEvent {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

/// Usage event for tracking token consumption.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageEvent {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkEvent {
    pub text: String,
    pub candidates: Option<Vec<Candidate>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Candidate {
    pub content: Content,
    pub finish_reason: Option<String>,
    pub index: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Content {
    pub role: Option<String>,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Part {
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeminiError_ {
    pub code: Option<i32>,
    pub message: String,
    pub status: Option<String>,
}

/// Parser for Gemini streaming responses.
pub struct GeminiStreamParser {
    buffer: String,
}

impl GeminiStreamParser {
    /// Create a new stream parser.
    pub fn new() -> Self {
        Self {
            buffer: String::new(),
        }
    }

    /// Parse a single line from the stream.
    pub fn parse_line(&mut self, line: &str) -> Option<StreamEvent> {
        if line.is_empty() {
            return None;
        }

        // Gemini streaming uses JSON lines format
        let json: Value = serde_json::from_str(line).ok()?;

        // Check for error in the response
        if let Some(error) = json.get("error") {
            return Some(StreamEvent::Error(GeminiError_ {
                code: error.get("code").and_then(|v| v.as_i64()).map(|v| v as i32),
                message: error
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Unknown error")
                    .to_string(),
                status: error
                    .get("status")
                    .and_then(|v| v.as_str())
                    .map(String::from),
            }));
        }

        // Extract text from candidates
        let text = json
            .get("candidates")
            .and_then(|c| c.as_array())
            .and_then(|c| c.first())
            .and_then(|candidate| candidate.get("content"))
            .and_then(|content| content.get("parts"))
            .and_then(|parts| parts.as_array())
            .and_then(|parts| parts.first())
            .and_then(|part| part.get("text"))
            .and_then(|t| t.as_str())
            .map(String::from);

        if let Some(text) = text {
            return Some(StreamEvent::Chunk(ChunkEvent {
                text,
                candidates: None,
            }));
        }

        // Extract tool call from function calls
        if let Some(tool_call) = self.parse_tool_call(&json) {
            return Some(StreamEvent::ToolCall(tool_call));
        }

        // Extract usage info
        if let Some(usage) = self.parse_usage(&json) {
            return Some(StreamEvent::Usage(usage));
        }

        // Check for done signal
        if json.get("done") == Some(&serde_json::json!(true)) {
            return Some(StreamEvent::Done);
        }

        Some(StreamEvent::Unknown(json))
    }

    /// Parse a tool call from JSON.
    fn parse_tool_call(&self, json: &Value) -> Option<ToolCallEvent> {
        let candidates = json.get("candidates")?.as_array()?.first()?;
        let content = candidates.get("content")?;
        let parts = content.get("parts")?.as_array()?;

        for part in parts {
            if part.get("functionCall").is_some() {
                let fc = part.get("functionCall")?;
                return Some(ToolCallEvent {
                    id: fc.get("id")?.as_str()?.to_string(),
                    name: fc.get("name")?.as_str()?.to_string(),
                    arguments: fc.get("args").cloned().unwrap_or(Value::Null),
                });
            }
        }

        // Also check for function_call at top level of part
        for part in parts {
            if let Some(fc) = part.get("function_call") {
                return Some(ToolCallEvent {
                    id: fc.get("id")?.as_str()?.to_string(),
                    name: fc.get("name")?.as_str()?.to_string(),
                    arguments: fc.get("arguments").cloned().unwrap_or(Value::Null),
                });
            }
        }

        None
    }

    /// Parse usage from JSON.
    fn parse_usage(&self, json: &Value) -> Option<UsageEvent> {
        let usage = json.get("usageDetails")?;

        Some(UsageEvent {
            prompt_tokens: usage.get("promptTokenCount")?.as_u64()? as u32,
            completion_tokens: usage.get("candidatesTokenCount")?.as_u64()? as u32,
            total_tokens: usage.get("totalTokenCount")?.as_u64()? as u32,
        })
    }

    /// Parse multiple lines from SSE data.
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

impl Default for GeminiStreamParser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stream_parser_new() {
        let parser = GeminiStreamParser::new();
        assert!(parser.buffer.is_empty());
    }

    #[test]
    fn test_parse_text_chunk() {
        let mut parser = GeminiStreamParser::new();
        let line = r#"{"candidates": [{"content": {"parts": [{"text": "Hello"}]}}]}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::Chunk(chunk) = event.unwrap() {
            assert_eq!(chunk.text, "Hello");
        }
    }

    #[test]
    fn test_parse_done() {
        let mut parser = GeminiStreamParser::new();
        let line = r#"{"done": true}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());
        assert!(matches!(event.unwrap(), StreamEvent::Done));
    }

    #[test]
    fn test_parse_empty_line() {
        let mut parser = GeminiStreamParser::new();
        let event = parser.parse_line("");
        assert!(event.is_none());
    }

    #[test]
    fn test_parse_error() {
        let mut parser = GeminiStreamParser::new();
        let line =
            r#"{"error": {"code": 400, "message": "bad request", "status": "INVALID_ARGUMENT"}}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::Error(err) = event.unwrap() {
            assert_eq!(err.code, Some(400));
            assert_eq!(err.message, "bad request");
        }
    }

    #[test]
    fn test_parse_sse() {
        let mut parser = GeminiStreamParser::new();
        let sse_data = r#"{"candidates": [{"content": {"parts": [{"text": "Hello"}]}}]}
{"candidates": [{"content": {"parts": [{"text": " World"}]}}]}
{"done": true}"#;

        let events = parser.parse_sse(sse_data);
        assert_eq!(events.len(), 3);
    }

    #[test]
    fn test_parse_tool_call_event() {
        let mut parser = GeminiStreamParser::new();
        let line = r#"{"candidates": [{"content": {"parts": [{"functionCall": {"id": "call_abc123", "name": "read_file", "args": {"path": "/src/main.rs"}}}]}}]}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::ToolCall(tc) = event.unwrap() {
            assert_eq!(tc.id, "call_abc123");
            assert_eq!(tc.name, "read_file");
            assert!(tc.arguments.is_object());
        }
    }

    #[test]
    fn test_parse_usage_event() {
        let mut parser = GeminiStreamParser::new();
        let line = r#"{"usageDetails": {"promptTokenCount": 100, "candidatesTokenCount": 50, "totalTokenCount": 150}}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::Usage(usage) = event.unwrap() {
            assert_eq!(usage.prompt_tokens, 100);
            assert_eq!(usage.completion_tokens, 50);
            assert_eq!(usage.total_tokens, 150);
        }
    }

    #[test]
    fn test_parse_unknown_event() {
        let mut parser = GeminiStreamParser::new();
        let line = r#"{"type": "ping", "time": 1234567890}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());
        assert!(matches!(event.unwrap(), StreamEvent::Unknown(_)));
    }

    #[test]
    fn test_parser_reset() {
        let mut parser = GeminiStreamParser::new();
        parser.buffer.push_str("some data");
        parser.reset();
        assert!(parser.buffer.is_empty());
    }
}
