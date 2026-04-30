use super::decisions::GuardianDecision;
use super::review::{GuardianReviewRequest, GuardianReviewResult};

pub struct RuleBasedGuardian;

impl RuleBasedGuardian {
    pub fn review(&self, request: GuardianReviewRequest) -> GuardianReviewResult {
        GuardianReviewResult {
            decision: super::GuardianDecision::Allow,
            reason: "Default rule-based guardian allows all".to_string(),
        }
    }
}
