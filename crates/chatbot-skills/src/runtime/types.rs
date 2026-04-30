use crate::subagent::{Subagent, SubagentId};
use serde::{Deserialize, Serialize};

/// Result from a subagent execution
pub struct SubagentResult {
    pub subagent_id: SubagentId,
    pub summary: String,
    pub findings: Vec<SubagentFinding>,
    pub duration_ms: u64,
}

/// A finding from a subagent execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubagentFinding {
    pub severity: FindingSeverity,
    pub category: String,
    pub title: String,
    pub description: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub suggestion: Option<String>,
}

/// Severity level for findings
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindingSeverity {
    Critical,
    High,
    Medium,
    Low,
    Info,
}

/// Execution context for a subagent - provides isolation
pub struct SubagentContext {
    pub subagent_id: SubagentId,
    pub allowed_tools: Vec<String>,
    pub permission_profile: String,
    pub context_isolation: bool,
    pub isolation_boundary: String,
}

impl SubagentContext {
    pub fn new(subagent: &Subagent) -> Self {
        Self {
            subagent_id: subagent.id.clone(),
            allowed_tools: subagent.tools.clone(),
            permission_profile: subagent.permission_profile.clone(),
            context_isolation: subagent.context_isolation,
            isolation_boundary: format!("subagent:{}", subagent.id.as_str()),
        }
    }

    pub fn is_tool_allowed(&self, tool: &str) -> bool {
        if self.allowed_tools.is_empty() {
            return true;
        }
        self.allowed_tools.iter().any(|t| t == tool)
    }

    pub fn validate_execution(&self) -> Result<(), SubagentError> {
        if self.context_isolation && self.isolation_boundary.is_empty() {
            return Err(SubagentError::ContextIsolationViolation);
        }
        Ok(())
    }
}

/// Errors that can occur during subagent execution
#[derive(Debug, thiserror::Error)]
pub enum SubagentError {
    #[error("Subagent not found: {0}")]
    NotFound(SubagentId),

    #[error("Subagent already running: {0}")]
    AlreadyRunning(SubagentId),

    #[error("Tool not allowed for subagent: {0}")]
    ToolNotAllowed(String),

    #[error("Context isolation violation")]
    ContextIsolationViolation,

    #[error("Execution failed: {0}")]
    ExecutionFailed(String),
}
