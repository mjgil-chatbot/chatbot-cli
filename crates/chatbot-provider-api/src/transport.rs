//! Transport request/response types.
//!
//! Defines the HTTP transport layer types for provider communication.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// HTTP method for transport requests.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum HttpMethod {
    GET,
    POST,
    PUT,
    PATCH,
    DELETE,
}

/// Transport request envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportRequest {
    /// HTTP method.
    pub method: HttpMethod,
    /// Request URL.
    pub url: String,
    /// Request headers.
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    /// Request body (JSON).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
    /// Request timeout in seconds.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
}

fn default_timeout() -> u64 {
    120
}

impl TransportRequest {
    /// Create a new POST request.
    pub fn post(url: impl Into<String>) -> Self {
        Self {
            method: HttpMethod::POST,
            url: url.into(),
            headers: Vec::new(),
            body: None,
            timeout_secs: default_timeout(),
        }
    }

    /// Add a header.
    pub fn with_header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((key.into(), value.into()));
        self
    }

    /// Set JSON body.
    pub fn with_body(mut self, body: Value) -> Self {
        self.body = Some(body);
        self
    }

    /// Set timeout.
    pub fn with_timeout(mut self, secs: u64) -> Self {
        self.timeout_secs = secs;
        self
    }
}

/// Transport response envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportResponse {
    /// HTTP status code.
    pub status: u16,
    /// Response headers.
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    /// Response body (JSON).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
    /// Response latency in milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u64>,
}

impl TransportResponse {
    /// Check if response indicates success.
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Check if response indicates a client error.
    pub fn is_client_error(&self) -> bool {
        (400..500).contains(&self.status)
    }

    /// Check if response indicates a server error.
    pub fn is_server_error(&self) -> bool {
        (500..600).contains(&self.status)
    }

    /// Get error message from body.
    pub fn error_message(&self) -> Option<String> {
        self.body
            .as_ref()
            .and_then(|b| b.get("error").or_else(|| b.get("message")))
            .and_then(|v| v.as_str())
            .map(String::from)
    }
}

/// Transport error types.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransportErrorKind {
    Connection,
    Timeout,
    Status(u16),
    Parse,
    Unknown,
}

/// Create a successful transport response.
pub fn success_response(body: Value) -> TransportResponse {
    TransportResponse {
        status: 200,
        headers: Vec::new(),
        body: Some(body),
        latency_ms: None,
    }
}

/// Create an error transport response.
pub fn error_response(status: u16, message: impl Into<String>) -> TransportResponse {
    TransportResponse {
        status,
        headers: Vec::new(),
        body: Some(serde_json::json!({ "error": message.into() })),
        latency_ms: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transport_request_post() {
        let req = TransportRequest::post("https://api.example.com/chat");
        assert_eq!(req.method, HttpMethod::POST);
        assert_eq!(req.url, "https://api.example.com/chat");
    }

    #[test]
    fn test_transport_request_with_header() {
        let req = TransportRequest::post("https://api.example.com")
            .with_header("Authorization", "Bearer token123")
            .with_header("Content-Type", "application/json");

        assert_eq!(req.headers.len(), 2);
    }

    #[test]
    fn test_transport_request_with_body() {
        let req = TransportRequest::post("https://api.example.com")
            .with_body(serde_json::json!({ "prompt": "hello" }));

        assert!(req.body.is_some());
    }

    #[test]
    fn test_transport_response_success() {
        let resp = success_response(serde_json::json!({ "result": "ok" }));
        assert!(resp.is_success());
        assert!(!resp.is_client_error());
        assert!(!resp.is_server_error());
    }

    #[test]
    fn test_transport_response_client_error() {
        let resp = error_response(400, "Bad Request");
        assert!(resp.is_client_error());
        assert_eq!(resp.status, 400);
    }

    #[test]
    fn test_transport_response_server_error() {
        let resp = error_response(500, "Internal Error");
        assert!(resp.is_server_error());
    }

    #[test]
    fn test_transport_response_error_message() {
        let resp = error_response(400, "invalid_request");
        assert_eq!(resp.error_message(), Some("invalid_request".to_string()));
    }
}
