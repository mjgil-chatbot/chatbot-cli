use directories::ProjectDirs;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct AppDirs {
    pub config: PathBuf,
    pub sessions: PathBuf,
    pub checkpoints: PathBuf,
    pub logs: PathBuf,
    pub skills: PathBuf,
    pub agents: PathBuf,
    pub mcp: PathBuf,
    pub cache: PathBuf,
    pub credentials: PathBuf,
}

impl AppDirs {
    pub fn new() -> Result<Self, AppDirsError> {
        let proj_dirs =
            ProjectDirs::from("com", "chatbot-cli", "chatbot-cli").ok_or_else(|| {
                AppDirsError::ProjectDirs("Could not determine project directories".to_string())
            })?;

        let base = proj_dirs.data_dir();

        let dirs = Self {
            config: base.join("config.toml"),
            sessions: base.join("sessions"),
            checkpoints: base.join("checkpoints"),
            logs: base.join("logs"),
            skills: base.join("skills"),
            agents: base.join("agents"),
            mcp: base.join("mcp.json"),
            cache: base.join("cache"),
            credentials: base.join("credentials"),
        };

        Ok(dirs)
    }

    pub fn ensure_dirs(&self) -> Result<(), AppDirsError> {
        let dirs_to_create = [
            &self.sessions,
            &self.session_index_dir(),
            &self.transcripts_dir(),
            &self.checkpoints,
            &self.logs,
            &self.skills,
            &self.agents,
            &self.cache,
            &self.credentials,
        ];

        for dir in dirs_to_create {
            if !dir.exists() {
                fs::create_dir_all(dir)
                    .map_err(|e| AppDirsError::Create(dir.clone(), e.to_string()))?;
            }
        }

        Ok(())
    }

    pub fn session_path(&self, session_id: &str) -> PathBuf {
        self.transcripts_dir().join(format!("{}.jsonl", session_id))
    }

    pub fn session_index_dir(&self) -> PathBuf {
        self.sessions.join("index")
    }

    pub fn transcripts_dir(&self) -> PathBuf {
        self.sessions.join("transcripts")
    }

    pub fn session_handles_root(&self) -> PathBuf {
        self.sessions.clone()
    }

    pub fn checkpoint_path(&self, checkpoint_id: &str) -> PathBuf {
        self.checkpoints.join(checkpoint_id)
    }

    pub fn checkpoint_index_path(&self) -> PathBuf {
        self.cache.join("checkpoint_index.json")
    }

    pub fn task_path(&self, task_id: &str) -> PathBuf {
        self.cache.join("tasks").join(format!("{}.jsonl", task_id))
    }

    pub fn state_dir(&self) -> PathBuf {
        self.cache
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| {
                ProjectDirs::from("com", "chatbot-cli", "chatbot-cli")
                    .map(|d| d.data_dir().to_path_buf())
                    .unwrap_or_else(|| PathBuf::from("."))
            })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AppDirsError {
    #[error("Failed to get project directories: {0}")]
    ProjectDirs(String),

    #[error("Failed to create directory {0}: {1}")]
    Create(PathBuf, String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_dirs_creation() {
        let dirs = AppDirs::new().unwrap();
        assert!(dirs.sessions.exists() || dirs.sessions.to_str().unwrap().contains("chatbot-cli"));
        assert!(
            dirs.checkpoints.exists() || dirs.checkpoints.to_str().unwrap().contains("chatbot-cli")
        );
    }

    #[test]
    fn test_session_path() {
        let dirs = AppDirs::new().unwrap();
        let path = dirs.session_path("abc123");
        assert!(path.to_str().unwrap().contains("abc123"));
        assert!(path.to_str().unwrap().contains("transcripts"));
    }

    #[test]
    fn test_checkpoint_path() {
        let dirs = AppDirs::new().unwrap();
        let path = dirs.checkpoint_path("cp-456");
        assert!(path.to_str().unwrap().contains("cp-456"));
    }

    #[test]
    fn test_task_path() {
        let dirs = AppDirs::new().unwrap();
        let path = dirs.task_path("task-789");
        assert!(path.to_str().unwrap().contains("task-789"));
    }
}
