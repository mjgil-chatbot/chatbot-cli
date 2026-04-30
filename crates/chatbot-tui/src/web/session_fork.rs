use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionFork {
    pub original_session_id: String,
    pub forked_session_id: String,
    pub fork_point: String,
    pub created_at: DateTime<Utc>,
}

impl SessionFork {
    pub fn new(original_id: &str, forked_id: &str, fork_point: &str) -> Self {
        Self {
            original_session_id: original_id.to_string(),
            forked_session_id: forked_id.to_string(),
            fork_point: fork_point.to_string(),
            created_at: Utc::now(),
        }
    }
}

pub struct SessionForkManager {
    forks: Arc<RwLock<HashMap<String, SessionFork>>>,
}

impl SessionForkManager {
    pub fn new() -> Self {
        Self {
            forks: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn create_fork(
        &self,
        original_id: &str,
        forked_id: &str,
        fork_point: &str,
    ) -> SessionFork {
        let fork = SessionFork::new(original_id, forked_id, fork_point);
        let mut forks = self.forks.write().await;
        forks.insert(forked_id.to_string(), fork.clone());
        fork
    }

    pub async fn get_fork(&self, forked_id: &str) -> Option<SessionFork> {
        let forks = self.forks.read().await;
        forks.get(forked_id).cloned()
    }

    pub async fn list_forks(&self, original_id: &str) -> Vec<SessionFork> {
        let forks = self.forks.read().await;
        forks
            .values()
            .filter(|f| f.original_session_id == original_id)
            .cloned()
            .collect()
    }
}

impl Default for SessionForkManager {
    fn default() -> Self {
        Self::new()
    }
}