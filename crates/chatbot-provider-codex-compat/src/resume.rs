//! Resume parsing for Codex-family providers.
//!
//! Handles resume token extraction and continuation request building.

use chatbot_provider_api::resume::{ParsedResumeToken, ResumeHandle, ResumeRequestBuilder};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{CodexCompatError, Result};

/// Resume parser for Codex API responses.
pub struct CodexResumeParser {
    last_response_id: Option<String>,
}

impl CodexResumeParser {
    /// Create a new resume parser.
    pub fn new() -> Self {
        Self {
            last_response_id: None,
        }
    }

    /// Parse a response to extract resume information.
    pub fn parse_response(&mut self, response: &Value) -> Result<Option<ResumeHandle>> {
        let response_id = response
            .get("id")
            .and_then(|v| v.as_str())
            .map(String::from);

        if let Some(id) = response_id {
            self.last_response_id = Some(id.clone());

            let handle = ResumeHandle::new(
                "codex",
                response
                    .get("model")
                    .and_then(|v| v.as_str())
                    .unwrap_or("codex"),
                response
                    .get("session_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("default"),
                serde_json::json!({
                    "response_id": id,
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
        self.last_response_id.is_some()
    }

    /// Get the last response ID.
    pub fn last_response_id(&self) -> Option<&str> {
        self.last_response_id.as_deref()
    }

    /// Build a continuation request from current state.
    pub fn build_continuation(&self, messages: Vec<Message>) -> Result<Value> {
        let response_id = self.last_response_id.as_ref().ok_or_else(|| {
            CodexCompatError::ResumeParse("No previous response to continue from".to_string())
        })?;

        Ok(serde_json::json!({
            "response_id": response_id,
            "messages": messages,
        }))
    }
}

impl Default for CodexResumeParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Message for continuation requests.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

/// Parse a resume token from JSON.
pub fn parse_resume_token(json: &Value) -> Result<ParsedResumeToken> {
    ParsedResumeToken::from_json(json)
        .ok_or_else(|| CodexCompatError::ResumeParse("Invalid resume token format".to_string()))
}

/// Build a resume request from a handle.
pub fn build_resume_request(handle: ResumeHandle) -> ResumeRequestBuilder {
    ResumeRequestBuilder::new(handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_codex_resume_parser_new() {
        let parser = CodexResumeParser::new();
        assert!(!parser.has_resume_state());
    }

    #[test]
    fn test_parse_response_with_id() {
        let mut parser = CodexResumeParser::new();
        let response = serde_json::json!({
            "id": "codex_abc123",
            "model": "codex",
            "object": "chat.completion"
        });

        let handle = parser.parse_response(&response);
        assert!(handle.is_ok());
        assert!(handle.unwrap().is_some());
    }

    #[test]
    fn test_parse_response_without_id() {
        let mut parser = CodexResumeParser::new();
        let response = serde_json::json!({
            "model": "codex"
        });

        let handle = parser.parse_response(&response);
        assert!(handle.is_ok());
        assert!(handle.unwrap().is_none());
    }

    #[test]
    fn test_build_continuation() {
        let mut parser = CodexResumeParser::new();
        let response = serde_json::json!({
            "id": "codex_abc123",
            "model": "codex"
        });

        parser.parse_response(&response).unwrap();
        let messages = vec![Message {
            role: "user".to_string(),
            content: "Continue please".to_string(),
        }];
        let continuation = parser.build_continuation(messages);
        assert!(continuation.is_ok());
    }

    #[test]
    fn test_build_continuation_without_state() {
        let parser = CodexResumeParser::new();
        let messages = vec![Message {
            role: "user".to_string(),
            content: "Continue please".to_string(),
        }];
        let result = parser.build_continuation(messages);
        assert!(result.is_err());
    }

    #[test]
    fn test_resume_handle_extraction() {
        let mut parser = CodexResumeParser::new();
        let response = serde_json::json!({
            "id": "codex_session_xyz_789",
            "model": "gpt-4o",
            "session_id": "session_123"
        });

        let handle_result = parser.parse_response(&response);
        assert!(handle_result.is_ok());
        let handle_opt = handle_result.unwrap();
        assert!(handle_opt.is_some());

        let handle = handle_opt.unwrap();
        assert_eq!(handle.provider, "codex");
        assert_eq!(handle.model, "gpt-4o");
        assert!(handle.resume_token.get("response_id").is_some());
    }

    #[test]
    fn test_resume_handle_reusability() {
        let mut parser = CodexResumeParser::new();
        let response = serde_json::json!({
            "id": "codex_abc123",
            "model": "gpt-4-turbo"
        });

        parser.parse_response(&response).unwrap();

        // Verify the parser can build continuation multiple times
        let messages = vec![Message {
            role: "user".to_string(),
            content: "First continuation".to_string(),
        }];
        let first = parser.build_continuation(messages.clone());
        assert!(first.is_ok());

        let second = parser.build_continuation(messages);
        assert!(second.is_ok());

        // Verify both use the same response_id
        let first_json = first.unwrap();
        let second_json = second.unwrap();
        assert_eq!(
            first_json.get("response_id").unwrap(),
            second_json.get("response_id").unwrap()
        );
    }

    #[test]
    fn test_invalid_resume_token_rejection() {
        let json = serde_json::json!({
            "not": "a valid resume token structure"
        });

        let parsed = parse_resume_token(&json);
        assert!(parsed.is_err());
    }

    #[test]
    fn test_partial_resume_token_rejection() {
        // Missing required provider field
        let json = serde_json::json!({
            "model": "gpt-4o"
        });

        let parsed = parse_resume_token(&json);
        assert!(parsed.is_err());
    }

    #[test]
    fn test_parse_resume_token() {
        let json = serde_json::json!({
            "provider": "codex",
            "model": "codex",
            "session_id": "session-123"
        });

        let parsed = parse_resume_token(&json);
        assert!(parsed.is_ok());
        assert_eq!(parsed.unwrap().provider, "codex");
    }

    #[test]
    fn test_parse_invalid_resume_token() {
        let json = serde_json::json!({
            "not": "a valid resume token"
        });

        let parsed = parse_resume_token(&json);
        assert!(parsed.is_err());
    }
}
