//! Run-level enums with stable serde tags for machine-readable output.

use serde::{Deserialize, Serialize};

/// Message role in a conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    User,
    Assistant,
    System,
    Tool,
}

impl MessageRole {
    /// Parse from string case-insensitively.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "user" => Some(MessageRole::User),
            "assistant" | "bot" => Some(MessageRole::Assistant),
            "system" => Some(MessageRole::System),
            "tool" | "function" => Some(MessageRole::Tool),
            _ => None,
        }
    }
}

impl std::fmt::Display for MessageRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MessageRole::User => write!(f, "user"),
            MessageRole::Assistant => write!(f, "assistant"),
            MessageRole::System => write!(f, "system"),
            MessageRole::Tool => write!(f, "tool"),
        }
    }
}

/// Why the model stopped generating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// Model stopped due to end of turn.
    EndTurn,
    /// Model stopped due to max tokens.
    MaxTokens,
    /// Model stopped due to stop sequence.
    StopSequence,
    /// Model stopped due to content limit.
    ContentLimit,
    /// Model stopped due to model error.
    ModelError,
}

impl StopReason {
    /// Parse from string case-insensitively.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "end_turn" => Some(StopReason::EndTurn),
            "max_tokens" => Some(StopReason::MaxTokens),
            "stop_sequence" => Some(StopReason::StopSequence),
            "content_limit" => Some(StopReason::ContentLimit),
            "model_error" => Some(StopReason::ModelError),
            _ => None,
        }
    }
}

impl std::fmt::Display for StopReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StopReason::EndTurn => write!(f, "end_turn"),
            StopReason::MaxTokens => write!(f, "max_tokens"),
            StopReason::StopSequence => write!(f, "stop_sequence"),
            StopReason::ContentLimit => write!(f, "content_limit"),
            StopReason::ModelError => write!(f, "model_error"),
        }
    }
}

/// Approval mode for tool execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum ApprovalMode {
    /// Never ask, always allow.
    AutoAllow,
    /// Always ask for confirmation.
    #[default]
    Ask,
    /// Ask once per session.
    AskOnce,
    /// Use policy engine to decide.
    Policy,
}

impl ApprovalMode {
    /// Parse from string case-insensitively.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "auto_allow" | "auto" => Some(ApprovalMode::AutoAllow),
            "ask" | "always" => Some(ApprovalMode::Ask),
            "ask_once" | "once" => Some(ApprovalMode::AskOnce),
            "policy" => Some(ApprovalMode::Policy),
            _ => None,
        }
    }

    /// Get the default approval mode.
    pub fn default_mode() -> Self {
        ApprovalMode::Ask
    }
}

impl std::fmt::Display for ApprovalMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApprovalMode::AutoAllow => write!(f, "auto_allow"),
            ApprovalMode::Ask => write!(f, "ask"),
            ApprovalMode::AskOnce => write!(f, "ask_once"),
            ApprovalMode::Policy => write!(f, "policy"),
        }
    }
}

/// Output mode for run results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum OutputMode {
    /// Stream text output to stdout.
    #[default]
    Stream,
    /// Output JSONL events to stdout.
    Jsonl,
    /// Silent mode, no output.
    Silent,
}

impl OutputMode {
    /// Parse from string case-insensitively.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "stream" | "text" => Some(OutputMode::Stream),
            "jsonl" | "json" | "json-lines" => Some(OutputMode::Jsonl),
            "silent" | "quiet" | "none" => Some(OutputMode::Silent),
            _ => None,
        }
    }

    /// Get the default output mode.
    pub fn default_mode() -> Self {
        OutputMode::Stream
    }
}

impl std::fmt::Display for OutputMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutputMode::Stream => write!(f, "stream"),
            OutputMode::Jsonl => write!(f, "jsonl"),
            OutputMode::Silent => write!(f, "silent"),
        }
    }
}

/// Permission profile for tool access.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum PermissionProfile {
    /// Read-only access, no writes.
    #[default]
    ReadOnly,
    /// Write to workspace files only.
    WorkspaceWrite,
    /// Full access, dangerous.
    DangerFullAccess,
}

impl PermissionProfile {
    /// Parse from string case-insensitively.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "read_only" | "readonly" | "read" => Some(PermissionProfile::ReadOnly),
            "workspace_write" | "workspace" | "write" => Some(PermissionProfile::WorkspaceWrite),
            "danger_full_access" | "full" | "dangerous" | "danger" => {
                Some(PermissionProfile::DangerFullAccess)
            }
            _ => None,
        }
    }

    /// Get the default permission profile.
    pub fn default_profile() -> Self {
        PermissionProfile::WorkspaceWrite
    }

    /// Check if this profile allows shell execution.
    pub fn allows_shell(&self) -> bool {
        matches!(self, PermissionProfile::DangerFullAccess)
    }

    /// Check if this profile allows file writes.
    pub fn allows_write(&self) -> bool {
        !matches!(self, PermissionProfile::ReadOnly)
    }
}

impl std::fmt::Display for PermissionProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PermissionProfile::ReadOnly => write!(f, "read_only"),
            PermissionProfile::WorkspaceWrite => write!(f, "workspace_write"),
            PermissionProfile::DangerFullAccess => write!(f, "danger_full_access"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_message_role_parse() {
        assert_eq!(MessageRole::parse("user"), Some(MessageRole::User));
        assert_eq!(
            MessageRole::parse("assistant"),
            Some(MessageRole::Assistant)
        );
        assert_eq!(
            MessageRole::parse("ASSISTANT"),
            Some(MessageRole::Assistant)
        );
        assert_eq!(MessageRole::parse("tool"), Some(MessageRole::Tool));
        assert_eq!(MessageRole::parse("unknown"), None);
    }

    #[test]
    fn test_message_role_display() {
        assert_eq!(format!("{}", MessageRole::User), "user");
        assert_eq!(format!("{}", MessageRole::Tool), "tool");
    }

    #[test]
    fn test_message_role_serde() {
        let json = serde_json::to_string(&MessageRole::Assistant).unwrap();
        assert_eq!(json, "\"assistant\"");
        let parsed: MessageRole = serde_json::from_str("\"user\"").unwrap();
        assert_eq!(parsed, MessageRole::User);
    }

    #[test]
    fn test_stop_reason_parse() {
        assert_eq!(StopReason::parse("end_turn"), Some(StopReason::EndTurn));
        assert_eq!(StopReason::parse("max_tokens"), Some(StopReason::MaxTokens));
        assert_eq!(StopReason::parse("unknown"), None);
    }

    #[test]
    fn test_stop_reason_display() {
        assert_eq!(format!("{}", StopReason::EndTurn), "end_turn");
    }

    #[test]
    fn test_approval_mode_parse() {
        assert_eq!(
            ApprovalMode::parse("auto_allow"),
            Some(ApprovalMode::AutoAllow)
        );
        assert_eq!(ApprovalMode::parse("ask"), Some(ApprovalMode::Ask));
        assert_eq!(ApprovalMode::parse("ask_once"), Some(ApprovalMode::AskOnce));
        assert_eq!(ApprovalMode::parse("policy"), Some(ApprovalMode::Policy));
        assert_eq!(ApprovalMode::parse("unknown"), None);
    }

    #[test]
    fn test_approval_mode_default() {
        assert_eq!(ApprovalMode::default_mode(), ApprovalMode::Ask);
    }

    #[test]
    fn test_output_mode_parse() {
        assert_eq!(OutputMode::parse("stream"), Some(OutputMode::Stream));
        assert_eq!(OutputMode::parse("jsonl"), Some(OutputMode::Jsonl));
        assert_eq!(OutputMode::parse("silent"), Some(OutputMode::Silent));
        assert_eq!(OutputMode::parse("unknown"), None);
    }

    #[test]
    fn test_output_mode_default() {
        assert_eq!(OutputMode::default_mode(), OutputMode::Stream);
    }

    #[test]
    fn test_permission_profile_parse() {
        assert_eq!(
            PermissionProfile::parse("read_only"),
            Some(PermissionProfile::ReadOnly)
        );
        assert_eq!(
            PermissionProfile::parse("workspace_write"),
            Some(PermissionProfile::WorkspaceWrite)
        );
        assert_eq!(
            PermissionProfile::parse("danger_full_access"),
            Some(PermissionProfile::DangerFullAccess)
        );
        assert_eq!(PermissionProfile::parse("unknown"), None);
    }

    #[test]
    fn test_permission_profile_default() {
        assert_eq!(
            PermissionProfile::default_profile(),
            PermissionProfile::WorkspaceWrite
        );
    }

    #[test]
    fn test_permission_profile_allows() {
        assert!(!PermissionProfile::ReadOnly.allows_shell());
        assert!(PermissionProfile::DangerFullAccess.allows_shell());

        assert!(!PermissionProfile::ReadOnly.allows_write());
        assert!(PermissionProfile::WorkspaceWrite.allows_write());
        assert!(PermissionProfile::DangerFullAccess.allows_write());
    }

    #[test]
    fn test_all_enums_serde_roundtrip() {
        let roles = [
            MessageRole::User,
            MessageRole::Assistant,
            MessageRole::System,
            MessageRole::Tool,
        ];
        for role in roles {
            let json = serde_json::to_string(&role).unwrap();
            let parsed: MessageRole = serde_json::from_str(&json).unwrap();
            assert_eq!(role, parsed);
        }

        let reasons = [StopReason::EndTurn, StopReason::MaxTokens];
        for reason in reasons {
            let json = serde_json::to_string(&reason).unwrap();
            let parsed: StopReason = serde_json::from_str(&json).unwrap();
            assert_eq!(reason, parsed);
        }
    }
}
