//! Azure OpenAI stream parser for SSE responses.

use crate::Result;

/// Azure OpenAI stream parser.
pub struct AzureStreamParser {
    buffer: String,
}

impl AzureStreamParser {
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

        // Parse data: field:value format
        if let Some((field, value)) = line.split_once(':') {
            let field = field.trim();
            let value = value.trim();

            if field == "data" {
                // Parse the JSON data
                if value.is_empty() || value == "[DONE]" {
                    return Ok(Some(StreamEvent::Done));
                }

                if let Ok(json) = serde_json::from_str::<serde_json::Value>(value) {
                    return self.parse_json_event(&json);
                }
            }
        }

        Ok(None)
    }

    /// Parse a JSON event from Azure OpenAI.
    fn parse_json_event(&self, json: &serde_json::Value) -> Result<Option<StreamEvent>> {
        // Azure OpenAI streaming response format
        if let Some(choices) = json.get("choices").and_then(|c| c.as_array()) {
            if let Some(first_choice) = choices.first() {
                let _delta = first_choice.get("delta");

                // Check for content
                if let Some(content_array) =
                    first_choice.get("delta").and_then(|d| d.get("content"))
                {
                    if let Some(content) = content_array.as_array() {
                        for item in content {
                            if let Some(text) = item.get("text").and_then(|t| t.as_str()) {
                                return Ok(Some(StreamEvent::Content(text.to_string())));
                            }
                        }
                    } else if let Some(text) = content_array.as_str() {
                        return Ok(Some(StreamEvent::Content(text.to_string())));
                    }
                }

                // Check for role
                if let Some(role) = first_choice
                    .get("delta")
                    .and_then(|d| d.get("role"))
                    .and_then(|r| r.as_str())
                {
                    return Ok(Some(StreamEvent::Role(role.to_string())));
                }

                // Check for finish reason
                if let Some(finish_reason) =
                    first_choice.get("finish_reason").and_then(|f| f.as_str())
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

impl Default for AzureStreamParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Stream events from Azure OpenAI.
#[derive(Debug, Clone)]
pub enum StreamEvent {
    /// Content delta.
    Content(String),
    /// Role information.
    Role(String),
    /// Stream done.
    Done,
    /// Finish reason.
    Finish(String),
    /// Error message.
    Error(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_azure_stream_parser_new() {
        let parser = AzureStreamParser::new();
        assert!(parser.buffer.is_empty());
    }

    #[test]
    fn test_parse_line_comment() {
        let mut parser = AzureStreamParser::new();
        let result = parser.parse_line(": this is a comment");
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn test_parse_line_empty() {
        let mut parser = AzureStreamParser::new();
        let result = parser.parse_line("");
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn test_parse_line_done() {
        let mut parser = AzureStreamParser::new();
        let result = parser.parse_line("data: [DONE]");
        assert!(matches!(result.unwrap(), Some(StreamEvent::Done)));
    }

    #[test]
    fn test_parse_line_content() {
        let mut parser = AzureStreamParser::new();
        let json = r#"{"choices":[{"delta":{"content":[{"text":"Hello"}]}}]}"#;
        let result = parser.parse_line(&format!("data: {}", json));
        assert!(result.is_ok());
        let event = result.unwrap();
        assert!(matches!(event, Some(StreamEvent::Content(_))));
    }

    #[test]
    fn test_parse_line_error() {
        let mut parser = AzureStreamParser::new();
        let json = r#"{"error":{"message":"Rate limit exceeded"}}"#;
        let result = parser.parse_line(&format!("data: {}", json));
        assert!(result.is_ok());
        let event = result.unwrap();
        assert!(matches!(event, Some(StreamEvent::Error(_))));
    }

    #[test]
    fn test_is_complete() {
        let parser = AzureStreamParser::new();
        assert!(!parser.is_complete());
    }

    #[test]
    fn test_reset() {
        let mut parser = AzureStreamParser::new();
        parser.buffer = "test".to_string();
        parser.reset();
        assert!(parser.buffer.is_empty());
    }
}
