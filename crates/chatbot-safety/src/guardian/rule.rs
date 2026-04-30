use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardianRule {
    pub pattern: String,
    pub decision: super::decisions::GuardianDecision,
    pub description: String,
    pub enabled: bool,
}

impl GuardianRule {
    pub fn new(
        pattern: impl Into<String>,
        decision: super::decisions::GuardianDecision,
        description: impl Into<String>,
    ) -> Self {
        Self {
            pattern: pattern.into(),
            decision,
            description: description.into(),
            enabled: true,
        }
    }

    pub fn deny(pattern: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(
            pattern,
            super::decisions::GuardianDecision::Deny,
            description,
        )
    }

    pub fn allow(pattern: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(
            pattern,
            super::decisions::GuardianDecision::Allow,
            description,
        )
    }

    pub fn require_user(pattern: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(
            pattern,
            super::decisions::GuardianDecision::RequireUser,
            description,
        )
    }
}
