//! Checkpoint management with git snapshot support.
//!
//! Provides high-level checkpoint creation with automatic git shadow snapshots.

use crate::checkpoint::CheckpointStore;
use crate::error::Result;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// CheckpointManager provides checkpoint creation with git shadow snapshots.
pub struct CheckpointManager {
    store: CheckpointStore,
    workspace_root: PathBuf,
}

impl CheckpointManager {
    /// Create a new checkpoint manager.
    pub fn new(checkpoint_dir: PathBuf, workspace_root: PathBuf) -> Self {
        Self {
            store: CheckpointStore::new(checkpoint_dir),
            workspace_root,
        }
    }

    /// Create a checkpoint before a mutation with optional git snapshot.
    pub fn create_checkpoint(
        &self,
        session_id: &str,
        tool_call: &str,
        affected_files: Vec<String>,
        description: &str,
        create_git_snapshot: bool,
    ) -> Result<String> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        // Use timestamp with a counter to ensure uniqueness
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let counter = COUNTER.fetch_add(1, Ordering::SeqCst);

        let checkpoint_id = format!("ckpt_{}_{}_{}", session_id, timestamp, counter);

        // Capture file contents if there are affected files
        let mut files_snapshot: Vec<(String, String)> = Vec::new();
        for file_path in &affected_files {
            let full_path = self.workspace_root.join(file_path);
            if full_path.exists() && full_path.is_file() {
                if let Ok(content) = std::fs::read_to_string(&full_path) {
                    files_snapshot.push((file_path.clone(), content));
                }
            }
        }

        // Create the checkpoint
        let metadata = crate::checkpoint::CheckpointMetadata {
            id: checkpoint_id.clone(),
            session_id: session_id.to_string(),
            created_at: timestamp,
            tool_call: tool_call.to_string(),
            affected_files: affected_files.clone(),
            description: description.to_string(),
            restore_status: None,
        };

        let files_refs: Vec<(&str, &str)> = files_snapshot
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();

        self.store.create_checkpoint(&metadata, &files_refs)?;

        // Create git snapshot if requested
        if create_git_snapshot {
            self.create_git_snapshot(&checkpoint_id)?;
        }

        Ok(checkpoint_id)
    }

    /// Create a git shadow snapshot of the current state.
    fn create_git_snapshot(&self, checkpoint_id: &str) -> Result<()> {
        // Check if we're in a git repo
        let git_status = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(&self.workspace_root)
            .output();

        if let Ok(status) = git_status {
            if !status.stdout.is_empty() {
                // We have uncommitted changes, create a stash-like snapshot
                self.create_git_shadow_snapshot(checkpoint_id)?;
            }
        }

        Ok(())
    }

    fn create_git_shadow_snapshot(&self, checkpoint_id: &str) -> Result<()> {
        // Create a commit with the current state
        let checkpoint_path = self.store.checkpoint_dir().join(checkpoint_id);

        // Run git add -A and git stash
        let add_result = Command::new("git")
            .args(["add", "-A"])
            .current_dir(&self.workspace_root)
            .output();

        if let Ok(add_output) = add_result {
            if !add_output.status.success() {
                return Ok(()); // Git add failed, skip snapshot
            }
        }

        // Create a commit with a descriptive message
        let commit_message = format!("Checkpoint: {}", checkpoint_id);
        let commit_result = Command::new("git")
            .args(["commit", "-m", &commit_message, "--allow-empty"])
            .current_dir(&self.workspace_root)
            .output();

        if let Ok(commit_output) = commit_result {
            if commit_output.status.success() {
                // Get the commit hash
                if let Ok(hash_output) = Command::new("git")
                    .args(["rev-parse", "HEAD"])
                    .current_dir(&self.workspace_root)
                    .output()
                {
                    let commit_hash = String::from_utf8_lossy(&hash_output.stdout);
                    // Store the commit hash in a file within the checkpoint
                    let hash_file = checkpoint_path.join("git_commit.txt");
                    let _ = std::fs::write(&hash_file, commit_hash.trim());
                }
            }
        }

        Ok(())
    }

    /// List all checkpoints for a session.
    pub fn list_session_checkpoints(
        &self,
        session_id: &str,
    ) -> Result<Vec<crate::checkpoint::CheckpointMetadata>> {
        let all_checkpoints = self.store.list_checkpoints()?;
        Ok(all_checkpoints
            .into_iter()
            .filter(|c| c.session_id == session_id)
            .collect())
    }

    /// Restore files from a checkpoint.
    pub fn restore_checkpoint(&self, checkpoint_id: &str) -> Result<Vec<String>> {
        self.store
            .restore_checkpoint(checkpoint_id, &self.workspace_root)
    }

    /// Delete a checkpoint.
    pub fn delete_checkpoint(&self, checkpoint_id: &str) -> Result<()> {
        self.store.delete_checkpoint(checkpoint_id)
    }

    /// Get checkpoint metadata.
    pub fn get_checkpoint(
        &self,
        checkpoint_id: &str,
    ) -> Result<crate::checkpoint::CheckpointMetadata> {
        self.store.get_checkpoint_metadata(checkpoint_id)
    }

    /// Get the store reference for direct access.
    pub fn store(&self) -> &CheckpointStore {
        &self.store
    }
}

impl Default for CheckpointManager {
    fn default() -> Self {
        Self {
            store: CheckpointStore::default(),
            workspace_root: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_checkpoint_manager_create() {
        let temp = TempDir::new().unwrap();
        let manager = CheckpointManager::new(
            temp.path().join("checkpoints"),
            temp.path().join("workspace"),
        );

        // Create the workspace directory
        std::fs::create_dir_all(temp.path().join("workspace")).unwrap();

        let result = manager.create_checkpoint(
            "session-1",
            "WriteFile",
            vec!["test.txt".to_string()],
            "Test checkpoint",
            false, // Don't create git snapshot in test
        );

        assert!(result.is_ok());
        let checkpoint_id = result.unwrap();
        assert!(checkpoint_id.starts_with("ckpt_session-1_"));
    }

    #[test]
    fn test_checkpoint_manager_list_session() {
        let temp = TempDir::new().unwrap();
        let manager = CheckpointManager::new(
            temp.path().join("checkpoints"),
            temp.path().join("workspace"),
        );

        std::fs::create_dir_all(temp.path().join("workspace")).unwrap();

        // Create multiple checkpoints
        manager
            .create_checkpoint("session-x", "WriteFile", vec![], "Checkpoint 1", false)
            .unwrap();

        manager
            .create_checkpoint("session-x", "WriteFile", vec![], "Checkpoint 2", false)
            .unwrap();

        // Create one for different session
        manager
            .create_checkpoint("session-y", "WriteFile", vec![], "Different session", false)
            .unwrap();

        let checkpoints = manager.list_session_checkpoints("session-x").unwrap();
        assert_eq!(checkpoints.len(), 2);
    }

    #[test]
    fn test_checkpoint_manager_restore() {
        let temp = TempDir::new().unwrap();
        let workspace = temp.path().join("workspace");
        std::fs::create_dir_all(&workspace).unwrap();

        // Create a file
        std::fs::write(workspace.join("test.txt"), "original content").unwrap();

        let manager = CheckpointManager::new(temp.path().join("checkpoints"), workspace.clone());

        // Create checkpoint
        let checkpoint_id = manager
            .create_checkpoint(
                "session-1",
                "WriteFile",
                vec!["test.txt".to_string()],
                "Before modification",
                false,
            )
            .unwrap();

        // Modify the file
        std::fs::write(workspace.join("test.txt"), "modified content").unwrap();
        assert_eq!(
            std::fs::read_to_string(workspace.join("test.txt")).unwrap(),
            "modified content"
        );

        // Restore
        let restored = manager.restore_checkpoint(&checkpoint_id).unwrap();

        // Verify that test.txt was restored (the path may be full or relative)
        let has_test_file = restored.iter().any(|p| p.ends_with("test.txt"));
        assert!(
            has_test_file,
            "Expected test.txt to be in restored files, got {:?}",
            restored
        );

        // Verify content is restored
        assert_eq!(
            std::fs::read_to_string(workspace.join("test.txt")).unwrap(),
            "original content"
        );
    }
}
