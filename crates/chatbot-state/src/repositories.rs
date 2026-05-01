//! Session repository implementations.
//!
//! Provides repository APIs for session management built on top of
//! SessionIndex and TranscriptStore.

use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::path::PathBuf;

use crate::error::{Error, Result};
use crate::session_index::{SessionIndex, SessionIndexEntry, SessionStatus};
use crate::transcript::{TranscriptEvent, TranscriptStore, UsageSummary};

/// Repository for session management.
pub struct SessionRepository {
    index: SessionIndex,
    sessions_dir: PathBuf,
}

impl SessionRepository {
    /// Create a new session repository.
    pub fn new(sessions_dir: PathBuf) -> Self {
        let index = SessionIndex::new(sessions_dir.join("index"));
        Self {
            index,
            sessions_dir,
        }
    }

    /// Create a new session.
    pub fn create(
        &mut self,
        session_id: &str,
        title: &str,
        workspace: Option<PathBuf>,
        model: Option<String>,
        provider: Option<String>,
    ) -> Result<SessionIndexEntry> {
        let now = Utc::now();
        let entry = SessionIndexEntry {
            session_id: session_id.to_string(),
            workspace,
            title: title.to_string(),
            timestamp: now,
            last_activity: now,
            model,
            provider,
            status: SessionStatus::Active,
            tags: Vec::new(),
            message_count: 0,
            tool_call_count: 0,
        };

        self.index.upsert(entry.clone());
        self.index.save()?;

        // Create transcript directory and file
        let transcript_path = self.session_transcript_path(session_id);
        if let Some(parent) = transcript_path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let store = TranscriptStore::new(transcript_path)?;
        store.open()?;
        store.append(&TranscriptEvent::SessionStart {
            timestamp: now.to_rfc3339(),
            session_id: session_id.to_string(),
            working_directory: entry
                .workspace
                .clone()
                .unwrap_or_else(|| PathBuf::from(".")),
        })?;

        Ok(entry)
    }

    /// Get a session by ID.
    pub fn get(&self, session_id: &str) -> Option<&SessionIndexEntry> {
        self.index.get(session_id)
    }

    /// Update session title.
    pub fn update_title(&mut self, session_id: &str, title: String) -> Result<()> {
        self.index.update_title(session_id, title);
        self.index.save()
    }

    /// Update session status.
    pub fn update_status(&mut self, session_id: &str, status: SessionStatus) -> Result<()> {
        self.index.update_status(session_id, status);
        self.index.save()
    }

    /// Add a tag to a session.
    pub fn add_tag(&mut self, session_id: &str, tag: String) -> Result<()> {
        self.index.add_tag(session_id, tag);
        self.index.save()
    }

    /// Remove a tag from a session.
    pub fn remove_tag(&mut self, session_id: &str, tag: &str) -> Result<()> {
        self.index.remove_tag(session_id, tag);
        self.index.save()
    }

    /// List sessions by activity (newest first).
    pub fn list_by_activity(&self) -> Vec<&SessionIndexEntry> {
        self.index.list_by_activity()
    }

    /// List sessions by workspace.
    pub fn list_by_workspace(&self, workspace: &PathBuf) -> Vec<&SessionIndexEntry> {
        self.index.list_by_workspace(workspace)
    }

    /// List sessions by status.
    pub fn list_by_status(&self, status: SessionStatus) -> Vec<&SessionIndexEntry> {
        self.index.list_by_status(status)
    }

    /// List sessions by tag.
    pub fn list_by_tag(&self, tag: &str) -> Vec<&SessionIndexEntry> {
        self.index.list_by_tag(tag)
    }

    /// Search sessions by query.
    pub fn search(&self, query: &str) -> Vec<&SessionIndexEntry> {
        self.index.search(query)
    }

    /// Get the newest session for a workspace.
    pub fn newest_for_workspace(&self, workspace: &PathBuf) -> Option<&SessionIndexEntry> {
        self.index.newest_for_workspace(workspace)
    }

    /// Delete a session.
    pub fn delete(&mut self, session_id: &str) -> Result<()> {
        // Remove from index
        if self.index.remove(session_id).is_some() {
            self.index.save()?;
        }

        // Delete transcript file
        let transcript_path = self.session_transcript_path(session_id);
        if transcript_path.exists() {
            std::fs::remove_file(&transcript_path)
                .map_err(|e| Error::State(format!("Failed to delete transcript: {}", e)))?;
        }

        Ok(())
    }

    /// Touch a session to update last_activity.
    pub fn touch(&mut self, session_id: &str) -> Result<()> {
        self.index.touch(session_id);
        self.index.save()
    }

    /// Get the transcript store for a session.
    pub fn transcript_store(&self, session_id: &str) -> Result<TranscriptStore> {
        TranscriptStore::new(self.session_transcript_path(session_id))
    }

    /// Load all events for a session.
    pub fn load_events(&self, session_id: &str) -> Result<Vec<TranscriptEvent>> {
        let store = self.transcript_store(session_id)?;
        store.read_all()
    }

    /// Append events to a session transcript.
    pub fn append_events(&self, session_id: &str, events: &[TranscriptEvent]) -> Result<()> {
        let store = self.transcript_store(session_id)?;
        store.open()?;
        for event in events {
            store.append(event)?;
        }
        Ok(())
    }

    /// Cleanup stale sessions.
    pub fn cleanup_stale(&mut self, max_age_days: u32) -> Result<Vec<String>> {
        let removed = self.index.cleanup_stale(max_age_days);
        self.index.save()?;
        Ok(removed)
    }

    fn session_transcript_path(&self, session_id: &str) -> PathBuf {
        self.sessions_dir
            .join("transcripts")
            .join(format!("{}.jsonl", session_id))
    }

    /// Open the repository (loads index from disk).
    pub fn open(&mut self) -> Result<()> {
        self.index.load()
    }

    /// Save the repository index to disk.
    pub fn save(&self) -> Result<()> {
        self.index.save()
    }

    /// Get session count.
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// Check if repository is empty.
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }
}

/// Run metadata entry.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RunMetadata {
    pub run_id: String,
    pub session_id: String,
    pub timestamp: DateTime<Utc>,
    pub provider: String,
    pub model: String,
    pub status: RunStatus,
    pub message_count: usize,
    pub tool_call_count: usize,
    pub usage: Option<UsageSummary>,
}

/// Status of a run.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum RunStatus {
    Started,
    Completed,
    Failed,
    Cancelled,
}

impl RunStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            RunStatus::Started => "started",
            RunStatus::Completed => "completed",
            RunStatus::Failed => "failed",
            RunStatus::Cancelled => "cancelled",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "started" => Some(RunStatus::Started),
            "completed" => Some(RunStatus::Completed),
            "failed" => Some(RunStatus::Failed),
            "cancelled" => Some(RunStatus::Cancelled),
            _ => None,
        }
    }
}

/// Repository for run metadata management.
pub struct RunRepository {
    runs_dir: PathBuf,
    runs: HashMap<String, HashMap<String, RunMetadata>>,
}

impl RunRepository {
    /// Create a new run repository.
    pub fn new(runs_dir: PathBuf) -> Self {
        Self {
            runs_dir,
            runs: HashMap::new(),
        }
    }

    /// Create a new run for a session.
    pub fn create(
        &mut self,
        session_id: &str,
        run_id: &str,
        provider: &str,
        model: &str,
    ) -> Result<RunMetadata> {
        let metadata = RunMetadata {
            run_id: run_id.to_string(),
            session_id: session_id.to_string(),
            timestamp: Utc::now(),
            provider: provider.to_string(),
            model: model.to_string(),
            status: RunStatus::Started,
            message_count: 0,
            tool_call_count: 0,
            usage: None,
        };

        self.runs
            .entry(session_id.to_string())
            .or_default()
            .insert(run_id.to_string(), metadata.clone());

        self.save_run(session_id, run_id, &metadata)?;
        Ok(metadata)
    }

    /// Get a run by ID.
    pub fn get(&self, session_id: &str, run_id: &str) -> Option<&RunMetadata> {
        self.runs.get(session_id).and_then(|r| r.get(run_id))
    }

    /// List runs for a session.
    pub fn list_for_session(&self, session_id: &str) -> Vec<&RunMetadata> {
        self.runs
            .get(session_id)
            .map(|r| r.values().collect())
            .unwrap_or_default()
    }

    /// Update run status.
    pub fn update_status(
        &mut self,
        session_id: &str,
        run_id: &str,
        status: RunStatus,
    ) -> Result<()> {
        let metadata = {
            if let Some(run) = self
                .runs
                .get_mut(session_id)
                .and_then(|r| r.get_mut(run_id))
            {
                run.status = status;
                Some(run.clone())
            } else {
                None
            }
        };
        if let Some(m) = metadata {
            self.save_run(session_id, run_id, &m)?;
        }
        Ok(())
    }

    /// Finalize a run with usage stats.
    pub fn finalize(
        &mut self,
        session_id: &str,
        run_id: &str,
        message_count: usize,
        tool_call_count: usize,
        usage: Option<UsageSummary>,
    ) -> Result<()> {
        let metadata = {
            if let Some(run) = self
                .runs
                .get_mut(session_id)
                .and_then(|r| r.get_mut(run_id))
            {
                run.message_count = message_count;
                run.tool_call_count = tool_call_count;
                run.usage = usage;
                run.status = RunStatus::Completed;
                Some(run.clone())
            } else {
                None
            }
        };
        if let Some(m) = metadata {
            self.save_run(session_id, run_id, &m)?;
        }
        Ok(())
    }

    /// Get runs by status across all sessions.
    pub fn list_by_status(&self, status: RunStatus) -> Vec<&RunMetadata> {
        self.runs
            .values()
            .flat_map(|session_runs| {
                session_runs
                    .values()
                    .filter(|r| r.status == status)
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn save_run(&self, session_id: &str, run_id: &str, metadata: &RunMetadata) -> Result<()> {
        let path = self.run_path(session_id, run_id);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| Error::State(format!("Failed to create run dir: {}", e)))?;
        }
        let json = serde_json::to_string_pretty(metadata)
            .map_err(|e| Error::State(format!("Failed to serialize run: {}", e)))?;
        std::fs::write(&path, json)
            .map_err(|e| Error::State(format!("Failed to write run: {}", e)))?;
        Ok(())
    }

    fn run_path(&self, session_id: &str, run_id: &str) -> PathBuf {
        self.runs_dir
            .join("runs")
            .join(session_id)
            .join(format!("{}.json", run_id))
    }

    /// Load runs from disk.
    pub fn load(&mut self) -> Result<()> {
        let runs_path = self.runs_dir.join("runs");
        if !runs_path.exists() {
            return Ok(());
        }

        for session_entry in std::fs::read_dir(&runs_path)
            .map_err(|e| Error::State(format!("Failed to read runs dir: {}", e)))?
        {
            let session_entry = session_entry
                .map_err(|e| Error::State(format!("Failed to read session dir: {}", e)))?;
            let session_id = session_entry.file_name().to_string_lossy().to_string();

            for run_entry in std::fs::read_dir(session_entry.path())
                .map_err(|e| Error::State(format!("Failed to read run dir: {}", e)))?
            {
                let run_entry =
                    run_entry.map_err(|e| Error::State(format!("Failed to read run: {}", e)))?;
                let content = std::fs::read_to_string(run_entry.path())
                    .map_err(|e| Error::State(format!("Failed to read run file: {}", e)))?;
                let metadata: RunMetadata = serde_json::from_str(&content)
                    .map_err(|e| Error::State(format!("Failed to parse run: {}", e)))?;

                let run_id = metadata.run_id.clone();
                self.runs
                    .entry(session_id.clone())
                    .or_default()
                    .insert(run_id, metadata);
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_repository_create() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut repo = SessionRepository::new(temp_dir.path().to_path_buf());

        let entry = repo
            .create(
                "session-1",
                "Test Session",
                Some(PathBuf::from("/workspace")),
                Some("gpt-4".to_string()),
                Some("openai".to_string()),
            )
            .unwrap();

        assert_eq!(entry.session_id, "session-1");
        assert_eq!(entry.title, "Test Session");
        assert_eq!(entry.status, SessionStatus::Active);
    }

    #[test]
    fn test_session_repository_get() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut repo = SessionRepository::new(temp_dir.path().to_path_buf());

        repo.create("session-1", "Test", None, None, None).unwrap();
        let entry = repo.get("session-1").unwrap();
        assert_eq!(entry.session_id, "session-1");
    }

    #[test]
    fn test_session_repository_update_status() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut repo = SessionRepository::new(temp_dir.path().to_path_buf());

        repo.create("session-1", "Test", None, None, None).unwrap();
        repo.update_status("session-1", SessionStatus::Completed)
            .unwrap();

        assert_eq!(
            repo.get("session-1").unwrap().status,
            SessionStatus::Completed
        );
    }

    #[test]
    fn test_session_repository_delete() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut repo = SessionRepository::new(temp_dir.path().to_path_buf());

        repo.create("session-1", "Test", None, None, None).unwrap();
        repo.delete("session-1").unwrap();

        assert!(repo.get("session-1").is_none());
    }

    #[test]
    fn test_session_repository_search() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut repo = SessionRepository::new(temp_dir.path().to_path_buf());

        repo.create("session-1", "My Test Session", None, None, None)
            .unwrap();
        repo.create("session-2", "Another Session", None, None, None)
            .unwrap();

        let results = repo.search("test");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].session_id, "session-1");
    }

    #[test]
    fn test_session_repository_list_by_activity() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut repo = SessionRepository::new(temp_dir.path().to_path_buf());

        repo.create("old", "Old", None, None, None).unwrap();
        repo.create("new", "New", None, None, None).unwrap();

        let list = repo.list_by_activity();
        assert_eq!(list[0].session_id, "new");
        assert_eq!(list[1].session_id, "old");
    }

    #[test]
    fn test_run_repository_create() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut repo = RunRepository::new(temp_dir.path().to_path_buf());

        let run = repo
            .create("session-1", "run-1", "openai", "gpt-4")
            .unwrap();
        assert_eq!(run.session_id, "session-1");
        assert_eq!(run.run_id, "run-1");
        assert_eq!(run.status, RunStatus::Started);
    }

    #[test]
    fn test_run_repository_finalize() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut repo = RunRepository::new(temp_dir.path().to_path_buf());

        repo.create("session-1", "run-1", "openai", "gpt-4")
            .unwrap();
        repo.finalize(
            "session-1",
            "run-1",
            10,
            5,
            Some(UsageSummary {
                input_tokens: 1000,
                output_tokens: 500,
                total_tokens: 1500,
                tool_calls: 5,
            }),
        )
        .unwrap();

        let run = repo.get("session-1", "run-1").unwrap();
        assert_eq!(run.status, RunStatus::Completed);
        assert_eq!(run.message_count, 10);
    }

    #[test]
    fn test_run_status_from_str() {
        assert_eq!(RunStatus::from_str("started"), Some(RunStatus::Started));
        assert_eq!(RunStatus::from_str("completed"), Some(RunStatus::Completed));
        assert_eq!(RunStatus::from_str("failed"), Some(RunStatus::Failed));
        assert_eq!(RunStatus::from_str("cancelled"), Some(RunStatus::Cancelled));
        assert_eq!(RunStatus::from_str("unknown"), None);
    }
}
