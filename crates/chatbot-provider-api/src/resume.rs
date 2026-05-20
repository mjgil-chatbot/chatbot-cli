//! Resume handle types for continuing generations.
//!
//! Defines resume tokens and continuation handles.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Resume handle for continuing a generation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeHandle {
    /// Provider name.
    pub provider: String,
    /// Model name.
    pub model: String,
    /// Session or conversation ID.
    pub session_id: String,
    /// Provider-specific resume token.
    pub resume_token: Value,
    /// Timestamp when the handle was created.
    pub created_at: u64,
}

impl ResumeHandle {
    /// Create a new resume handle.
    pub fn new(
        provider: impl Into<String>,
        model: impl Into<String>,
        session_id: impl Into<String>,
        resume_token: Value,
    ) -> Self {
        Self {
            provider: provider.into(),
            model: model.into(),
            session_id: session_id.into(),
            resume_token,
            created_at: current_timestamp(),
        }
    }

    /// Check if the handle is expired.
    pub fn is_expired(&self, max_age_secs: u64) -> bool {
        current_timestamp() - self.created_at > max_age_secs
    }

    /// Get the age of this handle in seconds.
    pub fn age_secs(&self) -> u64 {
        current_timestamp() - self.created_at
    }
}

/// Resume token parsing result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedResumeToken {
    /// Provider identifier.
    pub provider: String,
    /// Model identifier.
    pub model: Option<String>,
    /// Session identifier.
    pub session_id: Option<String>,
    /// Raw token data.
    pub token_data: Value,
}

impl ParsedResumeToken {
    /// Parse from JSON.
    pub fn from_json(json: &Value) -> Option<Self> {
        let provider = json.get("provider")?.as_str()?.to_string();
        let model = json.get("model").and_then(|v| v.as_str()).map(String::from);
        let session_id = json
            .get("session_id")
            .and_then(|v| v.as_str())
            .map(String::from);
        let token_data = json
            .get("token_data")
            .cloned()
            .unwrap_or_else(|| json.clone());

        Some(Self {
            provider,
            model,
            session_id,
            token_data,
        })
    }
}

/// Resume request builder.
pub struct ResumeRequestBuilder {
    handle: ResumeHandle,
    prompt: Option<String>,
}

impl ResumeRequestBuilder {
    /// Create a new builder from a handle.
    pub fn new(handle: ResumeHandle) -> Self {
        Self {
            handle,
            prompt: None,
        }
    }

    /// Set the continuation prompt.
    pub fn with_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    /// Build the resume request.
    pub fn build(self) -> ResumeRequest {
        ResumeRequest {
            handle: self.handle,
            prompt: self.prompt,
            extra_params: Some(Value::Object(serde_json::Map::new())),
        }
    }

    /// Build with extra parameters.
    pub fn build_with_params(self, params: Value) -> ResumeRequest {
        ResumeRequest {
            handle: self.handle,
            prompt: self.prompt,
            extra_params: Some(params),
        }
    }
}

/// Request for resuming generation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeRequest {
    /// The resume handle.
    pub handle: ResumeHandle,
    /// Optional continuation prompt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// Extra provider-specific parameters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_params: Option<Value>,
}

fn current_timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resume_handle_new() {
        let handle = ResumeHandle::new(
            "claude",
            "claude-3-opus",
            "session-123",
            serde_json::json!({ "token": "abc" }),
        );

        assert_eq!(handle.provider, "claude");
        assert_eq!(handle.model, "claude-3-opus");
        assert_eq!(handle.session_id, "session-123");
    }

    #[test]
    fn test_resume_handle_expiry() {
        let handle = ResumeHandle::new(
            "claude",
            "claude-3-opus",
            "session-123",
            serde_json::json!({ "token": "abc" }),
        );

        // Handle is fresh, should not be expired for 3600 second max age
        assert!(!handle.is_expired(3600));
        // With max_age=1 second, a freshly created handle should not be expired
        assert!(!handle.is_expired(1));
    }

    #[test]
    fn test_parsed_resume_token_from_json() {
        let json = serde_json::json!({
            "provider": "claude",
            "model": "claude-3-opus",
            "session_id": "session-123",
            "token_data": { "token": "abc" }
        });

        let parsed = ParsedResumeToken::from_json(&json).unwrap();
        assert_eq!(parsed.provider, "claude");
        assert_eq!(parsed.model, Some("claude-3-opus".to_string()));
        assert_eq!(parsed.session_id, Some("session-123".to_string()));
    }

    #[test]
    fn test_resume_request_builder() {
        let handle = ResumeHandle::new(
            "claude",
            "claude-3-opus",
            "session-123",
            serde_json::json!({ "token": "abc" }),
        );

        let request = ResumeRequestBuilder::new(handle)
            .with_prompt("continue")
            .build();

        assert!(request.prompt.is_some());
        assert_eq!(request.prompt.unwrap(), "continue");
    }
}
