//! Azure OpenAI resume/challenge response parser.

use crate::Result;

/// Azure OpenAI resume token validation.
#[derive(Debug, Clone)]
pub struct AzureResumeToken {
    /// Session ID for the conversation.
    pub session_id: String,
    /// Timestamp when the token was created.
    pub created_at: u64,
}

/// Azure OpenAI resume challenge data.
#[derive(Debug, Clone)]
pub struct AzureChallengeData {
    /// Challenge message from Azure.
    pub challenge: String,
    /// Session persistence token.
    pub session_token: Option<String>,
    /// Time window for challenge.
    pub valid_until: Option<u64>,
}

impl AzureResumeToken {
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

/// Azure OpenAI resume parser.
pub struct AzureResumeParser {
    session_id: Option<String>,
    challenges: Vec<AzureChallengeData>,
}

impl AzureResumeParser {
    /// Create a new resume parser.
    pub fn new() -> Self {
        Self {
            session_id: None,
            challenges: Vec::new(),
        }
    }

    /// Set the session ID.
    pub fn set_session_id(&mut self, session_id: &str) {
        self.session_id = Some(session_id.to_string());
    }

    /// Add a challenge from the response.
    pub fn add_challenge(&mut self, challenge: AzureChallengeData) {
        self.challenges.push(challenge);
    }

    /// Parse a challenge header from Azure OpenAI response.
    pub fn parse_challenge_header(&mut self, header: &str) -> Result<Option<AzureChallengeData>> {
        let header = header.trim();
        if header.is_empty() {
            return Ok(None);
        }

        // Azure challenge header format: "challenge=<base64>"
        if let Some(value) = header.strip_prefix("challenge=") {
            let challenge = Self::decode_challenge(value)?;
            return Ok(Some(challenge));
        }

        Ok(None)
    }

    /// Decode a base64-encoded challenge.
    fn decode_challenge(encoded: &str) -> Result<AzureChallengeData> {
        use base64::{engine::general_purpose::STANDARD, Engine};

        let decoded = STANDARD
            .decode(encoded)
            .map_err(|e| crate::AzureError::ResumeParse(format!("Base64 decode failed: {}", e)))?;

        let json_str = String::from_utf8(decoded)
            .map_err(|e| crate::AzureError::ResumeParse(format!("UTF-8 decode failed: {}", e)))?;

        let json: serde_json::Value = serde_json::from_str(&json_str)
            .map_err(|e| crate::AzureError::ResumeParse(format!("JSON parse failed: {}", e)))?;

        Ok(AzureChallengeData {
            challenge: json
                .get("challenge")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            session_token: json
                .get("session_token")
                .and_then(|v| v.as_str())
                .map(String::from),
            valid_until: json.get("valid_until").and_then(|v| v.as_u64()),
        })
    }

    /// Get all collected challenges.
    pub fn challenges(&self) -> &[AzureChallengeData] {
        &self.challenges
    }

    /// Generate a resume request token.
    pub fn generate_resume_token(&self) -> Result<String> {
        let session_id = self
            .session_id
            .as_ref()
            .ok_or_else(|| crate::AzureError::ResumeParse("No session ID set".to_string()))?;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let token_data = serde_json::json!({
            "session_id": session_id,
            "created_at": now,
            "challenges": self.challenges.len(),
        });

        use base64::{engine::general_purpose::STANDARD, Engine};
        let encoded = STANDARD.encode(token_data.to_string());

        Ok(encoded)
    }

    /// Reset the parser state.
    pub fn reset(&mut self) {
        self.session_id = None;
        self.challenges.clear();
    }
}

impl Default for AzureResumeParser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_azure_resume_token_new() {
        let token = AzureResumeToken::new("session-123".to_string(), 1000);
        assert_eq!(token.session_id, "session-123");
        assert_eq!(token.created_at, 1000);
    }

    #[test]
    fn test_azure_resume_token_is_valid() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let token = AzureResumeToken::new("session-123".to_string(), now);
        assert!(token.is_valid(100));
    }

    #[test]
    fn test_azure_resume_parser_new() {
        let parser = AzureResumeParser::new();
        assert!(parser.session_id.is_none());
        assert!(parser.challenges.is_empty());
    }

    #[test]
    fn test_azure_resume_parser_set_session_id() {
        let mut parser = AzureResumeParser::new();
        parser.set_session_id("test-session");
        assert_eq!(parser.session_id, Some("test-session".to_string()));
    }

    #[test]
    fn test_azure_resume_parser_add_challenge() {
        let mut parser = AzureResumeParser::new();
        let challenge = AzureChallengeData {
            challenge: "prove-human".to_string(),
            session_token: Some("token-abc".to_string()),
            valid_until: Some(2000),
        };
        parser.add_challenge(challenge);
        assert_eq!(parser.challenges().len(), 1);
    }

    #[test]
    fn test_azure_resume_parser_reset() {
        let mut parser = AzureResumeParser::new();
        parser.set_session_id("test-session");
        parser.reset();
        assert!(parser.session_id.is_none());
    }

    #[test]
    fn test_generate_resume_token() {
        let mut parser = AzureResumeParser::new();
        parser.set_session_id("test-session");
        let token = parser.generate_resume_token();
        assert!(token.is_ok());
        let token_str = token.unwrap();
        assert!(!token_str.is_empty());
    }

    #[test]
    fn test_generate_resume_token_no_session() {
        let parser = AzureResumeParser::new();
        let token = parser.generate_resume_token();
        assert!(token.is_err());
    }
}
