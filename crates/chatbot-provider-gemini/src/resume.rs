//! Resume parsing for Gemini provider.
//!
//! Handles resume token extraction and continuation request building.

use chatbot_provider_api::resume::{ParsedResumeToken, ResumeHandle};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{GeminiError, Result};

/// Resume parser for Gemini API responses.
pub struct GeminiResumeParser {
    last_response_prompt_feedback: Option<Value>,
}

impl GeminiResumeParser {
    /// Create a new resume parser.
    pub fn new() -> Self {
        Self {
            last_response_prompt_feedback: None,
        }
    }

    /// Parse a response to extract resume information.
    pub fn parse_response(&mut self, response: &Value) -> Result<Option<ResumeHandle>> {
        // Extract prompt feedback if available
        if let Some(feedback) = response.get("promptFeedback") {
            self.last_response_prompt_feedback = Some(feedback.clone());
        }

        // Gemini doesn't have a formal session ID like other providers
        // We use the model and a hash of the prompt as a resume handle
        let model = response
            .get("modelVersion")
            .or_else(|| response.get("model"))
            .and_then(|v| v.as_str())
            .unwrap_or("gemini-1.5-pro");

        let handle = ResumeHandle::new(
            "google",
            model,
            "default-session",
            serde_json::json!({
                "promptFeedback": self.last_response_prompt_feedback.clone(),
                "type": "resume"
            }),
        );

        Ok(Some(handle))
    }

    /// Check if we have a valid resume state.
    pub fn has_resume_state(&self) -> bool {
        self.last_response_prompt_feedback.is_some()
    }

    /// Build a continuation request from current state.
    pub fn build_continuation(&self, new_contents: Vec<Content>) -> Result<Value> {
        let mut body = serde_json::json!({
            "contents": new_contents,
        });

        if let Some(feedback) = &self.last_response_prompt_feedback {
            body["promptFeedback"] = feedback.clone();
        }

        Ok(body)
    }
}

impl Default for GeminiResumeParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Content structure matching the request module.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Content {
    pub role: Option<String>,
    pub parts: Vec<Part>,
}

/// Part structure matching the request module.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Part {
    pub text: Option<String>,
}

/// Parse a resume token from JSON.
pub fn parse_resume_token(json: &Value) -> Result<ParsedResumeToken> {
    ParsedResumeToken::from_json(json)
        .ok_or_else(|| GeminiError::ResumeParse("Invalid resume token format".to_string()))
}

/// Build a resume request from a handle.
pub fn build_resume_request(handle: ResumeHandle, model: &str) -> Value {
    serde_json::json!({
        "model": model,
        "contents": [],
        "resume_token": handle.resume_token,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gemini_resume_parser_new() {
        let parser = GeminiResumeParser::new();
        assert!(!parser.has_resume_state());
    }

    #[test]
    fn test_parse_response_with_model() {
        let mut parser = GeminiResumeParser::new();
        let response = serde_json::json!({
            "modelVersion": "gemini-1.5-pro",
            "promptFeedback": {
                "safetyRatings": []
            }
        });

        let handle = parser.parse_response(&response);
        assert!(handle.is_ok());
        assert!(handle.unwrap().is_some());
        assert!(parser.has_resume_state());
    }

    #[test]
    fn test_build_continuation() {
        let mut parser = GeminiResumeParser::new();
        let response = serde_json::json!({
            "modelVersion": "gemini-1.5-pro",
            "promptFeedback": {
                "safetyRatings": []
            }
        });

        parser.parse_response(&response).unwrap();

        let new_contents = vec![Content {
            role: Some("user".to_string()),
            parts: vec![Part {
                text: Some("Continue please".to_string()),
            }],
        }];

        let continuation = parser.build_continuation(new_contents);
        assert!(continuation.is_ok());
    }

    #[test]
    fn test_parse_resume_token() {
        let json = serde_json::json!({
            "provider": "google",
            "model": "gemini-1.5-pro",
            "session_id": "session-123"
        });

        let parsed = parse_resume_token(&json);
        assert!(parsed.is_ok());
        assert_eq!(parsed.unwrap().provider, "google");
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
    fn test_resume_handle_creation_with_prompt_feedback() {
        let mut parser = GeminiResumeParser::new();
        let response = serde_json::json!({
            "modelVersion": "gemini-1.5-flash",
            "promptFeedback": {
                "safetyRatings": [
                    {"category": "HARM_CATEGORY_DANGEROUS", "probability": "NEGLIGIBLE"}
                ]
            }
        });

        let handle_result = parser.parse_response(&response);
        assert!(handle_result.is_ok());
        let handle_opt = handle_result.unwrap();
        assert!(handle_opt.is_some());

        let handle = handle_opt.unwrap();
        assert_eq!(handle.provider, "google");
        assert_eq!(handle.model, "gemini-1.5-flash");
    }

    #[test]
    fn test_resume_parser_without_prompt_feedback() {
        let mut parser = GeminiResumeParser::new();
        let response = serde_json::json!({
            "modelVersion": "gemini-1.5-pro"
            // No promptFeedback
        });

        let handle_result = parser.parse_response(&response);
        assert!(handle_result.is_ok());
        assert!(handle_result.unwrap().is_some());
        assert!(!parser.has_resume_state()); // No feedback stored
    }

    #[test]
    fn test_build_continuation_preserves_prompt_feedback() {
        let mut parser = GeminiResumeParser::new();
        let response = serde_json::json!({
            "modelVersion": "gemini-1.5-pro",
            "promptFeedback": {
                "safetyRatings": []
            }
        });

        parser.parse_response(&response).unwrap();
        assert!(parser.has_resume_state());

        let new_contents = vec![Content {
            role: Some("user".to_string()),
            parts: vec![Part {
                text: Some("Continue".to_string()),
            }],
        }];

        let continuation = parser.build_continuation(new_contents);
        assert!(continuation.is_ok());
        let body = continuation.unwrap();
        assert!(body.get("promptFeedback").is_some());
    }

    #[test]
    fn test_build_resume_request_function() {
        let handle = ResumeHandle::new(
            "google",
            "gemini-1.5-pro",
            "session-123",
            serde_json::json!({"token": "abc"}),
        );

        let request = build_resume_request(handle, "gemini-1.5-pro");
        assert_eq!(request["model"], "gemini-1.5-pro");
        assert!(request.get("resume_token").is_some());
    }
}
