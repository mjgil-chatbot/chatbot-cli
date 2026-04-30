//! Resume parsing for Claude-family providers.
//!
//! Handles resume token extraction and continuation request building.

use chatbot_provider_api::resume::{ParsedResumeToken, ResumeHandle, ResumeRequestBuilder};
use serde_json::Value;

use crate::{ClaudeCompatError, Result};

/// Resume parser for Claude API responses.
pub struct ClaudeResumeParser {
    #[allow(dead_code)]
    last_response_id: Option<String>,
    last_message_id: Option<String>,
}

impl ClaudeResumeParser {
    /// Create a new resume parser.
    pub fn new() -> Self {
        Self {
            last_response_id: None,
            last_message_id: None,
        }
    }

    /// Parse a response to extract resume information.
    pub fn parse_response(&mut self, response: &Value) -> Result<Option<ResumeHandle>> {
        // Extract message ID
        let message_id = response
            .get("id")
            .and_then(|v| v.as_str())
            .map(String::from);

        if let Some(id) = message_id {
            self.last_message_id = Some(id.clone());

            // Build resume handle
            let handle = ResumeHandle::new(
                "anthropic",
                response
                    .get("model")
                    .and_then(|v| v.as_str())
                    .unwrap_or("claude-3-5-sonnet-20241022"),
                response
                    .get("session_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("default"),
                serde_json::json!({
                    "message_id": id,
                    "type": "resume"
                }),
            );

            Ok(Some(handle))
        } else {
            Ok(None)
        }
    }

    /// Check if we have a valid resume state.
    pub fn has_resume_state(&self) -> bool {
        self.last_message_id.is_some()
    }

    /// Get the last message ID.
    pub fn last_message_id(&self) -> Option<&str> {
        self.last_message_id.as_deref()
    }

    /// Build a continuation request from current state.
    pub fn build_continuation(&self, prompt: &str) -> Result<Value> {
        let message_id = self.last_message_id.as_ref().ok_or_else(|| {
            ClaudeCompatError::ResumeParse("No previous message to continue from".to_string())
        })?;

        Ok(serde_json::json!({
            "message_id": message_id,
            "prompt": prompt,
        }))
    }
}

impl Default for ClaudeResumeParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse a resume token from JSON.
pub fn parse_resume_token(json: &Value) -> Result<ParsedResumeToken> {
    ParsedResumeToken::from_json(json)
        .ok_or_else(|| ClaudeCompatError::ResumeParse("Invalid resume token format".to_string()))
}

/// Build a resume request from a handle.
pub fn build_resume_request(handle: ResumeHandle) -> ResumeRequestBuilder {
    ResumeRequestBuilder::new(handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_claude_resume_parser_new() {
        let parser = ClaudeResumeParser::new();
        assert!(!parser.has_resume_state());
    }

    #[test]
    fn test_parse_response_with_message_id() {
        let mut parser = ClaudeResumeParser::new();
        let response = serde_json::json!({
            "id": "msg_abc123",
            "model": "claude-3-5-sonnet-20241022",
            "type": "message"
        });

        let handle = parser.parse_response(&response);
        assert!(handle.is_ok());
        assert!(handle.unwrap().is_some());
    }

    #[test]
    fn test_parse_response_without_message_id() {
        let mut parser = ClaudeResumeParser::new();
        let response = serde_json::json!({
            "model": "claude-3-5-sonnet-20241022"
        });

        let handle = parser.parse_response(&response);
        assert!(handle.is_ok());
        assert!(handle.unwrap().is_none());
    }

    #[test]
    fn test_build_continuation() {
        let mut parser = ClaudeResumeParser::new();
        let response = serde_json::json!({
            "id": "msg_abc123",
            "model": "claude-3-5-sonnet-20241022",
            "type": "message"
        });

        parser.parse_response(&response).unwrap();
        let continuation = parser.build_continuation("Continue please");
        assert!(continuation.is_ok());
    }

    #[test]
    fn test_build_continuation_without_state() {
        let parser = ClaudeResumeParser::new();
        let result = parser.build_continuation("Continue please");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_resume_token() {
        let json = serde_json::json!({
            "provider": "anthropic",
            "model": "claude-3-5-sonnet-20241022",
            "session_id": "session-123"
        });

        let parsed = parse_resume_token(&json);
        assert!(parsed.is_ok());
        assert_eq!(parsed.unwrap().provider, "anthropic");
    }

    #[test]
    fn test_parse_invalid_resume_token() {
        let json = serde_json::json!({
            "not": "a valid resume token"
        });

        let parsed = parse_resume_token(&json);
        assert!(parsed.is_err());
    }

    #[test]
    fn test_build_resume_request() {
        let handle = ResumeHandle::new(
            "anthropic",
            "claude-3-5-sonnet-20241022",
            "session-123",
            serde_json::json!({ "token": "abc" }),
        );

        let request = build_resume_request(handle)
            .with_prompt("Continue from where we left off")
            .build();

        assert!(request.prompt.is_some());
    }

    #[test]
    fn test_resume_handle_extraction_persists_message_id() {
        let mut parser = ClaudeResumeParser::new();
        let response = serde_json::json!({
            "id": "msg_xyz789",
            "model": "claude-3-5-haiku-20241022",
            "session_id": "session_abc"
        });

        parser.parse_response(&response).unwrap();
        assert!(parser.has_resume_state());
        assert_eq!(parser.last_message_id(), Some("msg_xyz789"));
    }

    #[test]
    fn test_resume_token_fallback_behavior() {
        let mut parser = ClaudeResumeParser::new();
        let response = serde_json::json!({
            "model": "claude-3-5-sonnet-20241022"
            // No id field - resume should return None
        });

        let handle = parser.parse_response(&response);
        assert!(handle.is_ok());
        assert!(handle.unwrap().is_none());
        assert!(!parser.has_resume_state());
    }

    #[test]
    fn test_resume_continuation_preserves_message_id() {
        let mut parser = ClaudeResumeParser::new();
        let response = serde_json::json!({
            "id": "msg_original_123",
            "model": "claude-3-5-sonnet-20241022"
        });

        parser.parse_response(&response).unwrap();

        let continuation1 = parser.build_continuation("First continuation");
        let continuation2 = parser.build_continuation("Second continuation");

        assert!(continuation1.is_ok());
        assert!(continuation2.is_ok());

        // Both should reference the same original message_id
        let cont1 = continuation1.unwrap();
        let cont2 = continuation2.unwrap();
        let msg_id_1 = cont1.get("message_id").unwrap().as_str().unwrap();
        let msg_id_2 = cont2.get("message_id").unwrap().as_str().unwrap();
        assert_eq!(msg_id_1, msg_id_2);
        assert_eq!(msg_id_1, "msg_original_123");
    }

    #[test]
    fn test_minimax_resume_token_parsing() {
        let json = serde_json::json!({
            "provider": "minimax",
            "model": "MiniMax-M2.7",
            "session_id": "minimax-session-456"
        });

        let parsed = parse_resume_token(&json);
        assert!(parsed.is_ok());
        assert_eq!(parsed.unwrap().provider, "minimax");
    }

    #[test]
    fn test_glm_resume_token_parsing() {
        let json = serde_json::json!({
            "provider": "zhipu",
            "model": "glm-4",
            "session_id": "glm-session-789"
        });

        let parsed = parse_resume_token(&json);
        assert!(parsed.is_ok());
        assert_eq!(parsed.unwrap().provider, "zhipu");
    }
}
