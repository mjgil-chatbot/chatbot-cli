use serde::{Deserialize, Serialize};

use super::decisions::GuardianDecision;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardianReviewRequest {
    pub tool_name: String,
    pub args: Vec<String>,
    pub affected_paths: Vec<String>,
    pub reason: String,
    pub risk_class: crate::approval_engine::RiskClass,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardianReviewResult {
    pub decision: GuardianDecision,
    pub reason: String,
}
