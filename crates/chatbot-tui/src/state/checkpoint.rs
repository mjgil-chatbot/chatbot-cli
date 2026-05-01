use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

/// Index for managing checkpoints
pub struct CheckpointIndex {
    directory: PathBuf,
    entries: HashMap<String, CheckpointEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointEntry {
    pub checkpoint_id: String,
    pub session_id: String,
    pub timestamp: DateTime<Utc>,
    pub files_changed: Vec<String>,
    pub tool_call: Option<String>,
    pub restore_status: RestoreStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RestoreStatus {
    Available,
    Restored,
    Expired,
}

impl CheckpointIndex {
    pub fn new(directory: PathBuf) -> Self {
        fs::create_dir_all(&directory).ok();
        Self {
            directory,
            entries: HashMap::new(),
        }
    }

    pub fn directory(&self) -> &PathBuf {
        &self.directory
    }

    pub fn add_entry(&mut self, entry: CheckpointEntry) {
        self.entries.insert(entry.checkpoint_id.clone(), entry);
    }

    pub fn get(&self, checkpoint_id: &str) -> Option<&CheckpointEntry> {
        self.entries.get(checkpoint_id)
    }

    pub fn list_for_session(&self, session_id: &str) -> Vec<&CheckpointEntry> {
        let mut entries: Vec<_> = self
            .entries
            .values()
            .filter(|e| e.session_id == session_id)
            .collect();
        entries.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        entries
    }

    pub fn list_available(&self) -> Vec<&CheckpointEntry> {
        self.entries
            .values()
            .filter(|e| e.restore_status == RestoreStatus::Available)
            .collect()
    }

    pub fn mark_restored(&mut self, checkpoint_id: &str) {
        if let Some(entry) = self.entries.get_mut(checkpoint_id) {
            entry.restore_status = RestoreStatus::Restored;
        }
    }
}
