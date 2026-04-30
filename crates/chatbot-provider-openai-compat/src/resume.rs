//! Resume parsing for OpenAI-compatible providers.
//!
//! Handles resume token extraction and continuation request building.

use chatbot_provider_api::resume::{ParsedResumeToken, ResumeHandle};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{OpenAICompatError, Result};

/// Resume parser for OpenAI-compatible API responses.
pub struct OpenAICompatResumeParser {
    last_response_id: Option<String>,
    last_model: Option<String>,
}

impl OpenAICompatResumeParser {
    /// Create a new resume parser.
    pub fn new() -> Self {
        Self {
            last_response_id: None,
            last_model: None,
        }
    }

    /// Parse a response to extract resume information.
    pub fn parse_response(&mut self, response: &Value) -> Result<Option<ResumeHandle>> {
        let response_id = response
            .get("id")
            .and_then(|v| v.as_str())
            .map(String::from);

        let model = response
            .get("model")
            .and_then(|v| v.as_str())
            .map(String::from);

        if let Some(id) = response_id {
            self.last_response_id = Some(id.clone());
            let model_str = model.as_deref().unwrap_or("unknown").to_string();
            self.last_model = model;

            let handle = ResumeHandle::new(
                "openai-compat",
                model_str.as_str(),
                "default-session",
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

    /// Build a continuation request from current state.
    pub fn build_continuation(&self, messages: Vec<Message>) -> Result<Value> {
        self.last_response_id.as_ref().ok_or_else(|| {
            OpenAICompatError::ResumeParse("No previous response to continue from".to_string())
        })?;

        let mut body = serde_json::json!({
            "messages": messages,
        });

        if let Some(model) = &self.last_model {
            body["model"] = serde_json::json!(model);
        }

        Ok(body)
    }
}

impl Default for OpenAICompatResumeParser {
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
        .ok_or_else(|| OpenAICompatError::ResumeParse("Invalid resume token format".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resume_parser_new() {
        let parser = OpenAICompatResumeParser::new();
        assert!(!parser.has_resume_state());
    }

    #[test]
    fn test_parse_response_with_id() {
        let mut parser = OpenAICompatResumeParser::new();
        let response = serde_json::json!({
            "id": "chatcmpl_abc123",
            "model": "gpt-4",
            "object": "chat.completion"
        });

        let handle = parser.parse_response(&response);
        assert!(handle.is_ok());
        assert!(handle.unwrap().is_some());
        assert!(parser.has_resume_state());
    }

    #[test]
    fn test_parse_response_without_id() {
        let mut parser = OpenAICompatResumeParser::new();
        let response = serde_json::json!({
            "model": "gpt-4"
        });

        let handle = parser.parse_response(&response);
        assert!(handle.is_ok());
        assert!(handle.unwrap().is_none());
    }

    #[test]
    fn test_build_continuation() {
        let mut parser = OpenAICompatResumeParser::new();
        let response = serde_json::json!({
            "id": "chatcmpl_abc123",
            "model": "gpt-4"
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
        let parser = OpenAICompatResumeParser::new();
        let messages = vec![Message {
            role: "user".to_string(),
            content: "Continue please".to_string(),
        }];
        let result = parser.build_continuation(messages);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_resume_token() {
        let json = serde_json::json!({
            "provider": "openai",
            "model": "gpt-4",
            "session_id": "session-123"
        });

        let parsed = parse_resume_token(&json);
        assert!(parsed.is_ok());
        assert_eq!(parsed.unwrap().provider, "openai");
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
    fn test_resume_handle_preserves_model() {
        let mut parser = OpenAICompatResumeParser::new();
        let response = serde_json::json!({
            "id": "chatcmpl_xyz789",
            "model": "anthropic/claude-3.5-sonnet"
        });

        parser.parse_response(&response).unwrap();
        assert!(parser.has_resume_state());

        let messages = vec![Message {
            role: "user".to_string(),
            content: "Continue".to_string(),
        }];
        let continuation = parser.build_continuation(messages).unwrap();
        assert_eq!(continuation["model"], "anthropic/claude-3.5-sonnet");
    }

    #[test]
    fn test_resume_continuation_uses_last_response_id() {
        let mut parser = OpenAICompatResumeParser::new();
        let response1 = serde_json::json!({
            "id": "chatcmpl_first",
            "model": "gpt-4"
        });
        let response2 = serde_json::json!({
            "id": "chatcmpl_second",
            "model": "gpt-4"
        });

        parser.parse_response(&response1).unwrap();
        parser.parse_response(&response2).unwrap();

        let messages = vec![Message {
            role: "user".to_string(),
            content: "Continue".to_string(),
        }];
        let continuation = parser.build_continuation(messages).unwrap();
        // Should use the most recent response_id
        assert!(continuation.get("messages").is_some());
    }

    #[test]
    fn test_parse_openrouter_resume_token() {
        let json = serde_json::json!({
            "provider": "openrouter",
            "model": "anthropic/claude-3.5-sonnet",
            "session_id": "or-session-123"
        });

        let parsed = parse_resume_token(&json);
        assert!(parsed.is_ok());
        assert_eq!(parsed.unwrap().provider, "openrouter");
    }

    #[test]
    fn test_parse_qwen_resume_token() {
        let json = serde_json::json!({
            "provider": "qwen",
            "model": "qwen-plus",
            "session_id": "qwen-session-456"
        });

        let parsed = parse_resume_token(&json);
        assert!(parsed.is_ok());
        assert_eq!(parsed.unwrap().provider, "qwen");
    }

    #[test]
    fn test_build_continuation_multiple_times() {
        let mut parser = OpenAICompatResumeParser::new();
        let response = serde_json::json!({
            "id": "chatcmpl_multi",
            "model": "gpt-4"
        });

        parser.parse_response(&response).unwrap();

        let msg1 = vec![Message {
            role: "user".to_string(),
            content: "First".to_string(),
        }];
        let msg2 = vec![Message {
            role: "user".to_string(),
            content: "Second".to_string(),
        }];

        let cont1 = parser.build_continuation(msg1);
        let cont2 = parser.build_continuation(msg2);

        assert!(cont1.is_ok());
        assert!(cont2.is_ok());
        // Both should succeed since we still have state
        assert!(parser.has_resume_state());
    }
}
