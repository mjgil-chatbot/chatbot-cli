//! Streaming types for chatbot provider API.
//!
//! Defines streaming response types and stream events used by provider implementations.

use serde::{Deserialize, Serialize};

/// Streaming response with internal buffer for events.
#[derive(Debug, Clone)]
pub struct StreamingResponse {
    buffer: Vec<StreamEvent>,
    index: usize,
}

impl StreamingResponse {
    /// Create a new streaming response with pre-buffered events.
    pub fn new(events: Vec<StreamEvent>) -> Self {
        Self {
            buffer: events,
            index: 0,
        }
    }

    /// Create an empty streaming response (no events).
    pub fn empty() -> Self {
        Self {
            buffer: Vec::new(),
            index: 0,
        }
    }

    /// Advance to the next event in the stream.
    pub async fn next_event(&mut self) -> Option<StreamEvent> {
        if self.index < self.buffer.len() {
            let event = self.buffer[self.index].clone();
            self.index += 1;
            Some(event)
        } else {
            None
        }
    }

    /// Check if the stream has more events.
    pub fn has_events(&self) -> bool {
        self.index < self.buffer.len()
    }

    /// Reset the stream to the beginning.
    pub fn reset(&mut self) {
        self.index = 0;
    }

    /// Get the total number of events in the buffer.
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    /// Check if the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }
}

impl Default for StreamingResponse {
    fn default() -> Self {
        Self::empty()
    }
}

/// Events in a streaming response.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    /// Text content delta.
    TextDelta { delta: String },
    /// Tool call request.
    ToolCall { tool_call: ToolCall },
    /// Tool call result.
    ToolResult {
        tool_call_id: String,
        content: String,
    },
    /// Usage information.
    Usage { usage: Usage },
    /// Error event.
    Error { error: String },
    /// Stream complete.
    Done,
}

/// Tool call in a stream event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

/// Usage information in a stream event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: usize,
    pub output_tokens: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_tokens: Option<usize>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_streaming_response_new() {
        let events = vec![
            StreamEvent::TextDelta {
                delta: "hello".to_string(),
            },
            StreamEvent::Done,
        ];
        let sr = StreamingResponse::new(events);
        assert!(sr.has_events());
        assert_eq!(sr.len(), 2);
    }

    #[test]
    fn test_streaming_response_empty() {
        let sr = StreamingResponse::empty();
        assert!(!sr.has_events());
        assert!(sr.is_empty());
    }

    #[test]
    fn test_streaming_response_default() {
        let sr = StreamingResponse::default();
        assert!(sr.is_empty());
    }
}
