//! Sampling support for MCP protocol.
//!
//! Provides sampling message types, handler, queue management,
//! and client notification for sampling requests.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

/// Sampling message from the LLM.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamplingMessage {
    /// Message role.
    pub role: String,
    /// Content of the message.
    pub content: SamplingContent,
}

/// Sampling content types.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SamplingContent {
    /// Text content.
    Text(String),
    /// Image content.
    Image {
        /// Base64 encoded image data.
        data: String,
        /// MIME type.
        mime_type: String,
    },
    /// Resource content.
    Resource {
        /// Resource URI.
        uri: String,
    },
}

/// Sampling parameters for the request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamplingParams {
    /// Maximum tokens to sample.
    pub max_tokens: u32,
    /// Stop sequences.
    pub stop_sequences: Option<Vec<String>>,
    /// Include reasoning.
    pub include_reasoning: Option<bool>,
    /// Temperature.
    pub temperature: Option<f32>,
    /// TopP.
    pub top_p: Option<f32>,
}

impl Default for SamplingParams {
    fn default() -> Self {
        Self {
            max_tokens: 1024,
            stop_sequences: None,
            include_reasoning: None,
            temperature: None,
            top_p: None,
        }
    }
}

/// A sampling request from the server.
#[derive(Debug, Clone)]
pub struct SamplingRequest {
    /// Method name.
    pub method: String,
    /// Sampling params.
    pub params: SamplingParams,
    /// Request timestamp.
    pub timestamp: chrono::DateTime<chrono::Utc>,
    /// Extra metadata.
    pub metadata: HashMap<String, String>,
}

impl SamplingRequest {
    /// Create a new sampling request.
    pub fn new(method: impl Into<String>, params: SamplingParams) -> Self {
        Self {
            method: method.into(),
            params,
            timestamp: chrono::Utc::now(),
            metadata: HashMap::new(),
        }
    }

    /// Add metadata.
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }
}

/// Sampling response from the client.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamplingResponse {
    /// The sampled message.
    pub message: SamplingMessage,
    /// Token usage statistics.
    pub usage: Option<SamplingUsage>,
    /// Any additional metadata.
    pub metadata: HashMap<String, String>,
}

/// Token usage for sampling.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamplingUsage {
    /// Input tokens.
    pub input_tokens: u32,
    /// Output tokens.
    pub output_tokens: u32,
}

/// Sampling handler for managing sampling requests.
pub struct SamplingHandler {
    /// Pending sampling requests.
    pending: VecDeque<SamplingRequest>,
    /// Completed sampling responses.
    completed: VecDeque<SamplingResponse>,
    /// Request queue size limit.
    max_queue_size: usize,
    /// Callback for new requests.
    #[allow(dead_code, clippy::type_complexity)]
    on_request_callback: Option<Box<dyn Fn(&SamplingRequest) + Send + Sync>>,
    /// Callback for completed samples.
    #[allow(dead_code, clippy::type_complexity)]
    on_complete_callback: Option<Box<dyn Fn(&SamplingResponse) + Send + Sync>>,
}

impl std::fmt::Debug for SamplingHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SamplingHandler")
            .field("pending_count", &self.pending.len())
            .field("completed_count", &self.completed.len())
            .field("max_queue_size", &self.max_queue_size)
            .finish()
    }
}

impl SamplingHandler {
    /// Create a new sampling handler.
    pub fn new(max_queue_size: usize) -> Self {
        Self {
            pending: VecDeque::new(),
            completed: VecDeque::new(),
            max_queue_size,
            on_request_callback: None,
            on_complete_callback: None,
        }
    }

    /// Enqueue a sampling request.
    pub fn enqueue(&mut self, request: SamplingRequest) -> Result<(), SamplingError> {
        if self.pending.len() >= self.max_queue_size {
            return Err(SamplingError::QueueFull);
        }
        self.pending.push_back(request.clone());

        if let Some(ref cb) = self.on_request_callback {
            cb(&request);
        }

        Ok(())
    }

    /// Dequeue the next pending request.
    pub fn dequeue(&mut self) -> Option<SamplingRequest> {
        self.pending.pop_front()
    }

    /// Get the next request without removing it.
    pub fn peek(&self) -> Option<&SamplingRequest> {
        self.pending.front()
    }

    /// Record a completed sampling response.
    pub fn record_response(&mut self, response: SamplingResponse) {
        self.completed.push_back(response.clone());

        if let Some(ref cb) = self.on_complete_callback {
            cb(&response);
        }

        // Limit completed history size
        while self.completed.len() > self.max_queue_size {
            self.completed.pop_front();
        }
    }

    /// Get pending request count.
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Get completed count.
    pub fn completed_count(&self) -> usize {
        self.completed.len()
    }

    /// Check if queue is empty.
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Check if queue is full.
    pub fn is_full(&self) -> bool {
        self.pending.len() >= self.max_queue_size
    }

    /// Set callback for new requests.
    pub fn on_request<F>(&mut self, callback: F)
    where
        F: Fn(&SamplingRequest) + Send + Sync + 'static,
    {
        self.on_request_callback = Some(Box::new(callback));
    }

    /// Set callback for completed samples.
    pub fn on_complete<F>(&mut self, callback: F)
    where
        F: Fn(&SamplingResponse) + Send + Sync + 'static,
    {
        self.on_complete_callback = Some(Box::new(callback));
    }

    /// Clear all pending requests.
    pub fn clear_pending(&mut self) -> Vec<SamplingRequest> {
        self.pending.drain(..).collect()
    }

    /// Get recent completed responses.
    pub fn recent_completed(&self, count: usize) -> Vec<&SamplingResponse> {
        self.completed.iter().rev().take(count).collect()
    }
}

/// Sampling errors.
#[derive(Debug, Clone)]
pub enum SamplingError {
    /// Queue is full.
    QueueFull,
    /// Invalid request.
    InvalidRequest(String),
    /// Timeout waiting for sample.
    Timeout,
}

impl std::fmt::Display for SamplingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SamplingError::QueueFull => write!(f, "Sampling queue is full"),
            SamplingError::InvalidRequest(msg) => write!(f, "Invalid sampling request: {}", msg),
            SamplingError::Timeout => write!(f, "Sampling request timed out"),
        }
    }
}

impl std::error::Error for SamplingError {}

/// Sampling queue manager for handling multiple sampling handlers.
pub struct SamplingQueueManager {
    /// Active handlers by session ID.
    handlers: HashMap<String, SamplingHandler>,
    /// Default queue size.
    default_queue_size: usize,
}

impl std::fmt::Debug for SamplingQueueManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SamplingQueueManager")
            .field("active_sessions", &self.handlers.len())
            .field("default_queue_size", &self.default_queue_size)
            .finish()
    }
}

impl SamplingQueueManager {
    /// Create a new queue manager.
    pub fn new(default_queue_size: usize) -> Self {
        Self {
            handlers: HashMap::new(),
            default_queue_size,
        }
    }

    /// Get or create a handler for a session.
    pub fn get_or_create_handler(&mut self, session_id: &str) -> &mut SamplingHandler {
        if !self.handlers.contains_key(session_id) {
            self.handlers.insert(
                session_id.to_string(),
                SamplingHandler::new(self.default_queue_size),
            );
        }
        self.handlers.get_mut(session_id).unwrap()
    }

    /// Remove a handler.
    pub fn remove_handler(&mut self, session_id: &str) -> Option<SamplingHandler> {
        self.handlers.remove(session_id)
    }

    /// List all session IDs with active handlers.
    pub fn active_sessions(&self) -> Vec<&str> {
        self.handlers.keys().map(|s| s.as_str()).collect()
    }

    /// Get total pending count across all handlers.
    pub fn total_pending(&self) -> usize {
        self.handlers.values().map(|h| h.pending_count()).sum()
    }

    /// Clear all handlers.
    pub fn clear_all(&mut self) {
        self.handlers.clear();
    }
}

impl Default for SamplingQueueManager {
    fn default() -> Self {
        Self::new(100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sampling_params_default() {
        let params = SamplingParams::default();
        assert_eq!(params.max_tokens, 1024);
        assert!(params.stop_sequences.is_none());
    }

    #[test]
    fn test_sampling_request_new() {
        let params = SamplingParams::default();
        let request = SamplingRequest::new("sampling.create", params);
        assert_eq!(request.method, "sampling.create");
    }

    #[test]
    fn test_sampling_request_with_metadata() {
        let request =
            SamplingRequest::new("test", SamplingParams::default()).with_metadata("key", "value");
        assert_eq!(request.metadata.get("key"), Some(&"value".to_string()));
    }

    #[test]
    fn test_sampling_handler_new() {
        let handler = SamplingHandler::new(10);
        assert!(handler.is_empty());
        assert!(!handler.is_full());
    }

    #[test]
    fn test_sampling_handler_enqueue() {
        let mut handler = SamplingHandler::new(2);
        let request = SamplingRequest::new("test", SamplingParams::default());

        assert!(handler.enqueue(request.clone()).is_ok());
        assert_eq!(handler.pending_count(), 1);

        // Enqueue another
        assert!(handler.enqueue(request).is_ok());
        assert_eq!(handler.pending_count(), 2);
    }

    #[test]
    fn test_sampling_handler_enqueue_full() {
        let mut handler = SamplingHandler::new(2);
        let request = SamplingRequest::new("test", SamplingParams::default());

        handler.enqueue(request.clone()).unwrap();
        handler.enqueue(request.clone()).unwrap();

        // Should be full now
        assert!(handler.is_full());

        // Next enqueue should fail
        let result = handler.enqueue(request);
        assert!(matches!(result, Err(SamplingError::QueueFull)));
    }

    #[test]
    fn test_sampling_handler_dequeue() {
        let mut handler = SamplingHandler::new(10);
        let request = SamplingRequest::new("test", SamplingParams::default());
        handler.enqueue(request).unwrap();

        let dequeued = handler.dequeue();
        assert!(dequeued.is_some());
        assert!(handler.is_empty());
    }

    #[test]
    fn test_sampling_handler_peek() {
        let mut handler = SamplingHandler::new(10);
        let request = SamplingRequest::new("test", SamplingParams::default());
        handler.enqueue(request).unwrap();

        let peeked = handler.peek();
        assert!(peeked.is_some());

        // Should still have the item
        assert_eq!(handler.pending_count(), 1);
    }

    #[test]
    fn test_sampling_handler_record_response() {
        let mut handler = SamplingHandler::new(10);
        let response = SamplingResponse {
            message: SamplingMessage {
                role: "user".to_string(),
                content: SamplingContent::Text("Hello".to_string()),
            },
            usage: Some(SamplingUsage {
                input_tokens: 10,
                output_tokens: 20,
            }),
            metadata: HashMap::new(),
        };

        handler.record_response(response.clone());
        assert_eq!(handler.completed_count(), 1);
    }

    #[test]
    fn test_sampling_handler_clear_pending() {
        let mut handler = SamplingHandler::new(10);
        handler
            .enqueue(SamplingRequest::new("test1", SamplingParams::default()))
            .unwrap();
        handler
            .enqueue(SamplingRequest::new("test2", SamplingParams::default()))
            .unwrap();

        let cleared = handler.clear_pending();
        assert_eq!(cleared.len(), 2);
        assert!(handler.is_empty());
    }

    #[test]
    fn test_sampling_queue_manager_new() {
        let manager = SamplingQueueManager::new(50);
        assert!(manager.active_sessions().is_empty());
    }

    #[test]
    fn test_sampling_queue_manager_get_or_create() {
        let mut manager = SamplingQueueManager::new(10);
        let handler = manager.get_or_create_handler("session-1");

        assert_eq!(handler.pending_count(), 0);
        assert_eq!(manager.active_sessions(), vec!["session-1"]);
    }

    #[test]
    fn test_sampling_queue_manager_remove_handler() {
        let mut manager = SamplingQueueManager::new(10);
        manager.get_or_create_handler("session-1");

        let removed = manager.remove_handler("session-1");
        assert!(removed.is_some());
        assert!(manager.active_sessions().is_empty());
    }

    #[test]
    fn test_sampling_queue_manager_total_pending() {
        let mut manager = SamplingQueueManager::new(10);
        let handler1 = manager.get_or_create_handler("session-1");
        handler1
            .enqueue(SamplingRequest::new("test", SamplingParams::default()))
            .unwrap();

        let handler2 = manager.get_or_create_handler("session-2");
        handler2
            .enqueue(SamplingRequest::new("test", SamplingParams::default()))
            .unwrap();
        handler2
            .enqueue(SamplingRequest::new("test", SamplingParams::default()))
            .unwrap();

        assert_eq!(manager.total_pending(), 3);
    }

    #[test]
    fn test_sampling_error_display() {
        let err = SamplingError::QueueFull;
        assert!(err.to_string().contains("Sampling queue is full"));

        let err2 = SamplingError::InvalidRequest("bad param".to_string());
        assert!(err2.to_string().contains("Invalid sampling request"));

        let err3 = SamplingError::Timeout;
        assert!(err3.to_string().contains("timed out"));
    }

    #[test]
    fn test_sampling_content_text() {
        let content = SamplingContent::Text("Hello world".to_string());
        let json = serde_json::to_string(&content).unwrap();
        let parsed: SamplingContent = serde_json::from_str(&json).unwrap();
        assert!(matches!(parsed, SamplingContent::Text(_)));
    }

    #[test]
    fn test_sampling_content_image() {
        let content = SamplingContent::Image {
            data: "base64data".to_string(),
            mime_type: "image/png".to_string(),
        };
        let json = serde_json::to_string(&content).unwrap();
        let parsed: SamplingContent = serde_json::from_str(&json).unwrap();
        assert!(matches!(parsed, SamplingContent::Image { .. }));
    }
}
