use super::decisions::GuardianDecision;
use super::review::{GuardianReviewRequest, GuardianReviewResult};

pub struct ModelBasedGuardian;

impl ModelBasedGuardian {
    pub fn review(&self, request: GuardianReviewRequest) -> GuardianReviewResult {
        GuardianReviewResult {
            decision: super::GuardianDecision::Allow,
            reason: "Default model-based guardian allows all".to_string(),
        }
    }
}
