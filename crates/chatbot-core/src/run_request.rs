//! Normalized run request model for chatbot.
//!
//! A structured type carrying prompt, session choice, provider selection, mode,
//! workspace roots, output mode, and approval settings for all command surfaces.

use crate::agent::AgentMode;
use crate::ids::SessionId;
use crate::run_enums::{ApprovalMode, OutputMode};
use crate::tools::RiskLevel;
use serde::{Deserialize, Serialize};

/// Normalized run request used across all command surfaces.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RunRequest {
    /// The prompt / user message.
    pub prompt: String,
    /// Optional session to resume.
    pub session_id: Option<SessionId>,
    /// Provider to use (e.g. "claude", "openai").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// Model to use within the provider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Agent mode (chat, plan, etc.).
    #[serde(default)]
    pub mode: AgentMode,
    /// Output mode.
    #[serde(default)]
    pub output_mode: OutputMode,
    /// Approval mode.
    #[serde(default)]
    pub approval_mode: ApprovalMode,
    /// Working directory / workspace root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_root: Option<String>,
    /// Maximum risk level to auto-approve without prompting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_auto_approve_risk: Option<RiskLevel>,
}

impl RunRequest {
    /// Create a new run request with required prompt.
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            prompt: prompt.into(),
            session_id: None,
            provider: None,
            model: None,
            mode: AgentMode::Interactive,
            output_mode: OutputMode::Stream,
            approval_mode: ApprovalMode::Policy,
            workspace_root: None,
            max_auto_approve_risk: None,
        }
    }

    /// Set the session ID.
    pub fn with_session(mut self, session_id: SessionId) -> Self {
        self.session_id = Some(session_id);
        self
    }

    /// Set the provider.
    pub fn with_provider(mut self, provider: impl Into<String>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    /// Set the model.
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Set the agent mode.
    pub fn with_mode(mut self, mode: AgentMode) -> Self {
        self.mode = mode;
        self
    }

    /// Set the output mode.
    pub fn with_output_mode(mut self, output_mode: OutputMode) -> Self {
        self.output_mode = output_mode;
        self
    }

    /// Set the approval mode.
    pub fn with_approval_mode(mut self, approval_mode: ApprovalMode) -> Self {
        self.approval_mode = approval_mode;
        self
    }

    /// Set the workspace root.
    pub fn with_workspace_root(mut self, root: impl Into<String>) -> Self {
        self.workspace_root = Some(root.into());
        self
    }

    /// Set max auto-approve risk level.
    pub fn with_max_auto_approve_risk(mut self, risk: RiskLevel) -> Self {
        self.max_auto_approve_risk = Some(risk);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_run_request_new() {
        let req = RunRequest::new("hello world");
        assert_eq!(req.prompt, "hello world");
        assert!(req.session_id.is_none());
        assert!(req.provider.is_none());
    }

    #[test]
    fn test_run_request_builder() {
        let req = RunRequest::new("test prompt")
            .with_provider("claude")
            .with_model("claude-3-opus")
            .with_mode(AgentMode::Plan)
            .with_workspace_root("/tmp");

        assert_eq!(req.prompt, "test prompt");
        assert_eq!(req.provider, Some("claude".to_string()));
        assert_eq!(req.model, Some("claude-3-opus".to_string()));
        assert_eq!(req.mode, AgentMode::Plan);
        assert_eq!(req.workspace_root, Some("/tmp".to_string()));
    }

    #[test]
    fn test_run_request_default_modes() {
        let req = RunRequest::new("hello");
        assert_eq!(req.mode, AgentMode::Interactive);
        assert_eq!(req.output_mode, OutputMode::Stream);
        assert_eq!(req.approval_mode, ApprovalMode::Policy);
    }

    #[test]
    fn test_run_request_serde() {
        let req = RunRequest::new("hello");
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("hello"));
        let parsed: RunRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.prompt, "hello");
    }

    #[test]
    fn test_run_request_with_session() {
        let session = SessionId::new("test-session".to_string());
        let req = RunRequest::new("hello").with_session(session.clone());
        assert_eq!(req.session_id, Some(session));
    }

    #[test]
    fn test_run_request_skips_none_fields() {
        let req = RunRequest::new("hello").with_provider("claude");
        let json = serde_json::to_string(&req).unwrap();
        // model is None so should not appear, provider is Some so should appear
        assert!(!json.contains("\"model\""));
        assert!(json.contains("\"provider\""));
    }
}
