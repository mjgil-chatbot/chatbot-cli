use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::crash_safety::atomic_write_file;
use crate::error::{Error, Result};
use crate::transcript::{TranscriptEvent, TranscriptStore};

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

impl SessionIndexEntry {
    pub fn title_from_prompt(prompt: &str) -> String {
        let first_line = prompt.lines().next().unwrap_or("").trim();
        if first_line.is_empty() {
            return "Headless Session".to_string();
        }

        let mut title = first_line.chars().take(60).collect::<String>();
        if first_line.chars().count() > 60 {
            title.push_str("...");
        }
        title
    }

    fn recover(path: PathBuf) -> Result<Option<Self>> {
        let events = TranscriptStore::new(path.clone())?.read_all()?;
        let Some(TranscriptEvent::SessionStart {
            timestamp,
            session_id,
            working_directory,
        }) = events.first()
        else {
            return Ok(None);
        };
        if path.file_stem().and_then(|stem| stem.to_str()) != Some(session_id) {
            return Ok(None);
        }
        let Ok(timestamp) = timestamp.parse::<DateTime<Utc>>() else {
            return Ok(None);
        };
        let mut entry = Self {
            session_id: session_id.clone(),
            workspace: Some(working_directory.clone()),
            title: Self::title_from_prompt(""),
            timestamp,
            last_activity: timestamp,
            model: None,
            provider: None,
            status: SessionStatus::Idle,
            tags: Vec::new(),
            message_count: 0,
            tool_call_count: 0,
        };
        let mut first_prompt = None;
        for event in &events {
            match event {
                TranscriptEvent::Message { role, content, .. } => {
                    entry.message_count += 1;
                    if role == "user" {
                        first_prompt.get_or_insert(content.as_str());
                    }
                }
                TranscriptEvent::ModelRequest { model, .. } => entry.model = Some(model.clone()),
                TranscriptEvent::ToolUse { .. } => entry.tool_call_count += 1,
                TranscriptEvent::SessionEnd {
                    reason, timestamp, ..
                } => {
                    if let Ok(timestamp) = timestamp.parse() {
                        entry.last_activity = timestamp;
                    }
                    entry.status = if reason == "completed" {
                        SessionStatus::Completed
                    } else {
                        SessionStatus::Idle
                    };
                }
                _ => {}
            }
        }
        entry.title = Self::title_from_prompt(first_prompt.unwrap_or_default());
        Ok(Some(entry))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionStatus {
    Active,
    Idle,
    Completed,
    Archived,
}

pub struct SessionIndex {
    directory: PathBuf,
    entries: HashMap<String, SessionIndexEntry>,
}

impl SessionIndex {
    pub fn new(directory: PathBuf) -> Self {
        fs::create_dir_all(&directory).ok();
        Self {
            directory,
            entries: HashMap::new(),
        }
    }

    pub fn upsert(&mut self, entry: SessionIndexEntry) {
        self.entries.insert(entry.session_id.clone(), entry);
    }

    pub fn get(&self, session_id: &str) -> Option<&SessionIndexEntry> {
        self.entries.get(session_id)
    }

    pub fn get_mut(&mut self, session_id: &str) -> Option<&mut SessionIndexEntry> {
        self.entries.get_mut(session_id)
    }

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

    pub fn list_by_activity(&self) -> Vec<&SessionIndexEntry> {
        let mut entries: Vec<_> = self.entries.values().collect();
        entries.sort_by(|a, b| b.last_activity.cmp(&a.last_activity));
        entries
    }

    pub fn newest_session(&self) -> Option<&SessionIndexEntry> {
        self.list_by_activity().into_iter().next()
    }

    pub fn newest_for_workspace(&self, workspace: &PathBuf) -> Option<&SessionIndexEntry> {
        let mut matching: Vec<_> = self
            .entries
            .values()
            .filter(|e| e.workspace.as_ref() == Some(workspace))
            .collect();
        matching.sort_by(|a, b| b.last_activity.cmp(&a.last_activity));
        matching.into_iter().next()
    }

    pub fn list_by_status(&self, status: SessionStatus) -> Vec<&SessionIndexEntry> {
        self.entries
            .values()
            .filter(|e| e.status == status)
            .collect()
    }

    pub fn list_by_workspace(&self, workspace: &PathBuf) -> Vec<&SessionIndexEntry> {
        self.entries
            .values()
            .filter(|e| e.workspace.as_ref() == Some(workspace))
            .collect()
    }

    pub fn list_by_tag(&self, tag: &str) -> Vec<&SessionIndexEntry> {
        self.entries
            .values()
            .filter(|e| e.tags.iter().any(|t| t == tag))
            .collect()
    }

    pub fn touch(&mut self, session_id: &str) {
        if let Some(entry) = self.entries.get_mut(session_id) {
            entry.last_activity = Utc::now();
        }
    }

    pub fn remove(&mut self, session_id: &str) -> Option<SessionIndexEntry> {
        self.entries.remove(session_id)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn add_tag(&mut self, session_id: &str, tag: String) {
        if let Some(entry) = self.entries.get_mut(session_id) {
            if !entry.tags.contains(&tag) {
                entry.tags.push(tag);
            }
        }
    }

    pub fn remove_tag(&mut self, session_id: &str, tag: &str) {
        if let Some(entry) = self.entries.get_mut(session_id) {
            entry.tags.retain(|t| t != tag);
        }
    }

    pub fn update_title(&mut self, session_id: &str, title: String) {
        if let Some(entry) = self.entries.get_mut(session_id) {
            entry.title = title;
        }
    }

    pub fn update_status(&mut self, session_id: &str, status: SessionStatus) {
        if let Some(entry) = self.entries.get_mut(session_id) {
            entry.status = status;
        }
    }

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

    pub fn save(&self) -> Result<()> {
        let path = self.directory.join("session_index.json");
        let content = serde_json::to_vec_pretty(&self.entries)
            .map_err(|e| Error::State(format!("Failed to serialize session index: {}", e)))?;
        atomic_write_file(&path, &content)
    }

    pub fn load(&mut self) -> Result<()> {
        let path = self.directory.join("session_index.json");
        if !path.exists() {
            return Ok(());
        }
        let content = fs::read_to_string(path)
            .map_err(|e| Error::State(format!("Failed to read session index: {}", e)))?;
        if content.trim().is_empty() {
            return self.recover_empty_index();
        }
        self.entries = serde_json::from_str(&content)
            .map_err(|e| Error::State(format!("Failed to parse session index: {}", e)))?;
        Ok(())
    }

    fn recover_empty_index(&mut self) -> Result<()> {
        let directory = self.directory.parent().unwrap_or_else(|| Path::new("."));
        let mut entries = HashMap::new();
        match fs::read_dir(directory.join("transcripts")) {
            Ok(transcripts) => {
                for transcript in transcripts {
                    let transcript = transcript?;
                    let path = transcript.path();
                    if path.extension().and_then(|ext| ext.to_str()) == Some("jsonl")
                        && transcript.file_type()?.is_file()
                    {
                        if let Some(entry) = SessionIndexEntry::recover(path)? {
                            entries.insert(entry.session_id.clone(), entry);
                        }
                    }
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        self.entries = entries;
        Ok(())
    }

    pub fn all_entries(&self) -> Vec<&SessionIndexEntry> {
        self.entries.values().collect()
    }
}
