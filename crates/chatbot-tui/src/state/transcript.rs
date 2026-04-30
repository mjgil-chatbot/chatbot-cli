use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

/// Store for transcript files with indexing capabilities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptStore {
    directory: PathBuf,
    index: HashMap<String, TranscriptIndexEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptIndexEntry {
    pub session_id: String,
    pub project: Option<String>,
    pub title: String,
    pub timestamp: DateTime<Utc>,
    pub model: Option<String>,
    pub message_count: usize,
    pub tool_call_count: usize,
    pub status: String,
}

impl TranscriptStore {
    pub fn new(directory: PathBuf) -> Self {
        fs::create_dir_all(&directory).ok();
        Self {
            directory,
            index: HashMap::new(),
        }
    }

    pub fn append_entry(
        &mut self,
        session_id: &str,
        entry: &serde_json::Value,
    ) -> std::io::Result<()> {
        let path = self.directory.join(format!("{}.jsonl", session_id));
        let line = serde_json::to_string(entry)?;
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        use std::io::Write;
        writeln!(file, "{}", line)
    }

    pub fn read_transcript(&self, session_id: &str) -> std::io::Result<Vec<serde_json::Value>> {
        let path = self.directory.join(format!("{}.jsonl", session_id));
        if !path.exists() {
            return Ok(Vec::new());
        }

        let content = fs::read_to_string(&path)?;
        let mut entries = Vec::new();
        for line in content.lines() {
            if let Ok(entry) = serde_json::from_str(line) {
                entries.push(entry);
            }
        }
        Ok(entries)
    }

    pub fn recover_from_corrupt(
        &self,
        session_id: &str,
    ) -> std::io::Result<Vec<serde_json::Value>> {
        let path = self.directory.join(format!("{}.jsonl", session_id));
        if !path.exists() {
            return Ok(Vec::new());
        }

        let content = fs::read_to_string(&path)?;
        let mut entries = Vec::new();
        let mut buffer = String::new();

        for line in content.lines() {
            buffer.push_str(line);
            buffer.push('\n');

            if let Ok(entry) = serde_json::from_str::<serde_json::Value>(&buffer) {
                entries.push(entry);
                buffer.clear();
            } else if buffer.len() > 100_000 {
                buffer.clear();
            }
        }
        Ok(entries)
    }

    pub fn update_index(&mut self, entry: TranscriptIndexEntry) {
        self.index.insert(entry.session_id.clone(), entry);
    }

    pub fn get_from_index(&self, session_id: &str) -> Option<&TranscriptIndexEntry> {
        self.index.get(session_id)
    }

    pub fn search(&self, query: &str) -> Vec<&TranscriptIndexEntry> {
        let query_lower = query.to_lowercase();
        self.index
            .values()
            .filter(|e| {
                e.title.to_lowercase().contains(&query_lower)
                    || e.project
                        .as_ref()
                        .map(|p| p.to_lowercase().contains(&query_lower))
                        .unwrap_or(false)
            })
            .collect()
    }

    pub fn list_all(&self) -> Vec<&TranscriptIndexEntry> {
        let mut entries: Vec<_> = self.index.values().collect();
        entries.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        entries
    }

    pub fn list_by_status(&self, status: &str) -> Vec<&TranscriptIndexEntry> {
        self.index.values().filter(|e| e.status == status).collect()
    }
}
