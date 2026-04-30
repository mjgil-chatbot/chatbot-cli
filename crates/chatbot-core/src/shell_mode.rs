use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ShellModeState {
    pub persistent_cwd: Option<PathBuf>,
    pub previous_cwd: Option<PathBuf>,
    pub env_filter: HashMap<String, String>,
    pub approval_history: Vec<ShellApproval>,
    pub return_to_chat_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellApproval {
    pub command: String,
    pub approved: bool,
    pub timestamp: String,
}
