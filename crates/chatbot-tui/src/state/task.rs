use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

/// Store for managing tasks
pub struct TaskStore {
    directory: PathBuf,
    tasks: HashMap<String, TaskEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskEntry {
    pub task_id: String,
    pub command: String,
    pub cwd: PathBuf,
    pub status: TaskStatus,
    pub output_path: Option<PathBuf>,
    pub owning_session: String,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl TaskStore {
    pub fn new(directory: PathBuf) -> Self {
        fs::create_dir_all(&directory).ok();
        Self {
            directory,
            tasks: HashMap::new(),
        }
    }

    pub fn save_task(&self, task: &TaskEntry) -> std::io::Result<()> {
        let path = self.directory.join(format!("{}.json", task.task_id));
        let content = serde_json::to_string_pretty(task)?;
        fs::write(path, content)
    }

    pub fn load_task(&self, task_id: &str) -> std::io::Result<Option<TaskEntry>> {
        let path = self.directory.join(format!("{}.json", task_id));
        if !path.exists() {
            return Ok(None);
        }
        let content = fs::read_to_string(&path)?;
        let task = serde_json::from_str(&content)?;
        Ok(Some(task))
    }

    pub fn load_all(&mut self) -> std::io::Result<()> {
        if !self.directory.exists() {
            return Ok(());
        }

        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(content) = fs::read_to_string(&path) {
                    if let Ok(task) = serde_json::from_str::<TaskEntry>(&content) {
                        self.tasks.insert(task.task_id.clone(), task);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn list_by_session(&self, session_id: &str) -> Vec<&TaskEntry> {
        self.tasks
            .values()
            .filter(|t| t.owning_session == session_id)
            .collect()
    }

    pub fn list_by_status(&self, status: TaskStatus) -> Vec<&TaskEntry> {
        self.tasks.values().filter(|t| t.status == status).collect()
    }
}
