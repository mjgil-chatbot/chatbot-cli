//! Bedrock stream parser for SSE responses.

use crate::Result;

/// Bedrock stream parser.
pub struct BedrockStreamParser {
    buffer: String,
}

impl BedrockStreamParser {
    /// Create a new stream parser.
    pub fn new() -> Self {
        Self {
            buffer: String::new(),
        }
    }

    /// Parse a line from the SSE stream.
    pub fn parse_line(&mut self, line: &str) -> Result<Option<StreamEvent>> {
        let line = line.trim();
        if line.is_empty() {
            return Ok(None);
        }

        // Skip SSE field markers
        if line.starts_with(':') {
            return Ok(None);
        }

        // Parse event: field:value format
        if let Some((field, value)) = line.split_once(':') {
            let field = field.trim();
            let value = value.trim();

            match field {
                "event" => match value {
                    "messageStart" => return Ok(Some(StreamEvent::MessageStart)),
                    "messageDelta" => return Ok(Some(StreamEvent::MessageDelta)),
                    "messageStop" => return Ok(Some(StreamEvent::MessageStop)),
                    "contentBlockStart" => return Ok(Some(StreamEvent::ContentBlockStart)),
                    "contentBlockDelta" => return Ok(Some(StreamEvent::ContentBlockDelta)),
                    "contentBlockStop" => return Ok(Some(StreamEvent::ContentBlockStop)),
                    _ => return Ok(None),
                },
                "data" => {
                    // Parse the JSON data
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(value) {
                        return Ok(Some(StreamEvent::Data(json)));
                    }
                }
                _ => {}
            }
        }

        Ok(None)
    }

    /// Parse SSE data for a message start event.
    pub fn parse_message_start(&self, data: &serde_json::Value) -> Option<MessageStart> {
        data.get("message").map(|msg| MessageStart {
            id: msg.get("id").and_then(|v| v.as_str()).map(String::from),
            type_: msg.get("type").and_then(|v| v.as_str()).map(String::from),
            role: msg.get("role").and_then(|v| v.as_str()).map(String::from),
        })
    }

    /// Parse SSE data for a content block delta.
    pub fn parse_content_delta(&self, data: &serde_json::Value) -> Option<ContentDelta> {
        data.get("index").and_then(|i| i.as_u64()).map(|index| {
            let delta = data
                .get("delta")
                .and_then(|d| d.get("text"))
                .and_then(|v| v.as_str());
            let type_ = data
                .get("delta")
                .and_then(|d| d.get("type"))
                .and_then(|v| v.as_str());
            ContentDelta {
                index: index as usize,
                text: delta.map(String::from),
                type_: type_.map(String::from),
            }
        })
    }

    /// Check if stream is complete.
    pub fn is_complete(&self) -> bool {
        self.buffer.contains("messageStop")
    }

    /// Reset the parser buffer.
    pub fn reset(&mut self) {
        self.buffer.clear();
    }
}

impl Default for BedrockStreamParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Stream events from Bedrock.
#[derive(Debug, Clone)]
pub enum StreamEvent {
    MessageStart,
    MessageDelta,
    MessageStop,
    ContentBlockStart,
    ContentBlockDelta,
    ContentBlockStop,
    Data(serde_json::Value),
}

/// Message start event data.
#[derive(Debug, Clone)]
pub struct MessageStart {
    pub id: Option<String>,
    pub type_: Option<String>,
    pub role: Option<String>,
}

/// Content block delta event data.
#[derive(Debug, Clone)]
pub struct ContentDelta {
    pub index: usize,
    pub text: Option<String>,
    pub type_: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bedrock_stream_parser_new() {
        let parser = BedrockStreamParser::new();
        assert!(parser.buffer.is_empty());
    }

    #[test]
    fn test_parse_line_comment() {
        let mut parser = BedrockStreamParser::new();
        let result = parser.parse_line(": this is a comment");
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn test_parse_line_empty() {
        let mut parser = BedrockStreamParser::new();
        let result = parser.parse_line("");
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn test_parse_line_event() {
        let mut parser = BedrockStreamParser::new();
        let result = parser.parse_line("event: messageStart");
        assert!(matches!(result.unwrap(), Some(StreamEvent::MessageStart)));
    }

    #[test]
    fn test_parse_line_data() {
        let mut parser = BedrockStreamParser::new();
        let result = parser.parse_line(r#"data: {"message": {"id": "123"}}"#);
        assert!(matches!(result.unwrap(), Some(StreamEvent::Data(_))));
    }

    #[test]
    fn test_parse_content_delta() {
        let parser = BedrockStreamParser::new();
        let json = serde_json::json!({
            "index": 0,
            "delta": {
                "type": "text_delta",
                "text": "Hello"
            }
        });
        let delta = parser.parse_content_delta(&json);
        assert!(delta.is_some());
        let delta = delta.unwrap();
        assert_eq!(delta.index, 0);
        assert_eq!(delta.text, Some("Hello".to_string()));
    }

    #[test]
    fn test_is_complete_false() {
        let parser = BedrockStreamParser::new();
        assert!(!parser.is_complete());
    }

    #[test]
    fn test_reset() {
        let mut parser = BedrockStreamParser::new();
        parser.buffer = "test".to_string();
        parser.reset();
        assert!(parser.buffer.is_empty());
    }
}
