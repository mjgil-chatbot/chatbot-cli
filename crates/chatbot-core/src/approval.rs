//! Approval request contracts shared by policy, TUI, and system surfaces.
//!
//! Provides shared approval request/result types carrying reason, requested action,
//! scope, and operator choice so all surfaces share one model.

use crate::ids::ApprovalRequestId;
use crate::tools::{RiskAssessment, RiskLevel};
use serde::{Deserialize, Serialize};

/// An approval request surfaced to the operator.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRequest {
    /// Unique ID for this approval request.
    pub id: ApprovalRequestId,
    /// Name of the tool being called.
    pub tool_name: String,
    /// Human-readable reason for the approval.
    pub reason: String,
    /// Scope of the approval.
    pub scope: ApprovalScope,
    /// Risk assessment.
    pub risk: RiskAssessment,
    /// Arguments being passed to the tool.
    #[serde(default)]
    pub arguments: serde_json::Value,
    /// Timestamp when the request was created.
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl ApprovalRequest {
    /// Create a new approval request.
    pub fn new(
        tool_name: impl Into<String>,
        reason: impl Into<String>,
        scope: ApprovalScope,
    ) -> Self {
        Self {
            id: ApprovalRequestId::generate(),
            tool_name: tool_name.into(),
            reason: reason.into(),
            scope,
            risk: RiskAssessment::low(),
            arguments: serde_json::json!({}),
            created_at: chrono::Utc::now(),
        }
    }

    /// Set the risk assessment.
    pub fn with_risk(mut self, risk: RiskAssessment) -> Self {
        self.risk = risk;
        self
    }

    /// Set the arguments.
    pub fn with_arguments(mut self, args: serde_json::Value) -> Self {
        self.arguments = args;
        self
    }

    /// Check if this is a high-risk request.
    pub fn is_high_risk(&self) -> bool {
        matches!(self.risk.level, RiskLevel::High | RiskLevel::Critical)
    }
}

/// Scope of an approval request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalScope {
    /// Approve this single execution.
    Single,
    /// Approve all executions in this session.
    Session,
    /// Approve all executions matching the pattern.
    Pattern(String),
    /// Approve for a time period.
    Timed { duration_secs: u64 },
}

impl ApprovalScope {
    /// Check if this scope allows the given tool name.
    pub fn allows(&self, tool_name: &str) -> bool {
        match self {
            ApprovalScope::Single => true,
            ApprovalScope::Session => true,
            ApprovalScope::Pattern(pattern) => glob_match(pattern, tool_name),
            ApprovalScope::Timed { .. } => true,
        }
    }
}

fn glob_match(pattern: &str, name: &str) -> bool {
    // Simple glob matching for tool names
    if pattern == "*" {
        return true;
    }
    if pattern.ends_with('*') {
        return name.starts_with(pattern.strip_suffix('*').unwrap());
    }
    if pattern.starts_with('*') {
        return name.ends_with(pattern.strip_prefix('*').unwrap());
    }
    pattern == name
}

/// An approval decision made by the operator.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalDecision {
    /// ID of the approval request this decision is for.
    pub request_id: ApprovalRequestId,
    /// Whether the request was approved.
    pub approved: bool,
    /// Optional reason for the decision.
    #[serde(default)]
    pub reason: Option<String>,
    /// Timestamp of the decision.
    pub decided_at: chrono::DateTime<chrono::Utc>,
}

impl ApprovalDecision {
    /// Create an approval.
    pub fn allow(request_id: ApprovalRequestId) -> Self {
        Self {
            request_id,
            approved: true,
            reason: None,
            decided_at: chrono::Utc::now(),
        }
    }

    /// Create a denial.
    pub fn deny(request_id: ApprovalRequestId, reason: impl Into<String>) -> Self {
        Self {
            request_id,
            approved: false,
            reason: Some(reason.into()),
            decided_at: chrono::Utc::now(),
        }
    }

    /// Create a decision from an approval request.
    pub fn from_request(request: &ApprovalRequest, approved: bool, reason: Option<String>) -> Self {
        Self {
            request_id: request.id.clone(),
            approved,
            reason,
            decided_at: chrono::Utc::now(),
        }
    }
}

/// Result of processing an approval decision.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalResult {
    /// Request was approved.
    Approved { request_id: ApprovalRequestId },
    /// Request was denied.
    Denied {
        request_id: ApprovalRequestId,
        reason: Option<String>,
    },
    /// Request timed out waiting for a decision.
    Timeout { request_id: ApprovalRequestId },
    /// Request was cancelled.
    Cancelled { request_id: ApprovalRequestId },
}

impl ApprovalResult {
    /// Check if the request was approved.
    pub fn is_approved(&self) -> bool {
        matches!(self, ApprovalResult::Approved { .. })
    }

    /// Get the request ID.
    pub fn request_id(&self) -> &ApprovalRequestId {
        match self {
            ApprovalResult::Approved { request_id } => request_id,
            ApprovalResult::Denied { request_id, .. } => request_id,
            ApprovalResult::Timeout { request_id } => request_id,
            ApprovalResult::Cancelled { request_id } => request_id,
        }
    }
}

/// Audit record for an approval event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalAuditRecord {
    /// Unique ID for this audit entry.
    pub id: String,
    /// Approval request that was processed.
    pub request: ApprovalRequest,
    /// Decision that was made.
    pub decision: Option<ApprovalDecision>,
    /// Result of processing.
    pub result: ApprovalResult,
    /// Duration of the approval in milliseconds.
    #[serde(default)]
    pub duration_ms: Option<u64>,
    /// Timestamp of the audit record.
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

impl ApprovalAuditRecord {
    /// Create a new audit record from a request.
    pub fn new(request: ApprovalRequest, result: ApprovalResult) -> Self {
        Self {
            id: uuid_simple(),
            request,
            decision: None,
            result,
            duration_ms: None,
            timestamp: chrono::Utc::now(),
        }
    }

    /// Set the decision.
    pub fn with_decision(mut self, decision: ApprovalDecision) -> Self {
        self.decision = Some(decision);
        self
    }

    /// Set the duration.
    pub fn with_duration(mut self, ms: u64) -> Self {
        self.duration_ms = Some(ms);
        self
    }
}

fn uuid_simple() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("audit-{:x}", ts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_approval_request_new() {
        let request = ApprovalRequest::new("shell", "Execute shell command", ApprovalScope::Single);
        assert_eq!(request.tool_name, "shell");
        assert_eq!(request.reason, "Execute shell command");
        assert!(matches!(request.scope, ApprovalScope::Single));
    }

    #[test]
    fn test_approval_request_high_risk() {
        let request = ApprovalRequest::new("shell", "destructive", ApprovalScope::Single)
            .with_risk(RiskAssessment::high("Deletes files"));
        assert!(request.is_high_risk());
    }

    #[test]
    fn test_approval_scope_allows() {
        assert!(ApprovalScope::Single.allows("any_tool"));
        assert!(ApprovalScope::Session.allows("any_tool"));
        assert!(ApprovalScope::Pattern("*".to_string()).allows("any_tool"));
        assert!(ApprovalScope::Pattern("shell*".to_string()).allows("shell_exec"));
        assert!(!ApprovalScope::Pattern("shell*".to_string()).allows("file_read"));
    }

    #[test]
    fn test_approval_decision_allow() {
        let decision = ApprovalDecision::allow(ApprovalRequestId::new("test-123".to_string()));
        assert!(decision.approved);
        assert!(decision.reason.is_none());
    }

    #[test]
    fn test_approval_decision_deny() {
        let decision = ApprovalDecision::deny(
            ApprovalRequestId::new("test-123".to_string()),
            "Too dangerous",
        );
        assert!(!decision.approved);
        assert_eq!(decision.reason, Some("Too dangerous".to_string()));
    }

    #[test]
    fn test_approval_result_is_approved() {
        let approved = ApprovalResult::Approved {
            request_id: ApprovalRequestId::new("test".to_string()),
        };
        let denied = ApprovalResult::Denied {
            request_id: ApprovalRequestId::new("test".to_string()),
            reason: None,
        };

        assert!(approved.is_approved());
        assert!(!denied.is_approved());
    }

    #[test]
    fn test_approval_result_request_id() {
        let result = ApprovalResult::Timeout {
            request_id: ApprovalRequestId::new("timeout-123".to_string()),
        };
        assert_eq!(result.request_id().as_str(), "timeout-123");
    }

    #[test]
    fn test_approval_audit_record() {
        let request = ApprovalRequest::new("shell", "test", ApprovalScope::Single);
        let request_id = request.id.clone();
        let result = ApprovalResult::Approved {
            request_id: request_id.clone(),
        };
        let audit = ApprovalAuditRecord::new(request, result)
            .with_decision(ApprovalDecision::allow(request_id));

        assert!(audit.decision.is_some());
        assert!(audit.duration_ms.is_none());
    }

    #[test]
    fn test_glob_match() {
        assert!(glob_match("*", "anything"));
        assert!(glob_match("shell*", "shell_exec"));
        assert!(glob_match("*_read", "file_read"));
        assert!(!glob_match("shell*", "file_shell"));
    }

    #[test]
    fn test_approval_request_with_arguments() {
        let args = serde_json::json!({"command": "rm -rf", "path": "/tmp"});
        let request = ApprovalRequest::new("shell", "delete files", ApprovalScope::Single)
            .with_arguments(args.clone());

        assert_eq!(request.arguments, args);
    }
}
