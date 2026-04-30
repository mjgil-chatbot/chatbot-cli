//! Stream parsing for Claude-family providers.
//!
//! Handles SSE and chunked response parsing for streaming responses.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Stream event types from Claude.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StreamEvent {
    MessageStart(MessageStartEvent),
    ContentBlockStart(ContentBlockStartEvent),
    ContentBlockDelta(ContentBlockDeltaEvent),
    MessageDelta(MessageDeltaEvent),
    ToolCall(ToolCallEvent),
    Done,
    Error(StreamError),
    Usage(UsageEvent),
    ThinkingBlock(ThinkingBlockEvent),
    Unknown(Value),
}

/// Tool call event from streaming response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallEvent {
    /// Tool call ID.
    pub id: String,
    /// Tool name being called.
    pub name: String,
    /// Tool arguments (JSON string or object).
    pub arguments: Value,
    /// Index in the content block array.
    pub index: u32,
}

/// Usage event for tracking token consumption.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageEvent {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

/// Thinking block event for Claude's extended thinking.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThinkingBlockEvent {
    pub index: u32,
    pub thinking: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageStartEvent {
    pub message: MessageMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageMetadata {
    pub id: String,
    pub type_: String,
    pub role: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentBlockStartEvent {
    pub index: u32,
    pub content_block: ContentBlock,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentBlock {
    pub type_: String,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentBlockDeltaEvent {
    pub index: u32,
    pub delta: Delta,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Delta {
    pub type_: String,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageDeltaEvent {
    pub content_block: Vec<DeltaContent>,
    pub usage: DeltaUsage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaContent {
    pub type_: String,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaUsage {
    pub output_tokens: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamError {
    pub type_: String,
    pub code: Option<String>,
    pub message: String,
}

/// Parser for Claude streaming responses.
pub struct ClaudeStreamParser {
    buffer: String,
}

impl ClaudeStreamParser {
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
        if data == "[DONE]" {
            return None;
        }

        let json: Value = serde_json::from_str(data).ok()?;

        // Determine event type and parse accordingly
        let type_str = json.get("type")?.as_str()?;

        match type_str {
            "message_start" => {
                let message = MessageMetadata {
                    id: json.get("message")?.get("id")?.as_str()?.to_string(),
                    type_: json.get("message")?.get("type")?.as_str()?.to_string(),
                    role: json.get("message")?.get("role")?.as_str()?.to_string(),
                    model: json.get("message")?.get("model")?.as_str()?.to_string(),
                };
                Some(StreamEvent::MessageStart(MessageStartEvent { message }))
            }
            "content_block_start" => {
                let index = json.get("index")?.as_u64()? as u32;
                let type_field = json
                    .get("content_block")?
                    .get("type")?
                    .as_str()?
                    .to_string();

                // Check if this is a tool use content block
                if type_field == "tool_use" {
                    let tool_call = ToolCallEvent {
                        id: json.get("content_block")?.get("id")?.as_str()?.to_string(),
                        name: json
                            .get("content_block")?
                            .get("name")?
                            .as_str()?
                            .to_string(),
                        arguments: json
                            .get("content_block")?
                            .get("input")
                            .cloned()
                            .unwrap_or(Value::Null),
                        index,
                    };
                    return Some(StreamEvent::ToolCall(tool_call));
                }

                let content_block = ContentBlock {
                    type_: type_field,
                    text: json
                        .get("content_block")?
                        .get("text")
                        .and_then(|v| v.as_str())
                        .map(String::from),
                };
                Some(StreamEvent::ContentBlockStart(ContentBlockStartEvent {
                    index,
                    content_block,
                }))
            }
            "content_block_delta" => {
                let index = json.get("index")?.as_u64()? as u32;
                let delta_type = json.get("delta")?.get("type")?.as_str()?;

                // Handle text deltas
                if delta_type == "text_delta" {
                    let delta = Delta {
                        type_: delta_type.to_string(),
                        text: json
                            .get("delta")?
                            .get("text")
                            .and_then(|v| v.as_str())
                            .map(String::from),
                    };
                    return Some(StreamEvent::ContentBlockDelta(ContentBlockDeltaEvent {
                        index,
                        delta,
                    }));
                }

                // Handle tool call input deltas
                if delta_type == "input_json_delta" {
                    let id = json
                        .get("delta")
                        .and_then(|v| v.get("id"))
                        .and_then(|v| v.as_str())
                        .map(String::from)
                        .unwrap_or_default();
                    let partial = json
                        .get("delta")
                        .and_then(|v| v.get("partial_json"))
                        .and_then(|v| v.as_str());
                    let arguments = partial
                        .map(|s| Value::String(s.to_string()))
                        .unwrap_or(Value::Null);
                    let tool_call = ToolCallEvent {
                        id,
                        name: String::new(),
                        arguments,
                        index,
                    };
                    return Some(StreamEvent::ToolCall(tool_call));
                }

                // Handle thinking block deltas
                if delta_type == "thinking_delta" {
                    let thinking = json
                        .get("delta")?
                        .get("thinking")
                        .and_then(|v| v.as_str())
                        .map(String::from)
                        .unwrap_or_default();
                    return Some(StreamEvent::ThinkingBlock(ThinkingBlockEvent {
                        index,
                        thinking,
                    }));
                }

                let delta = Delta {
                    type_: delta_type.to_string(),
                    text: json
                        .get("delta")?
                        .get("text")
                        .and_then(|v| v.as_str())
                        .map(String::from),
                };
                Some(StreamEvent::ContentBlockDelta(ContentBlockDeltaEvent {
                    index,
                    delta,
                }))
            }
            "message_delta" => {
                let usage = DeltaUsage {
                    output_tokens: json.get("usage")?.get("output_tokens")?.as_u64()? as u32,
                };
                Some(StreamEvent::MessageDelta(MessageDeltaEvent {
                    content_block: Vec::new(),
                    usage,
                }))
            }
            "message_stop" => Some(StreamEvent::Done),
            "error" => Some(StreamEvent::Error(StreamError {
                type_: type_str.to_string(),
                code: json
                    .get("error")?
                    .get("code")
                    .and_then(|v| v.as_str())
                    .map(String::from),
                message: json.get("error")?.get("message")?.as_str()?.to_string(),
            })),
            _ => Some(StreamEvent::Unknown(json)),
        }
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

impl Default for ClaudeStreamParser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stream_parser_new() {
        let parser = ClaudeStreamParser::new();
        assert!(parser.buffer.is_empty());
    }

    #[test]
    fn test_parse_content_block_delta() {
        let mut parser = ClaudeStreamParser::new();
        let line = r#"data: {"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Hello"}}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::ContentBlockDelta(delta_event) = event.unwrap() {
            assert_eq!(delta_event.index, 0);
            assert_eq!(delta_event.delta.text, Some("Hello".to_string()));
        }
    }

    #[test]
    fn test_parse_done_marker() {
        let mut parser = ClaudeStreamParser::new();
        let line = "data: [DONE]";
        let event = parser.parse_line(line);
        assert!(event.is_none());
    }

    #[test]
    fn test_parse_non_data_line() {
        let mut parser = ClaudeStreamParser::new();
        let line = "not a data line";
        let event = parser.parse_line(line);
        assert!(event.is_none());
    }

    #[test]
    fn test_parse_error_event() {
        let mut parser = ClaudeStreamParser::new();
        let line = r#"data: {"type": "error", "error": {"type": "invalid_request_error", "message": "bad request"}}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::Error(err) = event.unwrap() {
            assert_eq!(err.message, "bad request");
        }
    }

    #[test]
    fn test_parse_sse() {
        let mut parser = ClaudeStreamParser::new();
        let sse_data = r#"data: {"type": "message_start", "message": {"id": "msg1", "type": "message", "role": "assistant", "model": "claude-3"}}
data: {"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": null}}
data: {"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Hi"}}
data: [DONE]"#;

        let events = parser.parse_sse(sse_data);
        assert_eq!(events.len(), 3);
    }

    #[test]
    fn test_parse_tool_call_content_block() {
        let mut parser = ClaudeStreamParser::new();
        let line = r#"data: {"type": "content_block_start", "index": 0, "content_block": {"type": "tool_use", "id": "toolu_abc123", "name": "read_file", "input": {"path": "/src/main.rs"}}}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::ToolCall(tool_call) = event.unwrap() {
            assert_eq!(tool_call.id, "toolu_abc123");
            assert_eq!(tool_call.name, "read_file");
            assert_eq!(tool_call.index, 0);
            assert!(tool_call.arguments.is_object());
        }
    }

    #[test]
    fn test_parse_tool_call_input_delta() {
        let mut parser = ClaudeStreamParser::new();
        let line = r#"data: {"type": "content_block_delta", "index": 1, "delta": {"type": "input_json_delta", "id": "toolu_abc123", "partial_json": "{\"path\": \"/src"}}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::ToolCall(tool_call) = event.unwrap() {
            assert_eq!(tool_call.index, 1);
            assert!(tool_call.arguments.is_string());
        }
    }

    #[test]
    fn test_parse_thinking_block() {
        let mut parser = ClaudeStreamParser::new();
        let line = r#"data: {"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": "Let me think about this..."}}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::ThinkingBlock(thinking) = event.unwrap() {
            assert_eq!(thinking.index, 0);
            assert!(thinking.thinking.contains("think"));
        }
    }

    #[test]
    fn test_parse_message_stop() {
        let mut parser = ClaudeStreamParser::new();
        let line = r#"data: {"type": "message_stop"}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());
        assert!(matches!(event.unwrap(), StreamEvent::Done));
    }

    #[test]
    fn test_parse_unknown_event_type() {
        let mut parser = ClaudeStreamParser::new();
        let line = r#"data: {"type": "ping", "time": 1234567890}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());
        assert!(matches!(event.unwrap(), StreamEvent::Unknown(_)));
    }

    #[test]
    fn test_parse_message_delta_with_usage() {
        let mut parser = ClaudeStreamParser::new();
        let line = r#"data: {"type": "message_delta", "usage": {"output_tokens": 150}}"#;
        let event = parser.parse_line(line);
        assert!(event.is_some());

        if let StreamEvent::MessageDelta(delta_event) = event.unwrap() {
            assert_eq!(delta_event.usage.output_tokens, 150);
        }
    }
}
