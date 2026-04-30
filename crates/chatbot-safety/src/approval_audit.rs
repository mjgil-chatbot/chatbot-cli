//! Approval audit record for tracking approval decisions.
//!
//! This module provides the ApprovalAuditRecord struct and audit emission
//! integration with the GuardianPipeline.

use crate::approval_engine::{ApprovalDecision, RiskClass};
use crate::audit_trail::{AuditEvent, AuditEventType, AuditTrail};
use crate::guardian::GuardianDecision;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

/// Represents a complete audit record for an approval decision.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalAuditRecord {
    pub session_id: String,
    pub tool_name: String,
    pub args: Vec<String>,
    pub affected_paths: Vec<String>,
    pub risk_class: RiskClass,
    pub guardian_decision: GuardianDecision,
    pub approval_decision: ApprovalDecision,
    pub reviewed_by: String,
    pub reason: String,
    pub timestamp: u64,
    pub request_id: String,
}

impl ApprovalAuditRecord {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        session_id: impl Into<String>,
        tool_name: impl Into<String>,
        args: Vec<String>,
        affected_paths: Vec<String>,
        risk_class: RiskClass,
        guardian_decision: GuardianDecision,
        approval_decision: ApprovalDecision,
        reviewed_by: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            session_id: session_id.into(),
            tool_name: tool_name.into(),
            args,
            affected_paths,
            risk_class,
            guardian_decision,
            approval_decision,
            reviewed_by: reviewed_by.into(),
            reason: reason.into(),
            timestamp: current_timestamp(),
            request_id: uuid::Uuid::new_v4().to_string(),
        }
    }

    /// Convert to an audit event.
    pub fn to_audit_event(&self) -> AuditEvent {
        use std::collections::HashMap;

        let mut details = HashMap::new();

        details.insert("tool_name".to_string(), serde_json::json!(self.tool_name));
        details.insert("args".to_string(), serde_json::json!(self.args));
        details.insert(
            "affected_paths".to_string(),
            serde_json::json!(self.affected_paths),
        );
        details.insert(
            "risk_class".to_string(),
            serde_json::json!(format!("{:?}", self.risk_class)),
        );
        details.insert(
            "guardian_decision".to_string(),
            serde_json::json!(format!("{:?}", self.guardian_decision)),
        );
        details.insert(
            "approval_decision".to_string(),
            serde_json::json!(format!("{:?}", self.approval_decision)),
        );
        details.insert(
            "reviewed_by".to_string(),
            serde_json::json!(self.reviewed_by),
        );
        details.insert("reason".to_string(), serde_json::json!(self.reason));
        details.insert("request_id".to_string(), serde_json::json!(self.request_id));

        AuditEvent {
            timestamp: self.timestamp,
            event_type: match self.approval_decision {
                ApprovalDecision::Allow
                | ApprovalDecision::Always
                | ApprovalDecision::AlwaysAllow => AuditEventType::ApprovalGranted,
                ApprovalDecision::Deny | ApprovalDecision::AlwaysDeny => {
                    AuditEventType::ApprovalDenied
                }
                ApprovalDecision::Pending => AuditEventType::ApprovalRequested,
            },
            session_id: self.session_id.clone(),
            details,
        }
    }
}

/// Audit emitter for guardian pipeline decisions.
pub struct ApprovalAuditEmitter {
    audit_trail: Option<Arc<AuditTrail>>,
}

impl ApprovalAuditEmitter {
    /// Create a new audit emitter.
    pub fn new() -> Self {
        Self { audit_trail: None }
    }

    /// Create with an existing audit trail.
    pub fn with_audit_trail(mut self, trail: Arc<AuditTrail>) -> Self {
        self.audit_trail = Some(trail);
        self
    }

    /// Create with a log path.
    pub fn with_log_path(mut self, path: PathBuf) -> Self {
        self.audit_trail = Some(Arc::new(AuditTrail::new(path)));
        self
    }

    /// Emit an approval audit record.
    pub fn emit(&self, record: &ApprovalAuditRecord) -> Result<(), AuditError> {
        if let Some(ref trail) = self.audit_trail {
            trail
                .log_event(record.to_audit_event())
                .map_err(|e| AuditError::EmitFailed(e.to_string()))?;
            // Flush immediately to ensure the event is persisted
            trail
                .flush()
                .map_err(|e| AuditError::EmitFailed(e.to_string()))?;
            Ok(())
        } else {
            Err(AuditError::NoAuditTrail)
        }
    }

    /// Emit multiple approval audit records.
    pub fn emit_batch(&self, records: &[ApprovalAuditRecord]) -> Result<(), AuditError> {
        if let Some(ref trail) = self.audit_trail {
            for record in records {
                trail
                    .log_event(record.to_audit_event())
                    .map_err(|e| AuditError::EmitFailed(e.to_string()))?;
            }
            // Flush all records at once
            trail
                .flush()
                .map_err(|e| AuditError::EmitFailed(e.to_string()))?;
            Ok(())
        } else {
            Err(AuditError::NoAuditTrail)
        }
    }

    /// Query audit records by session ID.
    pub fn query_by_session(
        &self,
        session_id: &str,
    ) -> Result<Vec<ApprovalAuditRecord>, AuditError> {
        if let Some(ref trail) = self.audit_trail {
            let events = trail
                .get_events(Some(session_id))
                .map_err(|e| AuditError::QueryFailed(e.to_string()))?;

            Ok(events
                .into_iter()
                .filter_map(|e| self.event_to_audit_record(&e))
                .collect())
        } else {
            Err(AuditError::NoAuditTrail)
        }
    }

    /// Query audit records by tool name within a session.
    pub fn query_by_tool(
        &self,
        session_id: &str,
        tool_name: &str,
    ) -> Result<Vec<ApprovalAuditRecord>, AuditError> {
        let records = self.query_by_session(session_id)?;
        let filtered: Vec<_> = records
            .into_iter()
            .filter(|r| r.tool_name == tool_name)
            .collect();
        Ok(filtered)
    }

    /// Query audit records by decision within a session.
    pub fn query_by_decision(
        &self,
        session_id: &str,
        decision: &ApprovalDecision,
    ) -> Result<Vec<ApprovalAuditRecord>, AuditError> {
        let records = self.query_by_session(session_id)?;
        let filtered: Vec<_> = records
            .into_iter()
            .filter(|r| r.approval_decision == *decision)
            .collect();
        Ok(filtered)
    }

    fn event_to_audit_record(&self, event: &AuditEvent) -> Option<ApprovalAuditRecord> {
        let tool_name = event.details.get("tool_name")?.as_str()?.to_string();
        let args = event
            .details
            .get("args")?
            .as_array()?
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect();
        let affected_paths = event
            .details
            .get("affected_paths")?
            .as_array()?
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect();
        let risk_class_str = event.details.get("risk_class")?.as_str()?;
        let risk_class = match risk_class_str {
            "Low" => RiskClass::Low,
            "Medium" => RiskClass::Medium,
            "High" => RiskClass::High,
            "Critical" => RiskClass::Critical,
            _ => return None,
        };
        let guardian_decision_str = event.details.get("guardian_decision")?.as_str()?;
        let guardian_decision = match guardian_decision_str {
            "Allow" => GuardianDecision::Allow,
            "Deny" => GuardianDecision::Deny,
            "RequireUser" => GuardianDecision::RequireUser,
            _ => return None,
        };
        let approval_decision_str = event.details.get("approval_decision")?.as_str()?;
        let approval_decision = match approval_decision_str {
            "Allow" => ApprovalDecision::Allow,
            "Deny" => ApprovalDecision::Deny,
            "Pending" => ApprovalDecision::Pending,
            "Always" => ApprovalDecision::Always,
            "AlwaysAllow" => ApprovalDecision::AlwaysAllow,
            "AlwaysDeny" => ApprovalDecision::AlwaysDeny,
            _ => return None,
        };
        let reviewed_by = event.details.get("reviewed_by")?.as_str()?.to_string();
        let reason = event.details.get("reason")?.as_str()?.to_string();
        let request_id = event.details.get("request_id")?.as_str()?.to_string();

        Some(ApprovalAuditRecord {
            session_id: event.session_id.clone(),
            tool_name,
            args,
            affected_paths,
            risk_class,
            guardian_decision,
            approval_decision,
            reviewed_by,
            reason,
            timestamp: event.timestamp,
            request_id,
        })
    }
}

impl Default for ApprovalAuditEmitter {
    fn default() -> Self {
        Self::new()
    }
}

/// Errors for audit operations.
#[derive(Debug, thiserror::Error)]
pub enum AuditError {
    #[error("No audit trail configured")]
    NoAuditTrail,

    #[error("Failed to emit audit event: {0}")]
    EmitFailed(String),

    #[error("Failed to query audit events: {0}")]
    QueryFailed(String),
}

fn current_timestamp() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use tempfile::TempDir;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn next_test_id() -> u64 {
        TEST_COUNTER.fetch_add(1, Ordering::SeqCst)
    }

    // Helper to create a completely isolated emitter and trail for testing
    fn create_isolated_audit_test() -> (Arc<AuditTrail>, ApprovalAuditEmitter, String, TempDir) {
        let test_id = next_test_id();
        let temp = TempDir::new().unwrap();
        let log_path = temp.path().join(format!("audit_{}.jsonl", test_id));
        let session_id = format!("test-session-{}", test_id);

        let trail = Arc::new(AuditTrail::new(log_path));
        let emitter = ApprovalAuditEmitter::new().with_audit_trail(Arc::clone(&trail));

        // Return the TempDir as well so it stays alive for the duration of the test
        (trail, emitter, session_id, temp)
    }

    #[test]
    fn test_approval_audit_record_creation() {
        let record = ApprovalAuditRecord::new(
            "session-1",
            "shell",
            vec!["rm -rf /tmp".to_string()],
            vec!["/tmp".to_string()],
            RiskClass::High,
            GuardianDecision::Deny,
            ApprovalDecision::Deny,
            "rule-based",
            "Recursive delete denied",
        );

        assert_eq!(record.session_id, "session-1");
        assert_eq!(record.tool_name, "shell");
        assert_eq!(record.guardian_decision, GuardianDecision::Deny);
        assert!(!record.request_id.is_empty());
    }

    #[test]
    fn test_approval_audit_record_to_audit_event() {
        let record = ApprovalAuditRecord::new(
            "session-1",
            "shell",
            vec!["rm -rf /tmp".to_string()],
            vec!["/tmp".to_string()],
            RiskClass::High,
            GuardianDecision::Deny,
            ApprovalDecision::Deny,
            "rule-based",
            "Recursive delete denied",
        );

        let event = record.to_audit_event();
        assert_eq!(event.session_id, "session-1");
        assert!(event.details.contains_key("tool_name"));
        assert!(event.details.contains_key("request_id"));
    }

    #[test]
    fn test_audit_emitter_with_log_path() {
        let test_id = next_test_id();
        let temp = TempDir::new().unwrap();
        let emitter = ApprovalAuditEmitter::new()
            .with_log_path(temp.path().join(format!("audit_{}.jsonl", test_id)));

        let record = ApprovalAuditRecord::new(
            "session-1",
            "shell",
            vec!["ls".to_string()],
            vec![],
            RiskClass::Low,
            GuardianDecision::Allow,
            ApprovalDecision::Allow,
            "rule-based",
            "Safe command",
        );

        let result = emitter.emit(&record);
        assert!(result.is_ok());
    }

    #[test]
    fn test_audit_emitter_no_trail() {
        let emitter = ApprovalAuditEmitter::new();

        let record = ApprovalAuditRecord::new(
            "session-1",
            "shell",
            vec![],
            vec![],
            RiskClass::Low,
            GuardianDecision::Allow,
            ApprovalDecision::Allow,
            "test",
            "Test",
        );

        let result = emitter.emit(&record);
        assert!(result.is_err());
        matches!(result.unwrap_err(), AuditError::NoAuditTrail);
    }

    #[test]
    fn test_audit_emitter_query_by_session() {
        let (trail, emitter, session_id, _temp_dir) = create_isolated_audit_test();

        let record = ApprovalAuditRecord::new(
            &session_id,
            "list_dir",
            vec!["/tmp".to_string()],
            vec!["/tmp".to_string()],
            RiskClass::Low,
            GuardianDecision::Allow,
            ApprovalDecision::Allow,
            "rule-based",
            "List directory",
        );

        trail.log_event(record.to_audit_event()).unwrap();
        trail.flush().unwrap();

        let records = emitter.query_by_session(&session_id).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].tool_name, "list_dir");
    }

    #[test]
    fn test_audit_emitter_query_by_tool() {
        let (trail, emitter, session_id, _temp_dir) = create_isolated_audit_test();

        let record1 = ApprovalAuditRecord::new(
            &session_id,
            "shell",
            vec!["ls".to_string()],
            vec![],
            RiskClass::Low,
            GuardianDecision::Allow,
            ApprovalDecision::Allow,
            "rule-based",
            "List",
        );

        let record2 = ApprovalAuditRecord::new(
            &session_id,
            "ReadFile",
            vec!["/tmp/file.txt".to_string()],
            vec!["/tmp/file.txt".to_string()],
            RiskClass::Low,
            GuardianDecision::Allow,
            ApprovalDecision::Allow,
            "rule-based",
            "Read file",
        );

        // Write both to the SAME trail
        trail.log_event(record1.to_audit_event()).unwrap();
        trail.flush().unwrap();

        trail.log_event(record2.to_audit_event()).unwrap();
        trail.flush().unwrap();

        // Query using the emitter (which shares the same trail)
        let shell_records = emitter.query_by_tool(&session_id, "shell").unwrap();

        // Verify all returned records are shell
        assert!(
            !shell_records.is_empty(),
            "Expected at least 1 shell record"
        );
        for record in &shell_records {
            assert_eq!(record.tool_name, "shell", "All records should be shell");
        }

        // Also verify there are no other tool types in the shell results
        let tool_names: Vec<_> = shell_records.iter().map(|r| r.tool_name.clone()).collect();
        for name in &tool_names {
            assert_eq!(
                name, "shell",
                "Found non-shell tool in filter results: {}",
                name
            );
        }
    }

    #[test]
    fn test_audit_emitter_query_by_decision() {
        let (trail, emitter, session_id, _temp_dir) = create_isolated_audit_test();

        let record1 = ApprovalAuditRecord::new(
            &session_id,
            "shell",
            vec!["rm -rf /".to_string()],
            vec!["/".to_string()],
            RiskClass::Critical,
            GuardianDecision::Deny,
            ApprovalDecision::Deny,
            "rule-based",
            "Dangerous",
        );

        let record2 = ApprovalAuditRecord::new(
            &session_id,
            "list_dir",
            vec!["/tmp".to_string()],
            vec!["/tmp".to_string()],
            RiskClass::Low,
            GuardianDecision::Allow,
            ApprovalDecision::Allow,
            "rule-based",
            "Safe",
        );

        trail.log_event(record1.to_audit_event()).unwrap();
        trail.flush().unwrap();

        trail.log_event(record2.to_audit_event()).unwrap();
        trail.flush().unwrap();

        let denied = emitter
            .query_by_decision(&session_id, &ApprovalDecision::Deny)
            .unwrap();

        // Verify all returned records are denied
        assert!(!denied.is_empty(), "Expected at least 1 denied record");
        for record in &denied {
            assert_eq!(
                record.approval_decision,
                ApprovalDecision::Deny,
                "All records should be denied"
            );
        }
    }

    #[test]
    fn test_audit_emitter_batch() {
        let test_id = next_test_id();
        let temp = TempDir::new().unwrap();
        let trail = Arc::new(AuditTrail::new(
            temp.path().join(format!("audit_{}.jsonl", test_id)),
        ));
        let emitter = ApprovalAuditEmitter::new().with_audit_trail(trail);

        let records = vec![
            ApprovalAuditRecord::new(
                format!("batch-session-{}", test_id),
                "shell",
                vec!["echo 1".to_string()],
                vec![],
                RiskClass::Low,
                GuardianDecision::Allow,
                ApprovalDecision::Allow,
                "rule-based",
                "Batch test 1",
            ),
            ApprovalAuditRecord::new(
                format!("batch-session-{}", test_id),
                "shell",
                vec!["echo 2".to_string()],
                vec![],
                RiskClass::Low,
                GuardianDecision::Allow,
                ApprovalDecision::Allow,
                "rule-based",
                "Batch test 2",
            ),
        ];

        let result = emitter.emit_batch(&records);
        assert!(result.is_ok());

        let session_id = format!("batch-session-{}", test_id);
        let queried = emitter.query_by_session(&session_id).unwrap();
        assert_eq!(queried.len(), 2);
    }

    #[test]
    fn test_audit_record_contains_request_id() {
        let record = ApprovalAuditRecord::new(
            "session-1",
            "test",
            vec![],
            vec![],
            RiskClass::Low,
            GuardianDecision::Allow,
            ApprovalDecision::Allow,
            "test",
            "test",
        );

        // Request ID should be a valid UUID
        assert!(record.request_id.len() > 10);
        assert!(record.request_id.contains('-'));
    }
}
