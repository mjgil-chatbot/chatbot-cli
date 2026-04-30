//! Vertex AI stream parser for streaming responses.

use crate::Result;

/// Vertex AI stream parser.
pub struct VertexStreamParser {
    buffer: String,
}

impl VertexStreamParser {
    /// Create a new stream parser.
    pub fn new() -> Self {
        Self {
            buffer: String::new(),
        }
    }

    /// Parse a line from the stream.
    pub fn parse_line(&mut self, line: &str) -> Result<Option<StreamEvent>> {
        let line = line.trim();
        if line.is_empty() {
            return Ok(None);
        }

        // Skip SSE comment lines
        if line.starts_with(':') {
            return Ok(None);
        }

        // Parse data: field:value format
        if let Some((field, value)) = line.split_once(':') {
            let field = field.trim();
            let value = value.trim();

            if field == "data" {
                if value.is_empty() || value == "[DONE]" {
                    return Ok(Some(StreamEvent::Done));
                }

                // Try to parse as JSON
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(value) {
                    return self.parse_json_event(&json);
                }
            }
        }

        Ok(None)
    }

    /// Parse a JSON event from Vertex AI streaming response.
    fn parse_json_event(&self, json: &serde_json::Value) -> Result<Option<StreamEvent>> {
        // Vertex AI streaming format: candidates[0].content.parts[].text
        if let Some(candidates) = json.get("candidates").and_then(|c| c.as_array()) {
            if let Some(first_candidate) = candidates.first() {
                // Get content.parts
                if let Some(parts) = first_candidate
                    .get("content")
                    .and_then(|c| c.get("parts"))
                    .and_then(|p| p.as_array())
                {
                    for part in parts {
                        // Check for text content
                        if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                            return Ok(Some(StreamEvent::Content(text.to_string())));
                        }
                        // Check for function call
                        if let Some(function_call) = part.get("functionCall") {
                            let name = function_call
                                .get("name")
                                .and_then(|n| n.as_str())
                                .unwrap_or("")
                                .to_string();
                            let args = function_call
                                .get("args")
                                .and_then(|a| serde_json::to_string(a).ok())
                                .unwrap_or_default();
                            return Ok(Some(StreamEvent::FunctionCall(name, args)));
                        }
                    }
                }

                // Check for finish reason
                if let Some(finish_reason) =
                    first_candidate.get("finishReason").and_then(|f| f.as_str())
                {
                    return Ok(Some(StreamEvent::Finish(finish_reason.to_string())));
                }
            }
        }

        // Check for error
        if let Some(error) = json.get("error") {
            let message = error
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("Unknown error");
            return Ok(Some(StreamEvent::Error(message.to_string())));
        }

        // Check for model unfinished (safety checks)
        if let Some(prompt_feedback) = json.get("promptFeedback") {
            if let Some(block_reason) = prompt_feedback.get("blockReason").and_then(|b| b.as_str())
            {
                return Ok(Some(StreamEvent::ContentBlocked(block_reason.to_string())));
            }
        }

        Ok(None)
    }

    /// Check if stream is complete.
    pub fn is_complete(&self) -> bool {
        self.buffer.contains("data: [DONE]")
    }

    /// Reset the parser buffer.
    pub fn reset(&mut self) {
        self.buffer.clear();
    }
}

impl Default for VertexStreamParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Stream events from Vertex AI.
#[derive(Debug, Clone)]
pub enum StreamEvent {
    /// Content delta.
    Content(String),
    /// Function call.
    FunctionCall(String, String),
    /// Stream done.
    Done,
    /// Finish reason.
    Finish(String),
    /// Content blocked.
    ContentBlocked(String),
    /// Error message.
    Error(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vertex_stream_parser_new() {
        let parser = VertexStreamParser::new();
        assert!(parser.buffer.is_empty());
    }

    #[test]
    fn test_parse_line_comment() {
        let mut parser = VertexStreamParser::new();
        let result = parser.parse_line(": this is a comment");
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn test_parse_line_empty() {
        let mut parser = VertexStreamParser::new();
        let result = parser.parse_line("");
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn test_parse_line_done() {
        let mut parser = VertexStreamParser::new();
        let result = parser.parse_line("data: [DONE]");
        assert!(matches!(result.unwrap(), Some(StreamEvent::Done)));
    }

    #[test]
    fn test_parse_line_content() {
        let mut parser = VertexStreamParser::new();
        let json = r#"{"candidates":[{"content":{"parts":[{"text":"Hello"}]}}]}"#;
        let result = parser.parse_line(&format!("data: {}", json));
        assert!(result.is_ok());
        let event = result.unwrap();
        assert!(matches!(event, Some(StreamEvent::Content(_))));
    }

    #[test]
    fn test_parse_line_function_call() {
        let mut parser = VertexStreamParser::new();
        let json = r#"{"candidates":[{"content":{"parts":[{"functionCall":{"name":"get_weather","args":{"location":"Boston"}}}]}}]}"#;
        let result = parser.parse_line(&format!("data: {}", json));
        assert!(result.is_ok());
        let event = result.unwrap();
        assert!(matches!(event, Some(StreamEvent::FunctionCall(_, _))));
    }

    #[test]
    fn test_parse_line_error() {
        let mut parser = VertexStreamParser::new();
        let json = r#"{"error":{"message":"Rate limit exceeded"}}"#;
        let result = parser.parse_line(&format!("data: {}", json));
        assert!(result.is_ok());
        let event = result.unwrap();
        assert!(matches!(event, Some(StreamEvent::Error(_))));
    }

    #[test]
    fn test_parse_line_content_blocked() {
        let mut parser = VertexStreamParser::new();
        let json = r#"{"promptFeedback":{"blockReason":"SAFETY"}}"#;
        let result = parser.parse_line(&format!("data: {}", json));
        assert!(result.is_ok());
        let event = result.unwrap();
        assert!(matches!(event, Some(StreamEvent::ContentBlocked(_))));
    }

    #[test]
    fn test_is_complete() {
        let parser = VertexStreamParser::new();
        assert!(!parser.is_complete());
    }

    #[test]
    fn test_reset() {
        let mut parser = VertexStreamParser::new();
        parser.buffer = "test".to_string();
        parser.reset();
        assert!(parser.buffer.is_empty());
    }
}
