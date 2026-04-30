use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskClass {
    Low,
    Medium,
    High,
    Critical,
}

impl RiskClass {
    pub fn from_tool_and_args(tool_name: &str, args: &[String]) -> Self {
        let name_lower = tool_name.to_lowercase();

        if name_lower.contains("delete")
            || name_lower.contains("destroy")
            || name_lower.contains("remove")
        {
            return RiskClass::Critical;
        }

        if name_lower.contains("shell") || name_lower.contains("exec") {
            if args
                .iter()
                .any(|a| a.contains("rm ") || a.contains("sudo") || a.contains("chmod 777"))
            {
                return RiskClass::High;
            }
            return RiskClass::Medium;
        }

        if name_lower.contains("write") || name_lower.contains("patch") {
            return RiskClass::Medium;
        }

        if name_lower.contains("git")
            && (name_lower.contains("reset") || name_lower.contains("clean"))
        {
            return RiskClass::High;
        }

        RiskClass::Low
    }

    pub fn requires_confirmation(&self) -> bool {
        matches!(self, RiskClass::High | RiskClass::Critical)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    Pending,
    Allow,
    Deny,
    Always,
    AlwaysAllow,
    AlwaysDeny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub tool_name: String,
    pub args: Vec<String>,
    pub reason: String,
    pub affected_paths: Vec<String>,
    pub risk_class: RiskClass,
    pub persistent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalResult {
    pub decision: ApprovalDecision,
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistentApproval {
    pub tool_name: String,
    pub risk_class: RiskClass,
    pub decision: ApprovalDecision,
    pub expires_at: Option<i64>,
}

pub struct ApprovalEngine {
    persistent_approvals: HashMap<String, PersistentApproval>,
    session_approvals: HashMap<String, ApprovalDecision>,
    headless_mode: bool,
    always_prompt_for: Vec<RiskClass>,
}

impl ApprovalEngine {
    pub fn new() -> Self {
        Self {
            persistent_approvals: HashMap::new(),
            session_approvals: HashMap::new(),
            headless_mode: false,
            always_prompt_for: vec![RiskClass::High, RiskClass::Critical],
        }
    }

    pub fn with_headless_mode(mut self, headless: bool) -> Self {
        self.headless_mode = headless;
        self
    }

    pub fn with_persistent_approval(
        mut self,
        tool_name: String,
        risk_class: RiskClass,
        decision: ApprovalDecision,
    ) -> Self {
        self.persistent_approvals.insert(
            tool_name.to_lowercase(),
            PersistentApproval {
                tool_name,
                risk_class,
                decision,
                expires_at: None,
            },
        );
        self
    }

    pub fn request_approval(&self, request: &ApprovalRequest) -> ApprovalResult {
        if self.headless_mode {
            return ApprovalResult {
                decision: ApprovalDecision::Deny,
                session_id: None,
            };
        }

        let risk_class = if let Some(approval) = self
            .persistent_approvals
            .get(&request.tool_name.to_lowercase())
        {
            if approval.risk_class == request.risk_class
                || approval.decision == ApprovalDecision::Always
                || approval.decision == ApprovalDecision::AlwaysAllow
                || approval.decision == ApprovalDecision::AlwaysDeny
            {
                return ApprovalResult {
                    decision: approval.decision,
                    session_id: None,
                };
            }
            request.risk_class
        } else {
            request.risk_class
        };

        // Check session approval
        if let Some(decision) = self
            .session_approvals
            .get(&request.tool_name.to_lowercase())
        {
            return ApprovalResult {
                decision: *decision,
                session_id: None,
            };
        }

        if !self.always_prompt_for.contains(&risk_class) {
            return ApprovalResult {
                decision: ApprovalDecision::Allow,
                session_id: None,
            };
        }

        ApprovalResult {
            decision: ApprovalDecision::Pending,
            session_id: None,
        }
    }

    pub fn record_session_approval(&mut self, tool_name: &str, decision: ApprovalDecision) {
        self.session_approvals
            .insert(tool_name.to_lowercase(), decision);
    }

    pub fn get_session_approval(&self, tool_name: &str) -> Option<ApprovalDecision> {
        self.session_approvals
            .get(&tool_name.to_lowercase())
            .cloned()
    }

    pub fn approve(&mut self, tool_name: &str) {
        self.record_session_approval(tool_name, ApprovalDecision::Allow);
    }

    pub fn deny(&mut self, tool_name: &str) {
        self.record_session_approval(tool_name, ApprovalDecision::Deny);
    }

    pub fn always_allow(&mut self, tool_name: &str, risk_class: RiskClass) {
        self.persistent_approvals.insert(
            tool_name.to_lowercase(),
            PersistentApproval {
                tool_name: tool_name.to_string(),
                risk_class,
                decision: ApprovalDecision::AlwaysAllow,
                expires_at: None,
            },
        );
    }

    pub fn always_deny(&mut self, tool_name: &str, risk_class: RiskClass) {
        self.persistent_approvals.insert(
            tool_name.to_lowercase(),
            PersistentApproval {
                tool_name: tool_name.to_string(),
                risk_class,
                decision: ApprovalDecision::AlwaysDeny,
                expires_at: None,
            },
        );
    }
}

impl Default for ApprovalEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_risk_class_shell_high() {
        let risk = RiskClass::from_tool_and_args("shell", &["rm -rf /tmp/test".to_string()]);
        assert_eq!(risk, RiskClass::High);
    }

    #[test]
    fn test_risk_class_delete_critical() {
        let risk = RiskClass::from_tool_and_args("delete_file", &[]);
        assert_eq!(risk, RiskClass::Critical);
    }

    #[test]
    fn test_risk_class_read_low() {
        let risk = RiskClass::from_tool_and_args("list_dir", &[]);
        assert_eq!(risk, RiskClass::Low);
    }

    #[test]
    fn test_approval_engine_headless_denies() {
        let engine = ApprovalEngine::new().with_headless_mode(true);
        let request = ApprovalRequest {
            tool_name: "write_file".to_string(),
            args: vec![],
            reason: "Writing file".to_string(),
            affected_paths: vec![],
            risk_class: RiskClass::Medium,
            persistent: false,
        };
        let result = engine.request_approval(&request);
        assert_eq!(result.decision, ApprovalDecision::Deny);
    }

    #[test]
    fn test_approval_engine_low_risk_auto_allows() {
        let engine = ApprovalEngine::new();
        let request = ApprovalRequest {
            tool_name: "list_dir".to_string(),
            args: vec![],
            reason: "Listing directory".to_string(),
            affected_paths: vec![],
            risk_class: RiskClass::Low,
            persistent: false,
        };
        let result = engine.request_approval(&request);
        assert_eq!(result.decision, ApprovalDecision::Allow);
    }

    #[test]
    fn test_persistent_approval() {
        let engine = ApprovalEngine::new().with_persistent_approval(
            "shell".to_string(),
            RiskClass::Medium,
            ApprovalDecision::Allow,
        );
        let request = ApprovalRequest {
            tool_name: "shell".to_string(),
            args: vec!["echo hello".to_string()],
            reason: "Testing".to_string(),
            affected_paths: vec![],
            risk_class: RiskClass::Medium,
            persistent: false,
        };
        let result = engine.request_approval(&request);
        assert_eq!(result.decision, ApprovalDecision::Allow);
    }

    #[test]
    fn test_session_approval_pending_to_allow() {
        let mut engine = ApprovalEngine::new();
        let request = ApprovalRequest {
            tool_name: "shell".to_string(),
            args: vec!["echo hello".to_string()],
            reason: "Testing".to_string(),
            affected_paths: vec![],
            risk_class: RiskClass::High,
            persistent: false,
        };
        let result = engine.request_approval(&request);
        assert_eq!(result.decision, ApprovalDecision::Pending);

        engine.approve("shell");
        let result = engine.request_approval(&request);
        assert_eq!(result.decision, ApprovalDecision::Allow);
    }

    #[test]
    fn test_session_approval_pending_to_deny() {
        let mut engine = ApprovalEngine::new();
        let request = ApprovalRequest {
            tool_name: "shell".to_string(),
            args: vec!["rm -rf".to_string()],
            reason: "Destructive".to_string(),
            affected_paths: vec![],
            risk_class: RiskClass::High,
            persistent: false,
        };
        let result = engine.request_approval(&request);
        assert_eq!(result.decision, ApprovalDecision::Pending);

        engine.deny("shell");
        let result = engine.request_approval(&request);
        assert_eq!(result.decision, ApprovalDecision::Deny);
    }

    #[test]
    fn test_always_allow_persistent() {
        let mut engine = ApprovalEngine::new();
        engine.always_allow("shell", RiskClass::High);

        let request = ApprovalRequest {
            tool_name: "shell".to_string(),
            args: vec!["echo hello".to_string()],
            reason: "Testing".to_string(),
            affected_paths: vec![],
            risk_class: RiskClass::High,
            persistent: false,
        };
        let result = engine.request_approval(&request);
        assert_eq!(result.decision, ApprovalDecision::AlwaysAllow);
    }

    #[test]
    fn test_always_deny_persistent() {
        let mut engine = ApprovalEngine::new();
        engine.always_deny("shell", RiskClass::High);

        let request = ApprovalRequest {
            tool_name: "shell".to_string(),
            args: vec!["echo hello".to_string()],
            reason: "Testing".to_string(),
            affected_paths: vec![],
            risk_class: RiskClass::High,
            persistent: false,
        };
        let result = engine.request_approval(&request);
        assert_eq!(result.decision, ApprovalDecision::AlwaysDeny);
    }

    #[test]
    fn test_always_deny_takes_precedence() {
        let mut engine = ApprovalEngine::new();
        engine.always_deny("shell", RiskClass::High);

        let request = ApprovalRequest {
            tool_name: "shell".to_string(),
            args: vec!["echo hello".to_string()],
            reason: "Testing".to_string(),
            affected_paths: vec![],
            risk_class: RiskClass::High,
            persistent: false,
        };

        engine.approve("shell");
        let result = engine.request_approval(&request);
        assert_eq!(result.decision, ApprovalDecision::AlwaysDeny);
    }
}
