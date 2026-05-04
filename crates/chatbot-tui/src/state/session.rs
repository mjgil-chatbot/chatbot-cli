use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

/// Session index for fast lookups by various criteria
pub struct SessionIndex {
    directory: PathBuf,
    entries: HashMap<String, SessionIndexEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionIndexEntry {
    pub session_id: String,
    pub workspace: Option<PathBuf>,
    pub title: String,
    pub timestamp: DateTime<Utc>,
    pub last_activity: DateTime<Utc>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub status: SessionStatus,
    pub tags: Vec<String>,
    pub message_count: usize,
    pub tool_call_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionStatus {
    Active,
    Idle,
    Completed,
    Archived,
}

impl SessionIndex {
    pub fn new(directory: PathBuf) -> Self {
        fs::create_dir_all(&directory).ok();
        Self {
            directory,
            entries: HashMap::new(),
        }
    }

    /// Add or update a session entry in the index
    pub fn upsert(&mut self, entry: SessionIndexEntry) {
        self.entries.insert(entry.session_id.clone(), entry);
    }

    /// Get entry by session ID
    pub fn get(&self, session_id: &str) -> Option<&SessionIndexEntry> {
        self.entries.get(session_id)
    }

    /// Get mutable entry by session ID
    pub fn get_mut(&mut self, session_id: &str) -> Option<&mut SessionIndexEntry> {
        self.entries.get_mut(session_id)
    }

    /// Search sessions by title, workspace, or tags
    pub fn search(&self, query: &str) -> Vec<&SessionIndexEntry> {
        let query_lower = query.to_lowercase();
        self.entries
            .values()
            .filter(|e| {
                e.title.to_lowercase().contains(&query_lower)
                    || e.workspace
                        .as_ref()
                        .map(|w| w.to_string_lossy().to_lowercase().contains(&query_lower))
                        .unwrap_or(false)
                    || e.tags
                        .iter()
                        .any(|t| t.to_lowercase().contains(&query_lower))
                    || e.model
                        .as_ref()
                        .map(|m| m.to_lowercase().contains(&query_lower))
                        .unwrap_or(false)
            })
            .collect()
    }

    /// List all sessions sorted by last activity (most recent first)
    pub fn list_by_activity(&self) -> Vec<&SessionIndexEntry> {
        let mut entries: Vec<_> = self.entries.values().collect();
        entries.sort_by(|a, b| b.last_activity.cmp(&a.last_activity));
        entries
    }

    /// List sessions by status
    pub fn list_by_status(&self, status: SessionStatus) -> Vec<&SessionIndexEntry> {
        self.entries
            .values()
            .filter(|e| e.status == status)
            .collect()
    }

    /// List sessions by workspace
    pub fn list_by_workspace(&self, workspace: &PathBuf) -> Vec<&SessionIndexEntry> {
        self.entries
            .values()
            .filter(|e| e.workspace.as_ref() == Some(workspace))
            .collect()
    }

    /// List sessions by tag
    pub fn list_by_tag(&self, tag: &str) -> Vec<&SessionIndexEntry> {
        self.entries
            .values()
            .filter(|e| e.tags.iter().any(|t| t == tag))
            .collect()
    }

    /// Update last activity timestamp for a session
    pub fn touch(&mut self, session_id: &str) {
        if let Some(entry) = self.entries.get_mut(session_id) {
            entry.last_activity = Utc::now();
        }
    }

    /// Add a tag to a session
    pub fn add_tag(&mut self, session_id: &str, tag: String) {
        if let Some(entry) = self.entries.get_mut(session_id) {
            if !entry.tags.contains(&tag) {
                entry.tags.push(tag);
            }
        }
    }

    /// Remove a tag from a session
    pub fn remove_tag(&mut self, session_id: &str, tag: &str) {
        if let Some(entry) = self.entries.get_mut(session_id) {
            entry.tags.retain(|t| t != tag);
        }
    }

    /// Update session title
    pub fn update_title(&mut self, session_id: &str, title: String) {
        if let Some(entry) = self.entries.get_mut(session_id) {
            entry.title = title;
        }
    }

    /// Update session status
    pub fn update_status(&mut self, session_id: &str, status: SessionStatus) {
        if let Some(entry) = self.entries.get_mut(session_id) {
            entry.status = status;
        }
    }

    /// Remove stale sessions (older than max_age_days) that are not active
    pub fn cleanup_stale(&mut self, max_age_days: u32) -> Vec<String> {
        let cutoff = Utc::now() - chrono::Duration::days(max_age_days as i64);
        let mut removed = Vec::new();

        let stale_ids: Vec<_> = self
            .entries
            .iter()
            .filter(|(_, e)| e.last_activity < cutoff && e.status != SessionStatus::Active)
            .map(|(id, _)| id.clone())
            .collect();

        for id in stale_ids {
            self.entries.remove(&id);
            removed.push(id);
        }

        removed
    }

    /// Persist index to disk
    pub fn save(&self) -> std::io::Result<()> {
        let path = self.directory.join("session_index.json");
        let content = serde_json::to_string_pretty(&self.entries)?;
        fs::write(path, content)
    }

    /// Load index from disk
    pub fn load(&mut self) -> std::io::Result<()> {
        let path = self.directory.join("session_index.json");
        if !path.exists() {
            return Ok(());
        }
        let content = fs::read_to_string(path)?;
        self.entries = serde_json::from_str(&content)?;
        Ok(())
    }
}
