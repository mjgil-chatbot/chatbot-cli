use std::path::{Path, PathBuf};

use chatbot_state::{SessionIndex, SessionIndexEntry, TranscriptStore};

use crate::app_dirs::AppDirs;
use crate::error::{Error, Result};

pub struct SessionResumer {
    session_id: Option<String>,
    resume_last: bool,
    workspace: Option<PathBuf>,
    app_dirs: AppDirs,
}

impl SessionResumer {
    pub fn new(session_id: Option<String>, resume_last: bool) -> Result<Self> {
        let workspace = std::env::current_dir().ok();
        let app_dirs = AppDirs::new().map_err(|e| Error::Config(e.to_string()))?;
        Ok(Self {
            session_id,
            resume_last,
            workspace,
            app_dirs,
        })
    }

    #[cfg(test)]
    pub fn with_dirs(
        session_id: Option<String>,
        resume_last: bool,
        app_dirs: AppDirs,
        workspace: Option<PathBuf>,
    ) -> Self {
        Self {
            session_id,
            resume_last,
            workspace,
            app_dirs,
        }
    }

    pub fn resume(&self) -> Result<SessionResumeResult> {
        let target_id = self.determine_session_id()?;

        let index = self.load_session_index()?;
        let entry = index.get(&target_id);

        let workspace_compatible =
            self.validate_workspace_compatibility_internal(&target_id, entry);
        if !workspace_compatible {
            return Err(Error::Cli(format!(
                "Workspace mismatch for session: {}",
                target_id
            )));
        }

        let session_path = self.app_dirs.session_path(&target_id);
        if !session_path.exists() {
            return Err(Error::Cli(format!(
                "Session file not found: {}",
                session_path.display()
            )));
        }

        let transcript_length = self.count_transcript_entries(&session_path)?;

        let result = SessionResumeResult {
            session_id: target_id,
            status: ResumeStatus::Success,
            transcript_length,
            workspace_compatible: true,
        };

        Ok(result)
    }

    fn load_session_index(&self) -> Result<SessionIndex> {
        let mut index = SessionIndex::new(self.app_dirs.session_index_dir());
        index.load().map_err(|e| Error::Cli(e.to_string()))?;
        Ok(index)
    }

    fn determine_session_id(&self) -> Result<String> {
        if self.resume_last {
            let mut index = SessionIndex::new(self.app_dirs.session_index_dir());
            index
                .load()
                .map_err(|e| Error::Cli(format!("Failed to load session index: {}", e)))?;

            if let Some(ref ws) = self.workspace {
                if let Some(entry) = index.newest_for_workspace(ws) {
                    return Ok(entry.session_id.clone());
                }
            }

            if let Some(entry) = index.newest_session() {
                return Ok(entry.session_id.clone());
            }

            return Err(Error::Cli("No sessions found".to_string()));
        }

        if let Some(ref id) = self.session_id {
            return Ok(id.clone());
        }

        Err(Error::Cli(
            "No session ID provided and --last not specified".to_string(),
        ))
    }

    fn validate_workspace_compatibility_internal(
        &self,
        _session_id: &str,
        entry: Option<&SessionIndexEntry>,
    ) -> bool {
        let Some(ref current_workspace) = self.workspace else {
            return true;
        };

        let Some(session_entry) = entry else {
            return true;
        };

        let Some(ref session_workspace) = session_entry.workspace else {
            return true;
        };

        session_workspace == current_workspace
    }

    fn count_transcript_entries(&self, session_path: &Path) -> Result<usize> {
        let store = TranscriptStore::new(session_path.to_path_buf())
            .map_err(|e| Error::Cli(format!("Failed to open transcript: {}", e)))?;
        store
            .count_events()
            .map_err(|e| Error::Cli(format!("Failed to count transcript entries: {}", e)))
    }

    pub fn validate_workspace_compatibility(&self, session_id: &str) -> bool {
        let mut index = SessionIndex::new(self.app_dirs.session_index_dir());
        if index.load().is_err() {
            return false;
        }

        let entry = index.get(session_id);
        self.validate_workspace_compatibility_internal(session_id, entry)
    }
}

#[derive(Debug, Clone)]
pub struct SessionResumeResult {
    pub session_id: String,
    pub status: ResumeStatus,
    pub transcript_length: usize,
    pub workspace_compatible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResumeStatus {
    Success,
    SessionNotFound,
    TranscriptCorrupted,
    WorkspaceMismatch,
    Incompatible,
}

pub fn execute_resume(session_id: Option<&str>, last: bool) -> i32 {
    let resumer = match SessionResumer::new(session_id.map(String::from), last) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Resume failed: {}", e);
            return 1;
        }
    };
    match resumer.resume() {
        Ok(result) => {
            if result.workspace_compatible {
                0
            } else {
                eprintln!("Warning: Workspace may not be fully compatible");
                0
            }
        }
        Err(e) => {
            eprintln!("Resume failed: {}", e);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chatbot_state::{SessionIndexEntry, SessionStatus, TranscriptEvent};

    pub struct TestAppDirs {
        base: PathBuf,
    }

    impl TestAppDirs {
        pub fn new(base: PathBuf) -> Self {
            let dirs = Self { base };
            std::fs::create_dir_all(dirs.sessions().join("transcripts")).unwrap();
            dirs
        }

        pub fn sessions(&self) -> PathBuf {
            self.base.join("sessions")
        }

        pub fn session_path(&self, session_id: &str) -> PathBuf {
            self.sessions()
                .join("transcripts")
                .join(format!("{}.jsonl", session_id))
        }
    }

    fn create_test_session(test_dirs: &TestAppDirs, session_id: &str) {
        std::fs::create_dir_all(test_dirs.sessions()).unwrap();

        let mut index = SessionIndex::new(test_dirs.sessions().join("index"));
        let entry = SessionIndexEntry {
            session_id: session_id.to_string(),
            workspace: Some(test_dirs.base.clone()),
            title: "Test Session".to_string(),
            timestamp: chrono::Utc::now(),
            last_activity: chrono::Utc::now(),
            model: Some("test-model".to_string()),
            provider: None,
            status: SessionStatus::Active,
            tags: vec![],
            message_count: 0,
            tool_call_count: 0,
        };
        index.upsert(entry);
        index.save().unwrap();

        let transcript_path = test_dirs.session_path(session_id);
        let store = TranscriptStore::new(transcript_path).unwrap();
        store.open().unwrap();
        store
            .append(&TranscriptEvent::message("user", "Hello"))
            .unwrap();
        store
            .append(&TranscriptEvent::message("assistant", "Hi there"))
            .unwrap();
    }

    fn to_app_dirs(test_dirs: &TestAppDirs) -> AppDirs {
        AppDirs {
            config: test_dirs.base.join("config.toml"),
            sessions: test_dirs.sessions(),
            checkpoints: test_dirs.base.join("checkpoints"),
            logs: test_dirs.base.join("logs"),
            skills: test_dirs.base.join("skills"),
            agents: test_dirs.base.join("agents"),
            mcp: test_dirs.base.join("mcp.json"),
            cache: test_dirs.base.join("cache"),
            credentials: test_dirs.base.join("credentials"),
        }
    }

    #[test]
    fn test_resume_with_explicit_id() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_dirs = TestAppDirs::new(temp_dir.path().to_path_buf());
        create_test_session(&test_dirs, "explicit-session");

        let app_dirs = to_app_dirs(&test_dirs);
        let resumer = SessionResumer::with_dirs(
            Some("explicit-session".to_string()),
            false,
            app_dirs,
            Some(temp_dir.path().to_path_buf()),
        );
        let result = resumer.resume().unwrap();

        assert_eq!(result.session_id, "explicit-session");
        assert_eq!(result.status, ResumeStatus::Success);
        assert_eq!(result.transcript_length, 2);
        assert!(result.workspace_compatible);
    }

    #[test]
    fn test_resume_with_missing_session() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_dirs = TestAppDirs::new(temp_dir.path().to_path_buf());
        std::fs::create_dir_all(test_dirs.sessions()).unwrap();
        let index = SessionIndex::new(test_dirs.sessions().join("index"));
        index.save().unwrap();

        let app_dirs = to_app_dirs(&test_dirs);
        let resumer = SessionResumer::with_dirs(
            Some("nonexistent-session".to_string()),
            false,
            app_dirs,
            None,
        );
        let result = resumer.resume();
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(
            format!("{}", err).contains("Session file not found"),
            "Expected 'Session file not found' error, got: {}",
            err
        );
    }

    #[test]
    fn test_resume_last_with_no_sessions() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_dirs = TestAppDirs::new(temp_dir.path().to_path_buf());
        std::fs::create_dir_all(test_dirs.sessions()).unwrap();
        let index = SessionIndex::new(test_dirs.sessions().join("index"));
        index.save().unwrap();

        let app_dirs = to_app_dirs(&test_dirs);
        let resumer = SessionResumer::with_dirs(None, true, app_dirs, None);
        let result = resumer.resume();
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(
            format!("{}", err).contains("No sessions found"),
            "Expected 'No sessions found' error, got: {}",
            err
        );
    }

    #[test]
    fn test_resume_last_resolves_newest_session() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_dirs = TestAppDirs::new(temp_dir.path().to_path_buf());
        std::fs::create_dir_all(test_dirs.sessions()).unwrap();

        let older = chrono::Utc::now() - chrono::Duration::hours(1);
        let mut index = SessionIndex::new(test_dirs.sessions().join("index"));
        index.upsert(SessionIndexEntry {
            session_id: "old-session".to_string(),
            workspace: Some(temp_dir.path().to_path_buf()),
            title: "Old Session".to_string(),
            timestamp: older,
            last_activity: older,
            model: None,
            provider: None,
            status: SessionStatus::Idle,
            tags: vec![],
            message_count: 0,
            tool_call_count: 0,
        });
        index.save().unwrap();

        let transcript_old = test_dirs.session_path("old-session");
        std::fs::write(&transcript_old, "").ok();

        let newer = chrono::Utc::now();
        let mut index = SessionIndex::new(test_dirs.sessions().join("index"));
        index.upsert(SessionIndexEntry {
            session_id: "new-session".to_string(),
            workspace: Some(temp_dir.path().to_path_buf()),
            title: "New Session".to_string(),
            timestamp: newer,
            last_activity: newer,
            model: None,
            provider: None,
            status: SessionStatus::Active,
            tags: vec![],
            message_count: 0,
            tool_call_count: 0,
        });
        index.save().unwrap();

        let transcript_new = test_dirs.session_path("new-session");
        let store = TranscriptStore::new(transcript_new).unwrap();
        store.open().unwrap();
        store
            .append(&TranscriptEvent::message("user", "Test message"))
            .unwrap();
        drop(store);

        let app_dirs = to_app_dirs(&test_dirs);
        let resumer =
            SessionResumer::with_dirs(None, true, app_dirs, Some(temp_dir.path().to_path_buf()));
        let result = resumer.resume().unwrap();
        assert_eq!(result.session_id, "new-session");
        assert_eq!(result.transcript_length, 1);
    }

    #[test]
    fn test_workspace_mismatch_returns_honest_error() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_dirs = TestAppDirs::new(temp_dir.path().to_path_buf());
        std::fs::create_dir_all(test_dirs.sessions()).unwrap();

        let different_workspace = PathBuf::from("/different/workspace");
        let mut index = SessionIndex::new(test_dirs.sessions().join("index"));
        index.upsert(SessionIndexEntry {
            session_id: "workspace-session".to_string(),
            workspace: Some(different_workspace),
            title: "Other Workspace".to_string(),
            timestamp: chrono::Utc::now(),
            last_activity: chrono::Utc::now(),
            model: None,
            provider: None,
            status: SessionStatus::Active,
            tags: vec![],
            message_count: 0,
            tool_call_count: 0,
        });
        index.save().unwrap();

        let transcript_path = test_dirs.session_path("workspace-session");
        std::fs::write(&transcript_path, "").ok();

        let app_dirs = to_app_dirs(&test_dirs);
        let current_workspace = PathBuf::from("/current/workspace");
        let resumer = SessionResumer::with_dirs(
            Some("workspace-session".to_string()),
            false,
            app_dirs,
            Some(current_workspace),
        );
        let result = resumer.resume();
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(
            format!("{}", err).contains("Workspace mismatch"),
            "Expected workspace mismatch error, got: {}",
            err
        );
    }

    #[test]
    fn test_transcript_count_from_stored_jsonl() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_dirs = TestAppDirs::new(temp_dir.path().to_path_buf());
        std::fs::create_dir_all(test_dirs.sessions()).unwrap();

        let mut index = SessionIndex::new(test_dirs.sessions().join("index"));
        index.upsert(SessionIndexEntry {
            session_id: "count-test".to_string(),
            workspace: Some(temp_dir.path().to_path_buf()),
            title: "Count Test".to_string(),
            timestamp: chrono::Utc::now(),
            last_activity: chrono::Utc::now(),
            model: None,
            provider: None,
            status: SessionStatus::Active,
            tags: vec![],
            message_count: 0,
            tool_call_count: 0,
        });
        index.save().unwrap();

        let transcript_path = test_dirs.session_path("count-test");
        let store = TranscriptStore::new(transcript_path).unwrap();
        store.open().unwrap();
        store
            .append(&TranscriptEvent::message("user", "First"))
            .unwrap();
        store
            .append(&TranscriptEvent::message("assistant", "Second"))
            .unwrap();
        store.append(&TranscriptEvent::usage(100, 50, 150)).unwrap();
        store
            .append(&TranscriptEvent::message("user", "Third"))
            .unwrap();
        drop(store);

        let app_dirs = to_app_dirs(&test_dirs);
        let resumer = SessionResumer::with_dirs(
            Some("count-test".to_string()),
            false,
            app_dirs,
            Some(temp_dir.path().to_path_buf()),
        );
        let result = resumer.resume().unwrap();
        assert_eq!(result.transcript_length, 4);
    }

    #[test]
    fn test_resume_status_variants() {
        assert_eq!(ResumeStatus::Success, ResumeStatus::Success);
        assert_eq!(ResumeStatus::SessionNotFound, ResumeStatus::SessionNotFound);
        assert_eq!(
            ResumeStatus::TranscriptCorrupted,
            ResumeStatus::TranscriptCorrupted
        );
        assert_eq!(
            ResumeStatus::WorkspaceMismatch,
            ResumeStatus::WorkspaceMismatch
        );
        assert_eq!(ResumeStatus::Incompatible, ResumeStatus::Incompatible);
    }

    #[test]
    fn test_session_resumer_last_flag_new() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_dirs = TestAppDirs::new(temp_dir.path().to_path_buf());
        let app_dirs = to_app_dirs(&test_dirs);
        let resumer = SessionResumer::with_dirs(None, true, app_dirs, None);
        assert!(resumer.resume_last);
    }

    #[test]
    fn test_session_resumer_with_id() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_dirs = TestAppDirs::new(temp_dir.path().to_path_buf());
        let app_dirs = to_app_dirs(&test_dirs);
        let resumer = SessionResumer::with_dirs(Some("test-id".to_string()), false, app_dirs, None);
        assert!(!resumer.resume_last);
    }

    #[test]
    fn test_execute_resume_no_id_no_last() {
        let result = execute_resume(None, false);
        assert_eq!(result, 1);
    }
}
