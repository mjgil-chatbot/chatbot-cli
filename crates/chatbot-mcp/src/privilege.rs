//! Tool privilege escalation for MCP protocol.
//!
//! Provides privilege level tracking, elevation request flow,
//! guardian integration, and audit trail for escalated tool calls.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Privilege levels for tool execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PrivilegeLevel {
    /// Standard user privilege.
    #[default]
    Standard,
    /// Elevated privilege for sensitive operations.
    Elevated,
    /// Admin privilege for system-level operations.
    Admin,
}

impl std::fmt::Display for PrivilegeLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PrivilegeLevel::Standard => write!(f, "standard"),
            PrivilegeLevel::Elevated => write!(f, "elevated"),
            PrivilegeLevel::Admin => write!(f, "admin"),
        }
    }
}

/// A tool call with privilege information.
#[derive(Debug, Clone)]
pub struct PrivilegedToolCall {
    /// Tool name.
    pub tool_name: String,
    /// Tool arguments.
    pub arguments: serde_json::Value,
    /// Required privilege level.
    pub required_level: PrivilegeLevel,
    /// Current privilege level.
    pub current_level: PrivilegeLevel,
    /// Whether escalation is needed.
    pub needs_escalation: bool,
    /// Escalation reason if needed.
    pub escalation_reason: Option<String>,
}

/// An elevation request.
#[derive(Debug, Clone)]
pub struct ElevationRequest {
    /// Request ID.
    pub id: String,
    /// Tool call being escalated.
    pub tool_call: PrivilegedToolCall,
    /// Request timestamp.
    pub requested_at: DateTime<Utc>,
    /// Requestor identifier.
    pub requestor: String,
    /// Justification for elevation.
    pub justification: Option<String>,
    /// Status of the request.
    pub status: ElevationStatus,
    /// Resolution timestamp.
    pub resolved_at: Option<DateTime<Utc>>,
}

/// Elevation request status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevationStatus {
    /// Request is pending.
    Pending,
    /// Request was approved.
    Approved,
    /// Request was denied.
    Denied,
    /// Request expired.
    Expired,
}

impl std::fmt::Display for ElevationStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ElevationStatus::Pending => write!(f, "pending"),
            ElevationStatus::Approved => write!(f, "approved"),
            ElevationStatus::Denied => write!(f, "denied"),
            ElevationStatus::Expired => write!(f, "expired"),
        }
    }
}

/// Audit trail entry for escalated calls.
#[derive(Debug, Clone)]
pub struct EscalationAuditEntry {
    /// Entry ID.
    pub id: String,
    /// Tool name.
    pub tool_name: String,
    /// Requestor.
    pub requestor: String,
    /// Granted privilege level.
    pub granted_level: PrivilegeLevel,
    /// Timestamp.
    pub timestamp: DateTime<Utc>,
    /// Whether escalation was approved.
    pub approved: bool,
    /// Denial reason if denied.
    pub denial_reason: Option<String>,
    /// Session ID.
    pub session_id: Option<String>,
}

impl EscalationAuditEntry {
    /// Create a new audit entry.
    pub fn new(
        id: String,
        tool_name: String,
        requestor: String,
        granted_level: PrivilegeLevel,
        approved: bool,
    ) -> Self {
        Self {
            id,
            tool_name,
            requestor,
            granted_level,
            timestamp: Utc::now(),
            approved,
            denial_reason: None,
            session_id: None,
        }
    }

    /// Mark as denied.
    pub fn with_denial_reason(mut self, reason: String) -> Self {
        self.denial_reason = Some(reason);
        self
    }

    /// Add session ID.
    pub fn with_session(mut self, session_id: String) -> Self {
        self.session_id = Some(session_id);
        self
    }
}

/// Tool privilege escalation handler.
#[derive(Debug)]
pub struct EscalationHandler {
    /// Current privilege level.
    current_level: PrivilegeLevel,
    /// Pending escalation requests.
    pending_requests: HashMap<String, ElevationRequest>,
    /// Audit trail.
    audit_trail: Vec<EscalationAuditEntry>,
    /// Privilege escalation timeout.
    escalation_timeout: chrono::Duration,
    /// Maximum audit entries to keep.
    max_audit_entries: usize,
}

impl EscalationHandler {
    /// Create a new escalation handler.
    pub fn new() -> Self {
        Self {
            current_level: PrivilegeLevel::Standard,
            pending_requests: HashMap::new(),
            audit_trail: Vec::new(),
            escalation_timeout: chrono::Duration::minutes(5),
            max_audit_entries: 1000,
        }
    }

    /// Create with custom timeout.
    pub fn with_timeout(mut self, timeout: chrono::Duration) -> Self {
        self.escalation_timeout = timeout;
        self
    }

    /// Get current privilege level.
    pub fn current_level(&self) -> PrivilegeLevel {
        self.current_level
    }

    /// Set current privilege level.
    pub fn set_level(&mut self, level: PrivilegeLevel) {
        self.current_level = level;
    }

    /// Check if a tool call needs escalation.
    pub fn check_escalation(
        &self,
        tool_name: &str,
        required_level: PrivilegeLevel,
    ) -> Option<EscalationRequest> {
        if required_level > self.current_level {
            Some(EscalationRequest {
                tool_name: tool_name.to_string(),
                required_level,
                current_level: self.current_level,
            })
        } else {
            None
        }
    }

    /// Create an elevation request.
    pub fn create_elevation_request(
        &mut self,
        tool_call: PrivilegedToolCall,
        requestor: &str,
        justification: Option<String>,
    ) -> Result<ElevationRequest, EscalationError> {
        if tool_call.current_level >= tool_call.required_level {
            return Err(EscalationError::NoEscalationNeeded);
        }

        let request_id = format!("esc-{}", uuid_simple());

        let request = ElevationRequest {
            id: request_id.clone(),
            tool_call,
            requested_at: Utc::now(),
            requestor: requestor.to_string(),
            justification,
            status: ElevationStatus::Pending,
            resolved_at: None,
        };

        self.pending_requests.insert(request_id, request.clone());
        Ok(request)
    }

    /// Approve an elevation request.
    pub fn approve(&mut self, request_id: &str) -> Result<PrivilegeLevel, EscalationError> {
        // First get the data we need to extract
        let (tool_name, requestor, required_level) = {
            let request = self
                .pending_requests
                .get_mut(request_id)
                .ok_or_else(|| EscalationError::RequestNotFound(request_id.to_string()))?;

            if request.status != ElevationStatus::Pending {
                return Err(EscalationError::InvalidStatus);
            }

            let tool_name = request.tool_call.tool_name.clone();
            let requestor = request.requestor.clone();
            let required_level = request.tool_call.required_level;

            request.status = ElevationStatus::Approved;
            request.resolved_at = Some(Utc::now());

            (tool_name, requestor, required_level)
        };

        // Record audit entry (now we don't hold the borrow)
        let audit = EscalationAuditEntry::new(
            format!("audit-{}", request_id),
            tool_name,
            requestor,
            required_level,
            true,
        );

        self.add_audit_entry(audit);

        Ok(required_level)
    }

    /// Deny an elevation request.
    pub fn deny(&mut self, request_id: &str, reason: String) -> Result<(), EscalationError> {
        // First get the data we need to extract
        let (tool_name, requestor) = {
            let request = self
                .pending_requests
                .get_mut(request_id)
                .ok_or_else(|| EscalationError::RequestNotFound(request_id.to_string()))?;

            if request.status != ElevationStatus::Pending {
                return Err(EscalationError::InvalidStatus);
            }

            let tool_name = request.tool_call.tool_name.clone();
            let requestor = request.requestor.clone();

            request.status = ElevationStatus::Denied;
            request.resolved_at = Some(Utc::now());

            (tool_name, requestor)
        };

        // Record audit entry
        let audit = EscalationAuditEntry::new(
            format!("audit-{}", request_id),
            tool_name,
            requestor,
            PrivilegeLevel::Standard,
            false,
        )
        .with_denial_reason(reason);

        self.add_audit_entry(audit);

        Ok(())
    }

    /// Get a pending request.
    pub fn get_pending(&self, request_id: &str) -> Option<&ElevationRequest> {
        self.pending_requests.get(request_id)
    }

    /// List all pending requests.
    pub fn list_pending(&self) -> Vec<&ElevationRequest> {
        self.pending_requests
            .values()
            .filter(|r| r.status == ElevationStatus::Pending)
            .collect()
    }

    /// Add an audit entry.
    fn add_audit_entry(&mut self, entry: EscalationAuditEntry) {
        self.audit_trail.push(entry);
        while self.audit_trail.len() > self.max_audit_entries {
            self.audit_trail.remove(0);
        }
    }

    /// Get audit trail.
    pub fn audit_trail(&self) -> &[EscalationAuditEntry] {
        &self.audit_trail
    }

    /// Clean up expired requests.
    pub fn cleanup_expired(&mut self) -> Vec<ElevationRequest> {
        let now = Utc::now();
        let timeout = self.escalation_timeout;

        let expired: Vec<String> = self
            .pending_requests
            .iter()
            .filter(|(_, r)| {
                r.status == ElevationStatus::Pending
                    && now.signed_duration_since(r.requested_at) > timeout
            })
            .map(|(id, _)| id.clone())
            .collect();

        let mut removed = Vec::new();
        for id in expired {
            if let Some(mut request) = self.pending_requests.remove(&id) {
                request.status = ElevationStatus::Expired;
                request.resolved_at = Some(Utc::now());
                removed.push(request);
            }
        }

        removed
    }
}

impl Default for EscalationHandler {
    fn default() -> Self {
        Self::new()
    }
}

/// A request for escalation (returned when escalation is needed).
#[derive(Debug, Clone)]
pub struct EscalationRequest {
    /// Tool name.
    pub tool_name: String,
    /// Required privilege level.
    pub required_level: PrivilegeLevel,
    /// Current privilege level.
    pub current_level: PrivilegeLevel,
}

/// Escalation errors.
#[derive(Debug, Clone)]
pub enum EscalationError {
    /// No escalation needed.
    NoEscalationNeeded,
    /// Request not found.
    RequestNotFound(String),
    /// Invalid status.
    InvalidStatus,
    /// Timeout waiting for approval.
    Timeout,
}

impl std::fmt::Display for EscalationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EscalationError::NoEscalationNeeded => write!(f, "No escalation needed"),
            EscalationError::RequestNotFound(id) => write!(f, "Request not found: {}", id),
            EscalationError::InvalidStatus => write!(f, "Invalid request status"),
            EscalationError::Timeout => write!(f, "Escalation request timed out"),
        }
    }
}

impl std::error::Error for EscalationError {}

/// Simple UUID generation for this module.
fn uuid_simple() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{:x}", now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_privilege_level_order() {
        assert!(PrivilegeLevel::Admin > PrivilegeLevel::Elevated);
        assert!(PrivilegeLevel::Elevated > PrivilegeLevel::Standard);
        assert_eq!(PrivilegeLevel::default(), PrivilegeLevel::Standard);
    }

    #[test]
    fn test_privilege_level_display() {
        assert_eq!(format!("{}", PrivilegeLevel::Standard), "standard");
        assert_eq!(format!("{}", PrivilegeLevel::Elevated), "elevated");
        assert_eq!(format!("{}", PrivilegeLevel::Admin), "admin");
    }

    #[test]
    fn test_privileged_tool_call_new() {
        let call = PrivilegedToolCall {
            tool_name: "delete_file".to_string(),
            arguments: serde_json::json!({"path": "/important"}),
            required_level: PrivilegeLevel::Admin,
            current_level: PrivilegeLevel::Standard,
            needs_escalation: true,
            escalation_reason: Some("Deleting important file".to_string()),
        };

        assert!(call.needs_escalation);
        assert_eq!(call.tool_name, "delete_file");
    }

    #[test]
    fn test_elevation_request_pending() {
        let call = PrivilegedToolCall {
            tool_name: "shell".to_string(),
            arguments: serde_json::json!({"cmd": "ls"}),
            required_level: PrivilegeLevel::Elevated,
            current_level: PrivilegeLevel::Standard,
            needs_escalation: true,
            escalation_reason: None,
        };

        let request = ElevationRequest {
            id: "esc-1".to_string(),
            tool_call: call,
            requested_at: Utc::now(),
            requestor: "user@example.com".to_string(),
            justification: Some("Need to list directory".to_string()),
            status: ElevationStatus::Pending,
            resolved_at: None,
        };

        assert_eq!(request.status, ElevationStatus::Pending);
        assert!(request.resolved_at.is_none());
    }

    #[test]
    fn test_escalation_handler_new() {
        let handler = EscalationHandler::new();
        assert_eq!(handler.current_level(), PrivilegeLevel::Standard);
    }

    #[test]
    fn test_escalation_handler_check_escalation_needed() {
        let handler = EscalationHandler::new();
        let request = handler.check_escalation("delete_all", PrivilegeLevel::Admin);
        assert!(request.is_some());
        let req = request.unwrap();
        assert_eq!(req.required_level, PrivilegeLevel::Admin);
    }

    #[test]
    fn test_escalation_handler_check_no_escalation() {
        let handler = EscalationHandler::new();
        let request = handler.check_escalation("read_file", PrivilegeLevel::Standard);
        assert!(request.is_none());
    }

    #[test]
    fn test_escalation_handler_create_request() {
        let mut handler = EscalationHandler::new();
        let call = PrivilegedToolCall {
            tool_name: "format".to_string(),
            arguments: serde_json::json!({}),
            required_level: PrivilegeLevel::Admin,
            current_level: PrivilegeLevel::Standard,
            needs_escalation: true,
            escalation_reason: None,
        };

        let result = handler.create_elevation_request(call, "user@example.com", None);
        assert!(result.is_ok());

        let request = result.unwrap();
        assert_eq!(request.status, ElevationStatus::Pending);
    }

    #[test]
    fn test_escalation_handler_approve() {
        let mut handler = EscalationHandler::new();
        let call = PrivilegedToolCall {
            tool_name: "reboot".to_string(),
            arguments: serde_json::json!({}),
            required_level: PrivilegeLevel::Admin,
            current_level: PrivilegeLevel::Standard,
            needs_escalation: true,
            escalation_reason: None,
        };

        let request = handler
            .create_elevation_request(call, "admin@example.com", None)
            .unwrap();
        let approved_level = handler.approve(&request.id);
        assert!(approved_level.is_ok());
        assert_eq!(approved_level.unwrap(), PrivilegeLevel::Admin);

        // Check audit trail
        assert_eq!(handler.audit_trail().len(), 1);
        assert!(handler.audit_trail()[0].approved);
    }

    #[test]
    fn test_escalation_handler_deny() {
        let mut handler = EscalationHandler::new();
        let call = PrivilegedToolCall {
            tool_name: "delete_all".to_string(),
            arguments: serde_json::json!({}),
            required_level: PrivilegeLevel::Admin,
            current_level: PrivilegeLevel::Standard,
            needs_escalation: true,
            escalation_reason: None,
        };

        let request = handler
            .create_elevation_request(call, "suspicious@example.com", None)
            .unwrap();
        let result = handler.deny(&request.id, "Security policy violation".to_string());
        assert!(result.is_ok());

        // Check audit trail
        let audit = &handler.audit_trail()[0];
        assert!(!audit.approved);
        assert_eq!(
            audit.denial_reason,
            Some("Security policy violation".to_string())
        );
    }

    #[test]
    fn test_escalation_handler_list_pending() {
        let mut handler = EscalationHandler::new();

        // Create two requests
        let call1 = PrivilegedToolCall {
            tool_name: "tool1".to_string(),
            arguments: serde_json::json!({}),
            required_level: PrivilegeLevel::Admin,
            current_level: PrivilegeLevel::Standard,
            needs_escalation: true,
            escalation_reason: None,
        };
        handler
            .create_elevation_request(call1, "user1", None)
            .unwrap();

        let call2 = PrivilegedToolCall {
            tool_name: "tool2".to_string(),
            arguments: serde_json::json!({}),
            required_level: PrivilegeLevel::Elevated,
            current_level: PrivilegeLevel::Standard,
            needs_escalation: true,
            escalation_reason: None,
        };
        handler
            .create_elevation_request(call2, "user2", None)
            .unwrap();

        let pending = handler.list_pending();
        assert_eq!(pending.len(), 2);
    }

    #[test]
    fn test_escalation_error_display() {
        let err = EscalationError::NoEscalationNeeded;
        assert!(err.to_string().contains("No escalation needed"));

        let err2 = EscalationError::RequestNotFound("esc-123".to_string());
        assert!(err2.to_string().contains("esc-123"));

        let err3 = EscalationError::Timeout;
        assert!(err3.to_string().contains("timed out"));
    }

    #[test]
    fn test_audit_entry_new() {
        let audit = EscalationAuditEntry::new(
            "audit-1".to_string(),
            "delete".to_string(),
            "user@example.com".to_string(),
            PrivilegeLevel::Admin,
            true,
        );

        assert!(audit.approved);
        assert!(audit.denial_reason.is_none());
    }

    #[test]
    fn test_audit_entry_with_denial() {
        let audit = EscalationAuditEntry::new(
            "audit-1".to_string(),
            "delete".to_string(),
            "user@example.com".to_string(),
            PrivilegeLevel::Standard,
            false,
        )
        .with_denial_reason("Not authorized".to_string());

        assert!(!audit.approved);
        assert_eq!(audit.denial_reason, Some("Not authorized".to_string()));
    }

    #[test]
    fn test_elevation_status_display() {
        assert_eq!(format!("{}", ElevationStatus::Pending), "pending");
        assert_eq!(format!("{}", ElevationStatus::Approved), "approved");
        assert_eq!(format!("{}", ElevationStatus::Denied), "denied");
        assert_eq!(format!("{}", ElevationStatus::Expired), "expired");
    }
}
