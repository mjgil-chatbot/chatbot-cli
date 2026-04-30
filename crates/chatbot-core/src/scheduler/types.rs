use serde::{Deserialize, Serialize};

/// Represents a tool call with its metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

/// A scheduled tool awaiting execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledTool {
    pub tool_call: ToolCall,
    pub scheduled_at: u64,
    pub status: ScheduledToolStatus,
    pub dependencies: Vec<String>,
    pub retry_count: u32,
}

/// Status of a scheduled tool
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ScheduledToolStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
    WaitingForDeps,
}

/// Execution order strategy
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ExecutionOrder {
    Sequential,
    Parallel,
    PriorityBased,
}

/// Tool metadata for dependency and execution planning
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolMetadata {
    pub name: String,
    pub can_parallelize: bool,
    pub retry_count: u32,
    pub retry_backoff_ms: u64,
    pub dependencies: Vec<String>,
}

impl Default for ToolMetadata {
    fn default() -> Self {
        Self {
            name: String::new(),
            can_parallelize: false,
            retry_count: 3,
            retry_backoff_ms: 100,
            dependencies: Vec::new(),
        }
    }
}
