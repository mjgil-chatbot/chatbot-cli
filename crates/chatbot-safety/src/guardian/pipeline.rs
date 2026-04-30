use super::decisions::GuardianDecision;
use super::review::{GuardianReviewRequest, GuardianReviewResult};

pub struct GuardianPipeline {
    rule_based_reviewers: usize,
}

impl GuardianPipeline {
    pub fn new() -> Self {
        Self {
            rule_based_reviewers: 0,
        }
    }

    pub fn add_rule_based(&mut self) {
        self.rule_based_reviewers += 1;
    }

    pub fn reviewer_count(&self) -> usize {
        self.rule_based_reviewers
    }

    pub fn review(&self, request: &GuardianReviewRequest) -> GuardianReviewResult {
        if self.rule_based_reviewers > 0 {
            let command = request.args.join(" ").to_lowercase();
            let denied = ["rm -rf", "git reset --hard", "chmod 777"];
            if denied.iter().any(|pattern| command.contains(pattern)) {
                return GuardianReviewResult {
                    decision: GuardianDecision::Deny,
                    reason: "Rule-based reviewer blocked a dangerous command".to_string(),
                };
            }

            if request.risk_class.requires_confirmation() {
                return GuardianReviewResult {
                    decision: GuardianDecision::RequireUser,
                    reason: "Rule-based reviewer requires explicit user approval".to_string(),
                };
            }
        }

        GuardianReviewResult {
            decision: GuardianDecision::Allow,
            reason: "Default pipeline allows all".to_string(),
        }
    }
}

impl Default for GuardianPipeline {
    fn default() -> Self {
        Self::new()
    }
}
