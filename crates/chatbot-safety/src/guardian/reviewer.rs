use super::decisions::GuardianDecision;
use super::review::{GuardianReviewRequest, GuardianReviewResult};

pub struct GuardianReviewer;

impl GuardianReviewer {
    pub fn review(&self, request: GuardianReviewRequest) -> GuardianReviewResult {
        GuardianReviewResult {
            decision: GuardianDecision::Allow,
            reason: "Default reviewer allows all".to_string(),
        }
    }
}
