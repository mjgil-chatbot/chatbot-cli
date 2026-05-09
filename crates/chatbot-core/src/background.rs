use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackgroundTask {
    pub id: String,
    pub command: String,
    pub cwd: String,
    pub status: BackgroundTaskStatus,
    pub started_at: u64,
    pub finished_at: Option<u64>,
    pub exit_code: Option<i32>,
    pub output_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum BackgroundTaskStatus {
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl BackgroundTask {
    pub fn new(id: String, command: String, cwd: String) -> Self {
        Self {
            id,
            command,
            cwd,
            status: BackgroundTaskStatus::Running,
            started_at: current_time(),
            finished_at: None,
            exit_code: None,
            output_path: None,
        }
    }

    pub fn mark_completed(&mut self, exit_code: i32) {
        self.status = BackgroundTaskStatus::Completed;
        self.finished_at = Some(current_time());
        self.exit_code = Some(exit_code);
    }

    pub fn mark_failed(&mut self) {
        self.status = BackgroundTaskStatus::Failed;
        self.finished_at = Some(current_time());
    }

    pub fn mark_cancelled(&mut self) {
        self.status = BackgroundTaskStatus::Cancelled;
        self.finished_at = Some(current_time());
    }

    pub fn duration_secs(&self) -> Option<u64> {
        self.finished_at.map(|finished| finished - self.started_at)
    }
}

pub struct BackgroundManager {
    tasks: HashMap<String, BackgroundTask>,
}

impl BackgroundManager {
    pub fn new() -> Self {
        Self {
            tasks: HashMap::new(),
        }
    }

    pub fn spawn(&mut self, id: String, command: String, cwd: String) -> &BackgroundTask {
        let task = BackgroundTask::new(id.clone(), command, cwd);
        self.tasks.insert(id, task);
        self.tasks.values().last().unwrap()
    }

    pub fn get(&self, id: &str) -> Option<&BackgroundTask> {
        self.tasks.get(id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut BackgroundTask> {
        self.tasks.get_mut(id)
    }

    pub fn list(&self) -> Vec<&BackgroundTask> {
        self.tasks.values().collect()
    }

    pub fn list_running(&self) -> Vec<&BackgroundTask> {
        self.tasks
            .values()
            .filter(|t| t.status == BackgroundTaskStatus::Running)
            .collect()
    }

    pub fn kill(&mut self, id: &str) -> bool {
        if let Some(task) = self.tasks.get_mut(id) {
            task.mark_cancelled();
            true
        } else {
            false
        }
    }

    pub fn remove(&mut self, id: &str) -> Option<BackgroundTask> {
        self.tasks.remove(id)
    }

    pub fn cleanup_completed(&mut self) {
        self.tasks.retain(|_, task| {
            task.status == BackgroundTaskStatus::Running
                || task.status == BackgroundTaskStatus::Failed
        });
    }

    pub fn len(&self) -> usize {
        self.tasks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }
}

impl Default for BackgroundManager {
    fn default() -> Self {
        Self::new()
    }
}

fn current_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_background_manager_new() {
        let manager = BackgroundManager::new();
        assert!(manager.is_empty());
    }

    #[test]
    fn test_spawn_task() {
        let mut manager = BackgroundManager::new();
        let task = manager.spawn(
            "task1".to_string(),
            "echo hello".to_string(),
            "/tmp".to_string(),
        );
        assert_eq!(task.id, "task1");
        assert!(matches!(task.status, BackgroundTaskStatus::Running));
    }

    #[test]
    fn test_get_task() {
        let mut manager = BackgroundManager::new();
        manager.spawn(
            "task1".to_string(),
            "echo hello".to_string(),
            "/tmp".to_string(),
        );
        let task = manager.get("task1");
        assert!(task.is_some());
        assert_eq!(task.unwrap().command, "echo hello");
    }

    #[test]
    fn test_kill_task() {
        let mut manager = BackgroundManager::new();
        manager.spawn(
            "task1".to_string(),
            "sleep 100".to_string(),
            "/tmp".to_string(),
        );
        manager.kill("task1");
        let task = manager.get("task1").unwrap();
        assert!(matches!(task.status, BackgroundTaskStatus::Cancelled));
    }

    #[test]
    fn test_list_running_tasks() {
        let mut manager = BackgroundManager::new();
        manager.spawn(
            "task1".to_string(),
            "sleep 100".to_string(),
            "/tmp".to_string(),
        );
        manager.spawn(
            "task2".to_string(),
            "echo hello".to_string(),
            "/tmp".to_string(),
        );
        manager.get_mut("task1").unwrap().mark_completed(0);
        let running = manager.list_running();
        assert_eq!(running.len(), 1);
        assert_eq!(running[0].id, "task2");
    }

    #[test]
    fn test_task_duration() {
        let mut task = BackgroundTask::new("1".to_string(), "echo".to_string(), "/tmp".to_string());
        assert!(task.duration_secs().is_none());
        task.mark_completed(0);
        assert!(task.duration_secs().is_some());
    }

    #[test]
    fn test_remove_task() {
        let mut manager = BackgroundManager::new();
        manager.spawn("task1".to_string(), "echo".to_string(), "/tmp".to_string());
        let removed = manager.remove("task1");
        assert!(removed.is_some());
        assert!(manager.is_empty());
    }
}
