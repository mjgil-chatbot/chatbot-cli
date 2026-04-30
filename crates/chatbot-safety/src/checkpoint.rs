use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointMetadata {
    pub id: String,
    pub session_id: String,
    pub created_at: u64,
    pub tool_call: String,
    pub affected_files: Vec<String>,
    pub description: String,
    pub restore_status: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CheckpointStore {
    checkpoint_dir: PathBuf,
    max_checkpoints: usize,
}

impl CheckpointStore {
    pub fn new(checkpoint_dir: PathBuf) -> Self {
        Self {
            checkpoint_dir,
            max_checkpoints: 100,
        }
    }

    pub fn with_max_checkpoints(mut self, max: usize) -> Self {
        self.max_checkpoints = max;
        self
    }

    pub fn checkpoint_dir(&self) -> &PathBuf {
        &self.checkpoint_dir
    }

    pub fn create_checkpoint(
        &self,
        metadata: &CheckpointMetadata,
        files_snapshot: &[(&str, &str)],
    ) -> Result<String> {
        let checkpoint_id = &metadata.id;
        let checkpoint_path = self.checkpoint_dir.join(checkpoint_id);

        fs::create_dir_all(&checkpoint_path)
            .map_err(|e| Error::Safety(format!("Failed to create checkpoint directory: {}", e)))?;

        let metadata_file = checkpoint_path.join("metadata.json");
        let metadata_json = serde_json::to_string_pretty(metadata)
            .map_err(|e| Error::Safety(format!("Failed to serialize metadata: {}", e)))?;
        fs::write(&metadata_file, metadata_json)
            .map_err(|e| Error::Safety(format!("Failed to write metadata: {}", e)))?;

        let files_dir = checkpoint_path.join("files");
        fs::create_dir_all(&files_dir)
            .map_err(|e| Error::Safety(format!("Failed to create files directory: {}", e)))?;

        for (file_path, content) in files_snapshot {
            let file_path = file_path.replace(['/', '\\'], "_");
            let file_path = files_dir.join(file_path);
            if let Some(parent) = file_path.parent() {
                fs::create_dir_all(parent).map_err(|e| {
                    Error::Safety(format!("Failed to create file parent directory: {}", e))
                })?;
            }
            fs::write(&file_path, content)
                .map_err(|e| Error::Safety(format!("Failed to write file snapshot: {}", e)))?;
        }

        self.enforce_max_checkpoints()?;

        Ok(checkpoint_id.clone())
    }

    pub fn get_checkpoint_metadata(&self, checkpoint_id: &str) -> Result<CheckpointMetadata> {
        let metadata_file = self
            .checkpoint_dir
            .join(checkpoint_id)
            .join("metadata.json");
        let content = fs::read_to_string(&metadata_file)
            .map_err(|e| Error::Safety(format!("Failed to read checkpoint metadata: {}", e)))?;
        let metadata: CheckpointMetadata = serde_json::from_str(&content)
            .map_err(|e| Error::Safety(format!("Failed to parse checkpoint metadata: {}", e)))?;
        Ok(metadata)
    }

    pub fn list_checkpoints(&self) -> Result<Vec<CheckpointMetadata>> {
        if !self.checkpoint_dir.exists() {
            return Ok(vec![]);
        }

        let mut checkpoints = Vec::new();
        for entry in fs::read_dir(&self.checkpoint_dir)
            .map_err(|e| Error::Safety(format!("Failed to read checkpoint directory: {}", e)))?
        {
            let entry = entry
                .map_err(|e| Error::Safety(format!("Failed to read directory entry: {}", e)))?;
            let path = entry.path();
            if path.is_dir() {
                if let Ok(metadata) =
                    self.get_checkpoint_metadata(path.file_name().unwrap().to_str().unwrap_or(""))
                {
                    checkpoints.push(metadata);
                }
            }
        }

        checkpoints.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(checkpoints)
    }

    pub fn restore_checkpoint(
        &self,
        checkpoint_id: &str,
        workspace_root: &Path,
    ) -> Result<Vec<String>> {
        let checkpoint_path = self.checkpoint_dir.join(checkpoint_id);
        if !checkpoint_path.exists() {
            return Err(Error::Safety(format!(
                "Checkpoint '{}' not found",
                checkpoint_id
            )));
        }

        let files_dir = checkpoint_path.join("files");
        let mut restored_files = Vec::new();

        if files_dir.exists() {
            for entry in walkdir(&files_dir) {
                let relative_path = entry.strip_prefix(&files_dir).unwrap_or(&entry);
                let target_path = workspace_root.join(relative_path);

                if let Some(parent) = target_path.parent() {
                    fs::create_dir_all(parent).map_err(|e| {
                        Error::Safety(format!("Failed to create restore directory: {}", e))
                    })?;
                }

                fs::copy(&entry, &target_path)
                    .map_err(|e| Error::Safety(format!("Failed to restore file: {}", e)))?;
                restored_files.push(target_path.to_string_lossy().to_string());
            }
        }

        let mut metadata = self.get_checkpoint_metadata(checkpoint_id)?;
        metadata.restore_status = Some("restored".to_string());
        let metadata_file = checkpoint_path.join("metadata.json");
        let metadata_json = serde_json::to_string_pretty(&metadata)
            .map_err(|e| Error::Safety(format!("Failed to update metadata: {}", e)))?;
        fs::write(&metadata_file, metadata_json)
            .map_err(|e| Error::Safety(format!("Failed to write metadata: {}", e)))?;

        Ok(restored_files)
    }

    fn enforce_max_checkpoints(&self) -> Result<()> {
        let checkpoints = self.list_checkpoints()?;
        if checkpoints.len() > self.max_checkpoints {
            let to_delete = &checkpoints[self.max_checkpoints..];
            for checkpoint in to_delete {
                let checkpoint_path = self.checkpoint_dir.join(&checkpoint.id);
                if checkpoint_path.exists() {
                    fs::remove_dir_all(&checkpoint_path).map_err(|e| {
                        Error::Safety(format!("Failed to delete old checkpoint: {}", e))
                    })?;
                }
            }
        }
        Ok(())
    }

    pub fn delete_checkpoint(&self, checkpoint_id: &str) -> Result<()> {
        let checkpoint_path = self.checkpoint_dir.join(checkpoint_id);
        if !checkpoint_path.exists() {
            return Err(Error::Safety(format!(
                "Checkpoint '{}' not found",
                checkpoint_id
            )));
        }
        fs::remove_dir_all(&checkpoint_path)
            .map_err(|e| Error::Safety(format!("Failed to delete checkpoint: {}", e)))?;
        Ok(())
    }
}

fn walkdir(path: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                files.extend(walkdir(&path));
            } else {
                files.push(path);
            }
        }
    }
    files
}

impl Default for CheckpointStore {
    fn default() -> Self {
        Self::new(PathBuf::from(".chatbot/checkpoints"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_create_checkpoint() {
        let temp = TempDir::new().unwrap();
        let store = CheckpointStore::new(temp.path().to_path_buf());

        let metadata = CheckpointMetadata {
            id: "test-checkpoint-1".to_string(),
            session_id: "session-1".to_string(),
            created_at: 1234567890,
            tool_call: "write_file".to_string(),
            affected_files: vec!["test.txt".to_string()],
            description: "Test checkpoint".to_string(),
            restore_status: None,
        };

        let result = store.create_checkpoint(&metadata, &[]);
        assert!(result.is_ok());
    }

    #[test]
    fn test_list_checkpoints() {
        let temp = TempDir::new().unwrap();
        let store = CheckpointStore::new(temp.path().to_path_buf());

        let metadata = CheckpointMetadata {
            id: "test-checkpoint-1".to_string(),
            session_id: "session-1".to_string(),
            created_at: 1234567890,
            tool_call: "write_file".to_string(),
            affected_files: vec![],
            description: "Test".to_string(),
            restore_status: None,
        };

        store.create_checkpoint(&metadata, &[]).unwrap();
        let checkpoints = store.list_checkpoints().unwrap();
        assert_eq!(checkpoints.len(), 1);
    }

    #[test]
    fn test_delete_checkpoint() {
        let temp = TempDir::new().unwrap();
        let store = CheckpointStore::new(temp.path().to_path_buf());

        let metadata = CheckpointMetadata {
            id: "test-checkpoint-1".to_string(),
            session_id: "session-1".to_string(),
            created_at: 1234567890,
            tool_call: "write_file".to_string(),
            affected_files: vec![],
            description: "Test".to_string(),
            restore_status: None,
        };

        store.create_checkpoint(&metadata, &[]).unwrap();
        let result = store.delete_checkpoint("test-checkpoint-1");
        assert!(result.is_ok());

        let checkpoints = store.list_checkpoints().unwrap();
        assert!(checkpoints.is_empty());
    }
}
