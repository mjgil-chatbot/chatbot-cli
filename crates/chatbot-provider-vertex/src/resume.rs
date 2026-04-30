//! Vertex AI resume/safety challenge response parser.

use crate::Result;

/// Vertex AI resume token for session continuation.
#[derive(Debug, Clone)]
pub struct VertexResumeToken {
    /// Session ID for the conversation.
    pub session_id: String,
    /// Timestamp when the token was created.
    pub created_at: u64,
}

/// Vertex AI safety challenge data.
#[derive(Debug, Clone)]
pub struct VertexSafetyChallenge {
    /// Safety category.
    pub category: String,
    /// Block reason.
    pub block_reason: String,
    /// Safety settings adjustment suggestion.
    pub suggested_settings: Option<String>,
}

impl VertexResumeToken {
    /// Create a new resume token.
    pub fn new(session_id: String, created_at: u64) -> Self {
        Self {
            session_id,
            created_at,
        }
    }

    /// Check if the token is still valid.
    pub fn is_valid(&self, max_age_secs: u64) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        now.saturating_sub(self.created_at) < max_age_secs
    }
}

/// Vertex AI resume parser.
pub struct VertexResumeParser {
    session_id: Option<String>,
    safety_challenges: Vec<VertexSafetyChallenge>,
}

impl VertexResumeParser {
    /// Create a new resume parser.
    pub fn new() -> Self {
        Self {
            session_id: None,
            safety_challenges: Vec::new(),
        }
    }

    /// Set the session ID.
    pub fn set_session_id(&mut self, session_id: &str) {
        self.session_id = Some(session_id.to_string());
    }

    /// Add a safety challenge from the response.
    pub fn add_safety_challenge(&mut self, challenge: VertexSafetyChallenge) {
        self.safety_challenges.push(challenge);
    }

    /// Get all collected safety challenges.
    pub fn safety_challenges(&self) -> &[VertexSafetyChallenge] {
        &self.safety_challenges
    }

    /// Generate a resume request token.
    pub fn generate_resume_token(&self) -> Result<String> {
        let session_id = self
            .session_id
            .as_ref()
            .ok_or_else(|| crate::VertexError::ResumeParse("No session ID set".to_string()))?;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let token_data = serde_json::json!({
            "session_id": session_id,
            "created_at": now,
            "safety_challenges": self.safety_challenges.len(),
        });

        use base64::{engine::general_purpose::STANDARD, Engine};
        let encoded = STANDARD.encode(token_data.to_string());

        Ok(encoded)
    }

    /// Parse a safety feedback response from Vertex.
    pub fn parse_safety_feedback(
        &mut self,
        json: &serde_json::Value,
    ) -> Result<Option<VertexSafetyChallenge>> {
        if let Some(prompt_feedback) = json.get("promptFeedback") {
            if let Some(block_reason) = prompt_feedback.get("blockReason").and_then(|b| b.as_str())
            {
                let category = prompt_feedback
                    .get("blockReason")
                    .and_then(|_| serde_json::to_string(&prompt_feedback).ok())
                    .unwrap_or_default();

                let challenge = VertexSafetyChallenge {
                    category,
                    block_reason: block_reason.to_string(),
                    suggested_settings: prompt_feedback
                        .get("safetyRatings")
                        .and_then(|r| serde_json::to_string(r).ok()),
                };

                self.add_safety_challenge(challenge.clone());
                return Ok(Some(challenge));
            }
        }

        Ok(None)
    }

    /// Reset the parser state.
    pub fn reset(&mut self) {
        self.session_id = None;
        self.safety_challenges.clear();
    }
}

impl Default for VertexResumeParser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vertex_resume_token_new() {
        let token = VertexResumeToken::new("session-123".to_string(), 1000);
        assert_eq!(token.session_id, "session-123");
        assert_eq!(token.created_at, 1000);
    }

    #[test]
    fn test_vertex_resume_token_is_valid() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let token = VertexResumeToken::new("session-123".to_string(), now);
        assert!(token.is_valid(100));
    }

    #[test]
    fn test_vertex_resume_parser_new() {
        let parser = VertexResumeParser::new();
        assert!(parser.session_id.is_none());
        assert!(parser.safety_challenges.is_empty());
    }

    #[test]
    fn test_vertex_resume_parser_set_session_id() {
        let mut parser = VertexResumeParser::new();
        parser.set_session_id("test-session");
        assert_eq!(parser.session_id, Some("test-session".to_string()));
    }

    #[test]
    fn test_vertex_resume_parser_add_challenge() {
        let mut parser = VertexResumeParser::new();
        let challenge = VertexSafetyChallenge {
            category: "harm".to_string(),
            block_reason: "HARassment".to_string(),
            suggested_settings: Some("low".to_string()),
        };
        parser.add_safety_challenge(challenge);
        assert_eq!(parser.safety_challenges().len(), 1);
    }

    #[test]
    fn test_vertex_resume_parser_reset() {
        let mut parser = VertexResumeParser::new();
        parser.set_session_id("test-session");
        parser.reset();
        assert!(parser.session_id.is_none());
    }

    #[test]
    fn test_generate_resume_token() {
        let mut parser = VertexResumeParser::new();
        parser.set_session_id("test-session");
        let token = parser.generate_resume_token();
        assert!(token.is_ok());
        let token_str = token.unwrap();
        assert!(!token_str.is_empty());
    }

    #[test]
    fn test_generate_resume_token_no_session() {
        let parser = VertexResumeParser::new();
        let token = parser.generate_resume_token();
        assert!(token.is_err());
    }

    #[test]
    fn test_parse_safety_feedback() {
        let mut parser = VertexResumeParser::new();
        let json = serde_json::json!({
            "promptFeedback": {
                "blockReason": "SAFETY",
                "safetyRatings": [{"category": "HARASSMENT", "probability": "NEGLIGIBLE"}]
            }
        });
        let result = parser.parse_safety_feedback(&json);
        assert!(result.is_ok());
        assert!(
            matches!(result.unwrap(), Some(VertexSafetyChallenge { block_reason, .. }) if block_reason == "SAFETY")
        );
    }
}
