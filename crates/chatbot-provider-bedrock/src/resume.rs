//! Bedrock resume parser for session continuation.

use crate::{BedrockError, Result};

use chatbot_provider_api::adapter::ResumeRequest;

/// Bedrock resume parser.
pub struct BedrockResumeParser;

impl BedrockResumeParser {
    /// Create a new resume parser.
    pub fn new() -> Self {
        Self
    }

    /// Parse a resume handle into a continuation request.
    pub fn parse_resume(&self, handle: &[u8]) -> Result<ResumeRequest> {
        if handle.is_empty() {
            return Err(BedrockError::ResumeParse("Empty resume handle".to_string()));
        }

        // Try to parse as JSON first
        if let Ok(json) = serde_json::from_slice::<serde_json::Value>(handle) {
            return self.parse_resume_from_json(&json);
        }

        // Fall back to string parsing
        if let Ok(s) = std::str::from_utf8(handle) {
            return self.parse_resume_from_string(s);
        }

        Err(BedrockError::ResumeParse(
            "Cannot parse resume handle as UTF-8 or JSON".to_string(),
        ))
    }

    /// Parse resume handle from JSON value.
    fn parse_resume_from_json(&self, json: &serde_json::Value) -> Result<ResumeRequest> {
        let model = json
            .get("model")
            .and_then(|v| v.as_str())
            .unwrap_or("claude-3-sonnet")
            .to_string();

        let session_id = json
            .get("session_id")
            .and_then(|v| v.as_str())
            .map(String::from)
            .unwrap_or_else(|| "default".to_string());

        let resume_token = json.get("resume_token").cloned();

        Ok(ResumeRequest {
            model,
            session_id,
            resume_token,
            system_prompt: json
                .get("system_prompt")
                .and_then(|v| v.as_str())
                .map(String::from),
        })
    }

    /// Parse resume handle from string.
    fn parse_resume_from_string(&self, s: &str) -> Result<ResumeRequest> {
        // Try JSON directly
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(s) {
            return self.parse_resume_from_json(&json);
        }

        Err(BedrockError::ResumeParse(format!(
            "Cannot parse resume string: {}",
            s.chars().take(50).collect::<String>()
        )))
    }
}

impl Default for BedrockResumeParser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bedrock_resume_parser_default() {
        let _parser = BedrockResumeParser::new();
    }

    #[test]
    fn test_parse_resume_empty() {
        let parser = BedrockResumeParser::new();
        let result = parser.parse_resume(&[]);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_resume_json() {
        let parser = BedrockResumeParser::new();
        let json = serde_json::json!({
            "model": "claude-3-sonnet",
            "session_id": "test-session",
            "resume_token": {"token": "abc"},
            "system_prompt": "You are helpful"
        });
        let handle = serde_json::to_vec(&json).unwrap();
        let result = parser.parse_resume(&handle);
        assert!(result.is_ok());
        let resume = result.unwrap();
        assert_eq!(resume.model, "claude-3-sonnet");
        assert_eq!(resume.session_id, "test-session");
    }

    #[test]
    fn test_parse_resume_from_string() {
        let parser = BedrockResumeParser::new();
        let s = r#"{"model":"claude-3","session_id":"default"}"#;
        let result = parser.parse_resume(s.as_bytes());
        assert!(result.is_ok());
    }
}
