use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub last_active: DateTime<Utc>,
    pub profile: String,
    pub workspace_root: Option<PathBuf>,
    pub message_count: usize,
    pub tool_call_count: usize,
    pub active: bool,
}

impl Session {
    pub fn new(id: impl Into<String>, name: impl Into<String>, profile: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: id.into(),
            name: name.into(),
            created_at: now,
            last_active: now,
            profile: profile.into(),
            workspace_root: None,
            message_count: 0,
            tool_call_count: 0,
            active: false,
        }
    }

    pub fn with_workspace(mut self, path: PathBuf) -> Self {
        self.workspace_root = Some(path);
        self
    }

    pub fn touch(&mut self) {
        self.last_active = Utc::now();
    }

    pub fn increment_messages(&mut self) {
        self.message_count += 1;
        self.touch();
    }

    pub fn increment_tool_calls(&mut self) {
        self.tool_call_count += 1;
        self.touch();
    }

    pub fn is_active(&self) -> bool {
        self.active
    }
}

pub struct SessionManager {
    sessions: HashMap<String, Session>,
    active_session_id: Option<String>,
    sessions_dir: PathBuf,
}

impl SessionManager {
    pub fn new(sessions_dir: PathBuf) -> Self {
        std::fs::create_dir_all(&sessions_dir).ok();
        Self {
            sessions: HashMap::new(),
            active_session_id: None,
            sessions_dir,
        }
    }

    pub fn create_session(
        &mut self,
        name: impl Into<String>,
        profile: impl Into<String>,
    ) -> Session {
        let id = generate_session_id();
        let mut session = Session::new(id.clone(), name, profile);
        session.active = true;

        if let Some(old_id) = self.active_session_id.take() {
            if let Some(old_session) = self.sessions.get_mut(&old_id) {
                old_session.active = false;
            }
        }

        self.active_session_id = Some(id.clone());
        self.sessions.insert(id.clone(), session.clone());
        self.save_session(&session).ok();
        session
    }

    pub fn get_session(&self, id: &str) -> Option<&Session> {
        self.sessions.get(id)
    }

    pub fn get_session_mut(&mut self, id: &str) -> Option<&mut Session> {
        self.sessions.get_mut(id)
    }

    pub fn get_active_session(&self) -> Option<&Session> {
        self.active_session_id
            .as_ref()
            .and_then(|id| self.sessions.get(id))
    }

    pub fn get_active_session_mut(&mut self) -> Option<&mut Session> {
        if let Some(ref id) = self.active_session_id {
            self.sessions.get_mut(id)
        } else {
            None
        }
    }

    pub fn switch_to_session(&mut self, id: &str) -> bool {
        if !self.sessions.contains_key(id) {
            return false;
        }

        if let Some(old_id) = self.active_session_id.take() {
            if let Some(old_session) = self.sessions.get_mut(&old_id) {
                old_session.active = false;
            }
        }

        self.active_session_id = Some(id.to_string());
        if let Some(session) = self.sessions.get_mut(id) {
            session.active = true;
            session.touch();
        }

        true
    }

    pub fn list_sessions(&self) -> Vec<&Session> {
        let mut sessions: Vec<&Session> = self.sessions.values().collect();
        sessions.sort_by(|a, b| b.last_active.cmp(&a.last_active));
        sessions
    }

    pub fn delete_session(&mut self, id: &str) -> bool {
        if self.sessions.len() <= 1 {
            return false;
        }

        let removed = self.sessions.remove(id).is_some();
        if removed && self.active_session_id.as_deref() == Some(id) {
            self.active_session_id = self.sessions.keys().next().cloned();
            if let Some(new_active) = self.active_session_id.clone() {
                if let Some(session) = self.sessions.get_mut(&new_active) {
                    session.active = true;
                }
            }
        }
        removed
    }

    pub fn rename_session(&mut self, id: &str, new_name: &str) -> bool {
        if let Some(session) = self.sessions.get_mut(id) {
            session.name = new_name.to_string();
            let session_clone = session.clone();
            let _ = session_clone;
            self.save_session(&session_clone).ok();
            true
        } else {
            false
        }
    }

    pub fn cleanup_old_sessions(&mut self, max_sessions: usize) {
        if self.sessions.len() <= max_sessions {
            return;
        }

        let mut session_ids: Vec<_> = self
            .sessions
            .iter()
            .filter(|(_, s)| !s.active)
            .map(|(id, _)| id.clone())
            .collect();
        session_ids.sort_by(|a, b| {
            let s_a = self.sessions.get(a).unwrap();
            let s_b = self.sessions.get(b).unwrap();
            s_b.last_active.cmp(&s_a.last_active)
        });

        while self.sessions.len() > max_sessions {
            if let Some(id) = session_ids.pop() {
                self.sessions.remove(&id);
            }
        }
    }

    fn save_session(&self, session: &Session) -> std::io::Result<()> {
        let path = self.sessions_dir.join(format!("{}.json", session.id));
        let content = serde_json::to_string_pretty(session)?;
        std::fs::write(path, content)
    }

    pub fn load_sessions(&mut self) -> std::io::Result<()> {
        if !self.sessions_dir.exists() {
            return Ok(());
        }

        for entry in std::fs::read_dir(&self.sessions_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                let content = std::fs::read_to_string(&path)?;
                if let Ok(session) = serde_json::from_str::<Session>(&content) {
                    if session.active {
                        self.active_session_id = Some(session.id.clone());
                    }
                    self.sessions.insert(session.id.clone(), session);
                }
            }
        }
        Ok(())
    }
}

impl Default for SessionManager {
    fn default() -> Self {
        let sessions_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("chatbot-cli")
            .join("sessions");
        Self::new(sessions_dir)
    }
}

fn generate_session_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("session_{}_{}", duration.as_secs(), rand_u32())
}

fn rand_u32() -> u32 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    RandomState::new().build_hasher().finish() as u32
}

mod dirs {
    use std::path::PathBuf;

    pub fn data_local_dir() -> Option<PathBuf> {
        std::env::var("LOCALAPPDATA")
            .ok()
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var("HOME")
                    .ok()
                    .map(|h| PathBuf::from(h).join(".local/share"))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_new() {
        let session = Session::new("test-id", "Test Session", "default");
        assert_eq!(session.id, "test-id");
        assert_eq!(session.name, "Test Session");
        assert_eq!(session.profile, "default");
        assert!(!session.active);
        assert_eq!(session.message_count, 0);
    }

    #[test]
    fn test_session_with_workspace() {
        let session =
            Session::new("test", "test", "default").with_workspace(PathBuf::from("/tmp/test"));
        assert!(session.workspace_root.is_some());
    }

    #[test]
    fn test_session_touch() {
        let mut session = Session::new("test", "test", "default");
        let old = session.last_active;
        std::thread::sleep(std::time::Duration::from_millis(10));
        session.touch();
        assert!(session.last_active > old);
    }

    #[test]
    fn test_session_increment_counters() {
        let mut session = Session::new("test", "test", "default");
        session.increment_messages();
        session.increment_tool_calls();
        assert_eq!(session.message_count, 1);
        assert_eq!(session.tool_call_count, 1);
    }

    #[test]
    fn test_session_manager_new() {
        let temp_dir = tempfile::tempdir().unwrap();
        let manager = SessionManager::new(temp_dir.path().to_path_buf());
        assert!(manager.list_sessions().is_empty());
    }

    #[test]
    fn test_create_session() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut manager = SessionManager::new(temp_dir.path().to_path_buf());
        let session = manager.create_session("My Session", "work");
        assert_eq!(session.name, "My Session");
        assert!(session.active);
        assert_eq!(manager.list_sessions().len(), 1);
    }

    #[test]
    fn test_switch_session() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut manager = SessionManager::new(temp_dir.path().to_path_buf());
        let s1 = manager.create_session("Session 1", "default");
        let s2_id = manager.create_session("Session 2", "work").id;
        // s2 is active after creation (most recent session)
        assert!(manager.get_active_session().unwrap().id == s2_id);

        manager.switch_to_session(&s1.id);
        let active = manager.get_active_session().unwrap();
        assert_eq!(active.id, s1.id);
    }

    #[test]
    fn test_delete_session() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut manager = SessionManager::new(temp_dir.path().to_path_buf());
        let s1 = manager.create_session("Session 1", "default");
        let _ = manager.create_session("Session 2", "work");

        assert!(manager.delete_session(&s1.id));
        assert_eq!(manager.list_sessions().len(), 1);

        assert!(!manager.delete_session(&s1.id));
    }

    #[test]
    fn test_rename_session() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut manager = SessionManager::new(temp_dir.path().to_path_buf());
        let session = manager.create_session("Original", "default");
        assert!(manager.rename_session(&session.id, "New Name"));
        assert_eq!(manager.get_session(&session.id).unwrap().name, "New Name");
    }
}
