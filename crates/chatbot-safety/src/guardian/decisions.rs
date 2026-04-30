use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardianDecision {
    Allow,
    Deny,
    RequireUser,
}

impl GuardianDecision {
    pub fn is_allowed(&self) -> bool {
        matches!(self, GuardianDecision::Allow)
    }

    pub fn is_denied(&self) -> bool {
        matches!(self, GuardianDecision::Deny)
    }

    pub fn requires_user(&self) -> bool {
        matches!(self, GuardianDecision::RequireUser)
    }
}

impl fmt::Display for GuardianDecision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GuardianDecision::Allow => write!(f, "allow"),
            GuardianDecision::Deny => write!(f, "deny"),
            GuardianDecision::RequireUser => write!(f, "require_user"),
        }
    }
}
