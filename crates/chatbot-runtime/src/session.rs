//! Session management.
//!
//! Manages chat sessions including history, state, and metadata.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Session identifier.
pub type SessionId = String;

/// Message in a session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    /// Message role (user, assistant, system).
    pub role: String,
    /// Message content.
    pub content: String,
    /// Timestamp.
    pub timestamp: DateTime<Utc>,
}

/// Session state.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum SessionState {
    Active,
    Paused,
    Completed,
}

/// A chat session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    /// Session ID.
    pub id: SessionId,
    /// Provider ID.
    pub provider_id: String,
    /// Model used.
    pub model: String,
    /// Session messages.
    pub messages: Vec<Message>,
    /// Session state.
    pub state: SessionState,
    /// Created timestamp.
    pub created_at: DateTime<Utc>,
    /// Updated timestamp.
    pub updated_at: DateTime<Utc>,
    /// Usage statistics.
    pub usage: UsageStats,
}

/// Usage statistics for a session.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageStats {
    /// Total input tokens.
    pub input_tokens: u64,
    /// Total output tokens.
    pub output_tokens: u64,
    /// Total API calls.
    pub api_calls: u64,
}

impl Session {
    /// Create a new session.
    pub fn new(id: SessionId, provider_id: &str, model: &str) -> Self {
        let now = Utc::now();
        Self {
            id,
            provider_id: provider_id.to_string(),
            model: model.to_string(),
            messages: Vec::new(),
            state: SessionState::Active,
            created_at: now,
            updated_at: now,
            usage: UsageStats::default(),
        }
    }

    /// Add a message to the session.
    pub fn add_message(&mut self, role: &str, content: &str) {
        self.messages.push(Message {
            role: role.to_string(),
            content: content.to_string(),
            timestamp: Utc::now(),
        });
        self.updated_at = Utc::now();
    }

    /// Add a user message.
    pub fn add_user_message(&mut self, content: &str) {
        self.add_message("user", content);
    }

    /// Add an assistant message.
    pub fn add_assistant_message(&mut self, content: &str) {
        self.add_message("assistant", content);
    }

    /// Get message count.
    pub fn message_count(&self) -> usize {
        self.messages.len()
    }

    /// Update usage stats.
    pub fn update_usage(&mut self, input_tokens: u64, output_tokens: u64) {
        self.usage.input_tokens += input_tokens;
        self.usage.output_tokens += output_tokens;
        self.usage.api_calls += 1;
        self.updated_at = Utc::now();
    }

    /// Pause the session.
    pub fn pause(&mut self) {
        self.state = SessionState::Paused;
        self.updated_at = Utc::now();
    }

    /// Complete the session.
    pub fn complete(&mut self) {
        self.state = SessionState::Completed;
        self.updated_at = Utc::now();
    }
}

/// Session manager.
pub struct SessionManager {
    sessions: std::collections::HashMap<SessionId, Session>,
}

impl SessionManager {
    /// Create a new session manager.
    pub fn new() -> Self {
        Self {
            sessions: std::collections::HashMap::new(),
        }
    }

    /// Create a new session.
    pub fn create_session(
        &mut self,
        id: SessionId,
        provider_id: &str,
        model: &str,
    ) -> &mut Session {
        let session = Session::new(id.clone(), provider_id, model);
        self.sessions.insert(id.clone(), session);
        self.sessions.get_mut(&id).unwrap()
    }

    /// Get a session by ID.
    pub fn get_session(&self, id: &SessionId) -> Option<&Session> {
        self.sessions.get(id)
    }

    /// Get a mutable session by ID.
    pub fn get_session_mut(&mut self, id: &SessionId) -> Option<&mut Session> {
        self.sessions.get_mut(id)
    }

    /// List all session IDs.
    pub fn session_ids(&self) -> Vec<&SessionId> {
        self.sessions.keys().collect()
    }

    /// Delete a session.
    pub fn delete_session(&mut self, id: &SessionId) -> Option<Session> {
        self.sessions.remove(id)
    }

    /// Get session count.
    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_new() {
        let session = Session::new(
            "test-session".to_string(),
            "anthropic",
            "claude-3-5-haiku-20241022",
        );
        assert_eq!(session.id, "test-session");
        assert_eq!(session.provider_id, "anthropic");
        assert_eq!(session.model, "claude-3-5-haiku-20241022");
        assert_eq!(session.state, SessionState::Active);
        assert_eq!(session.message_count(), 0);
    }

    #[test]
    fn test_session_add_messages() {
        let mut session = Session::new(
            "test-session".to_string(),
            "anthropic",
            "claude-3-5-haiku-20241022",
        );
        session.add_user_message("Hello");
        session.add_assistant_message("Hi there!");
        assert_eq!(session.message_count(), 2);
    }

    #[test]
    fn test_session_update_usage() {
        let mut session = Session::new(
            "test-session".to_string(),
            "anthropic",
            "claude-3-5-haiku-20241022",
        );
        session.update_usage(100, 50);
        assert_eq!(session.usage.input_tokens, 100);
        assert_eq!(session.usage.output_tokens, 50);
        assert_eq!(session.usage.api_calls, 1);
    }

    #[test]
    fn test_session_pause_and_complete() {
        let mut session = Session::new(
            "test-session".to_string(),
            "anthropic",
            "claude-3-5-haiku-20241022",
        );
        session.pause();
        assert!(matches!(session.state, SessionState::Paused));
        session.complete();
        assert!(matches!(session.state, SessionState::Completed));
    }

    #[test]
    fn test_session_manager_new() {
        let manager = SessionManager::new();
        assert_eq!(manager.session_count(), 0);
    }

    #[test]
    fn test_session_manager_create() {
        let mut manager = SessionManager::new();
        manager.create_session("s1".to_string(), "anthropic", "claude-3-5-haiku-20241022");
        assert_eq!(manager.session_count(), 1);
        assert!(manager.get_session(&"s1".to_string()).is_some());
    }

    #[test]
    fn test_session_manager_delete() {
        let mut manager = SessionManager::new();
        manager.create_session("s1".to_string(), "anthropic", "claude-3-5-haiku-20241022");
        let deleted = manager.delete_session(&"s1".to_string());
        assert!(deleted.is_some());
        assert_eq!(manager.session_count(), 0);
    }
}
