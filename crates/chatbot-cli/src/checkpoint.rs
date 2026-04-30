use anyhow::{Context, Result};
use chatbot_state::CheckpointIndex;
use std::path::{Path, PathBuf};

pub struct CheckpointManager {
    checkpoint_dir: PathBuf,
    index: CheckpointIndex,
}

impl CheckpointManager {
    pub fn new(checkpoint_dir: PathBuf, index_path: PathBuf) -> Self {
        let mut index = CheckpointIndex::new(index_path);
        if let Err(e) = index.load() {
            eprintln!("Warning: failed to load checkpoint index: {}", e);
        }
        Self {
            checkpoint_dir,
            index,
        }
    }

    pub fn list(&self) -> Result<Vec<CheckpointInfo>> {
        let entries = self.index.list();
        let mut checkpoints = Vec::new();
        for entry in entries {
            checkpoints.push(CheckpointInfo {
                id: entry.id.clone(),
                session_id: entry.session_id.clone(),
                created_at: entry.created_at,
                tool_call: entry.tool_call.clone(),
                description: entry.description.clone(),
                restore_status: entry.restore_status.clone(),
            });
        }
        Ok(checkpoints)
    }

    pub fn restore(&self, checkpoint_id: &str) -> Result<RestoreResult> {
        let workspace_root =
            std::env::current_dir().context("failed to determine current working directory")?;
        self.restore_in_workspace(checkpoint_id, &workspace_root)
    }

    fn restore_in_workspace(
        &self,
        checkpoint_id: &str,
        workspace_root: &Path,
    ) -> Result<RestoreResult> {
        let checkpoint_path = self.checkpoint_dir.join(checkpoint_id);
        if !checkpoint_path.exists() {
            return Err(anyhow::anyhow!("Checkpoint '{}' not found", checkpoint_id));
        }

        let metadata_file = checkpoint_path.join("metadata.json");
        let content = std::fs::read_to_string(&metadata_file)
            .context("failed to read checkpoint metadata")?;
        let metadata: CheckpointMetadata =
            serde_json::from_str(&content).context("failed to parse checkpoint metadata")?;

        let files_dir = checkpoint_path.join("files");
        let mut restored_files = Vec::new();

        if files_dir.exists() {
            for entry in walkdir(&files_dir) {
                if entry.is_file() {
                    let relative_path = entry.strip_prefix(&files_dir).unwrap_or(&entry);
                    let target_path = workspace_root.join(relative_path);

                    if let Some(parent) = target_path.parent() {
                        std::fs::create_dir_all(parent)
                            .context("failed to create parent directory")?;
                    }

                    std::fs::copy(&entry, &target_path).context("failed to copy file")?;
                    restored_files.push(target_path.to_string_lossy().to_string());
                }
            }
        }

        Ok(RestoreResult {
            checkpoint_id: checkpoint_id.to_string(),
            restored_files,
            success: true,
            session_id: metadata.session_id,
        })
    }

    pub fn preview(&self, checkpoint_id: &str) -> Result<PreviewResult> {
        let checkpoint_path = self.checkpoint_dir.join(checkpoint_id);
        if !checkpoint_path.exists() {
            return Err(anyhow::anyhow!("Checkpoint '{}' not found", checkpoint_id));
        }

        let metadata_file = checkpoint_path.join("metadata.json");
        let content = std::fs::read_to_string(&metadata_file)
            .context("failed to read checkpoint metadata")?;
        let metadata: CheckpointMetadata =
            serde_json::from_str(&content).context("failed to parse checkpoint metadata")?;

        let files_dir = checkpoint_path.join("files");
        let mut file_list = Vec::new();

        if files_dir.exists() {
            for entry in walkdir(&files_dir) {
                if entry.is_file() {
                    file_list.push(entry.to_string_lossy().to_string());
                }
            }
        }

        Ok(PreviewResult {
            metadata,
            files: file_list,
        })
    }

    pub fn index(&self) -> &CheckpointIndex {
        &self.index
    }
}

fn walkdir(path: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(path) {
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

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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
pub struct CheckpointInfo {
    pub id: String,
    pub session_id: String,
    pub created_at: i64,
    pub tool_call: String,
    pub description: String,
    pub restore_status: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RestoreResult {
    pub checkpoint_id: String,
    pub restored_files: Vec<String>,
    pub success: bool,
    pub session_id: String,
}

#[derive(Debug, Clone)]
pub struct PreviewResult {
    pub metadata: CheckpointMetadata,
    pub files: Vec<String>,
}

pub fn execute_checkpoint_list() -> i32 {
    if let Ok(app_dirs) = crate::app_dirs::AppDirs::new() {
        let checkpoint_dir = app_dirs.checkpoints.clone();
        let index_path = app_dirs.checkpoint_index_path();
        let manager = CheckpointManager::new(checkpoint_dir, index_path);
        match manager.list() {
            Ok(checkpoints) => {
                if checkpoints.is_empty() {
                    println!("No checkpoints found");
                    return 0;
                }
                println!("Checkpoints:");
                for cp in checkpoints {
                    println!("  ID: {}", cp.id);
                    println!("    Session: {}", cp.session_id);
                    println!("    Tool: {}", cp.tool_call);
                    println!("    Created: {}", cp.created_at);
                    if let Some(status) = &cp.restore_status {
                        println!("    Status: {}", status);
                    }
                    println!();
                }
                0
            }
            Err(e) => {
                eprintln!("Failed to list checkpoints: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

pub fn execute_checkpoint_restore(checkpoint_id: &str) -> i32 {
    if let Ok(app_dirs) = crate::app_dirs::AppDirs::new() {
        let checkpoint_dir = app_dirs.checkpoints.clone();
        let index_path = app_dirs.checkpoint_index_path();
        let manager = CheckpointManager::new(checkpoint_dir, index_path);
        match manager.restore(checkpoint_id) {
            Ok(result) => {
                println!("Restored checkpoint: {}", result.checkpoint_id);
                println!("Restored {} file(s)", result.restored_files.len());
                for file in &result.restored_files {
                    println!("  - {}", file);
                }
                0
            }
            Err(e) => {
                eprintln!("Failed to restore checkpoint: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

pub fn execute_checkpoint_preview(checkpoint_id: &str) -> i32 {
    if let Ok(app_dirs) = crate::app_dirs::AppDirs::new() {
        let checkpoint_dir = app_dirs.checkpoints.clone();
        let index_path = app_dirs.checkpoint_index_path();
        let manager = CheckpointManager::new(checkpoint_dir, index_path);
        match manager.preview(checkpoint_id) {
            Ok(result) => {
                println!("Checkpoint: {}", result.metadata.id);
                println!("Session: {}", result.metadata.session_id);
                println!("Tool: {}", result.metadata.tool_call);
                println!("Description: {}", result.metadata.description);
                println!("Created: {}", result.metadata.created_at);
                println!("Files:");
                for file in &result.files {
                    println!("  - {}", file);
                }
                0
            }
            Err(e) => {
                eprintln!("Failed to preview checkpoint: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn temp_checkpoint_manager() -> (TempDir, CheckpointManager) {
        let temp_dir = TempDir::new().unwrap();
        let checkpoint_dir = temp_dir.path().join("checkpoints");
        std::fs::create_dir_all(&checkpoint_dir).unwrap();
        let index_path = temp_dir.path().join("checkpoint_index.json");
        let manager = CheckpointManager::new(checkpoint_dir, index_path);
        (temp_dir, manager)
    }

    #[test]
    fn test_list_empty_state() {
        let (_temp, manager) = temp_checkpoint_manager();
        let result = manager.list();
        assert!(result.is_ok());
        assert!(result.unwrap().is_empty());
    }

    #[test]
    fn test_preview_with_metadata() {
        let (temp_dir, mut manager) = temp_checkpoint_manager();

        let cp_id = "test-cp-1";
        let cp_dir = temp_dir.path().join("checkpoints").join(cp_id);
        std::fs::create_dir_all(cp_dir.join("files")).unwrap();

        let metadata = CheckpointMetadata {
            id: cp_id.to_string(),
            session_id: "session-abc".to_string(),
            created_at: 1234567890,
            tool_call: "write_file".to_string(),
            affected_files: vec!["src/main.rs".to_string()],
            description: "Modified main.rs".to_string(),
            restore_status: None,
        };

        let meta_path = cp_dir.join("metadata.json");
        std::fs::write(&meta_path, serde_json::to_string(&metadata).unwrap()).unwrap();

        use chatbot_state::CheckpointIndexEntry;
        let entry = CheckpointIndexEntry::new(
            cp_id.to_string(),
            "session-abc".to_string(),
            "write_file".to_string(),
            "Modified main.rs".to_string(),
            vec!["src/main.rs".to_string()],
        );
        manager.index.upsert(entry);
        manager.index.save().unwrap();

        let result = manager.preview(cp_id);
        assert!(result.is_ok());
        let preview = result.unwrap();
        assert_eq!(preview.metadata.id, cp_id);
        assert_eq!(preview.metadata.session_id, "session-abc");
        assert_eq!(preview.metadata.description, "Modified main.rs");
    }

    #[test]
    fn test_preview_not_found() {
        let (_temp, manager) = temp_checkpoint_manager();
        let result = manager.preview("nonexistent");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not found"));
    }

    #[test]
    fn test_restore_nested_paths() {
        let (temp_dir, manager) = temp_checkpoint_manager();

        let cp_id = "nested-cp";
        let cp_dir = temp_dir.path().join("checkpoints").join(cp_id);
        let files_dir = cp_dir.join("files");

        std::fs::create_dir_all(&files_dir).unwrap();
        std::fs::create_dir_all(files_dir.join("src").join("utils")).unwrap();

        std::fs::write(files_dir.join("src").join("main.rs"), "fn main() {}").unwrap();
        std::fs::write(
            files_dir.join("src").join("utils").join("helper.rs"),
            "// helper",
        )
        .unwrap();

        let metadata = CheckpointMetadata {
            id: cp_id.to_string(),
            session_id: "session-1".to_string(),
            created_at: 999,
            tool_call: "write_file".to_string(),
            affected_files: vec!["src/main.rs".to_string(), "src/utils/helper.rs".to_string()],
            description: "Nested files".to_string(),
            restore_status: None,
        };

        std::fs::write(
            cp_dir.join("metadata.json"),
            serde_json::to_string(&metadata).unwrap(),
        )
        .unwrap();

        let workspace = temp_dir.path().join("workspace");
        let result = manager.restore_in_workspace(cp_id, &workspace);
        assert!(result.is_ok());

        let restore_result = result.unwrap();
        assert!(restore_result.success);
        assert_eq!(restore_result.checkpoint_id, cp_id);

        let restored = restore_result.restored_files;
        assert_eq!(restored.len(), 2);

        assert_eq!(
            std::fs::read_to_string(workspace.join("src/main.rs")).unwrap(),
            "fn main() {}"
        );
        assert_eq!(
            std::fs::read_to_string(workspace.join("src/utils/helper.rs")).unwrap(),
            "// helper"
        );
    }

    #[test]
    fn test_restore_missing_checkpoint() {
        let (_temp, manager) = temp_checkpoint_manager();
        let result = manager.restore("does-not-exist");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not found"));
    }

    #[test]
    fn test_list_with_checkpoints() {
        let (temp_dir, mut manager) = temp_checkpoint_manager();

        let checkpoints_dir = temp_dir.path().join("checkpoints");

        for (i, cp_id) in ["cp-a", "cp-b", "cp-c"].iter().enumerate() {
            let cp_dir = checkpoints_dir.join(cp_id);
            std::fs::create_dir_all(cp_dir.join("files")).unwrap();

            use chatbot_state::CheckpointIndexEntry;
            let entry = CheckpointIndexEntry::new(
                cp_id.to_string(),
                format!("session-{}", i),
                "write_file".to_string(),
                format!("Checkpoint {}", i),
                vec![],
            );
            manager.index.upsert(entry);
        }
        manager.index.save().unwrap();

        let result = manager.list();
        assert!(result.is_ok());
        let list = result.unwrap();
        assert_eq!(list.len(), 3);
    }

    #[test]
    fn test_restore_creates_parent_dirs() {
        let (temp_dir, manager) = temp_checkpoint_manager();

        let cp_id = "deep-cp";
        let cp_dir = temp_dir.path().join("checkpoints").join(cp_id);
        let files_dir = cp_dir.join("files");

        std::fs::create_dir_all(files_dir.join("a").join("b").join("c")).unwrap();
        std::fs::write(
            files_dir.join("a").join("b").join("c").join("deep.txt"),
            "nested content",
        )
        .unwrap();

        let metadata = CheckpointMetadata {
            id: cp_id.to_string(),
            session_id: "session-x".to_string(),
            created_at: 111,
            tool_call: "write_file".to_string(),
            affected_files: vec!["a/b/c/deep.txt".to_string()],
            description: "Deep nesting".to_string(),
            restore_status: None,
        };

        std::fs::write(
            cp_dir.join("metadata.json"),
            serde_json::to_string(&metadata).unwrap(),
        )
        .unwrap();

        let workspace = temp_dir.path().join("workspace");
        let result = manager.restore_in_workspace(cp_id, &workspace);
        assert!(result.is_ok());
        let files = result.unwrap().restored_files;
        assert_eq!(files.len(), 1);
        assert_eq!(
            std::fs::read_to_string(workspace.join("a/b/c/deep.txt")).unwrap(),
            "nested content"
        );
    }

    #[test]
    fn test_preview_files_list() {
        let (temp_dir, mut manager) = temp_checkpoint_manager();

        let cp_id = "preview-cp";
        let cp_dir = temp_dir.path().join("checkpoints").join(cp_id);
        let files_dir = cp_dir.join("files");

        std::fs::create_dir_all(&files_dir).unwrap();
        std::fs::write(files_dir.join("file1.txt"), "content1").unwrap();
        std::fs::create_dir_all(files_dir.join("subdir")).unwrap();
        std::fs::write(files_dir.join("subdir").join("file2.txt"), "content2").unwrap();

        let metadata = CheckpointMetadata {
            id: cp_id.to_string(),
            session_id: "session-1".to_string(),
            created_at: 123,
            tool_call: "shell".to_string(),
            affected_files: vec!["file1.txt".to_string(), "subdir/file2.txt".to_string()],
            description: "Shell command".to_string(),
            restore_status: Some("restored".to_string()),
        };

        std::fs::write(
            cp_dir.join("metadata.json"),
            serde_json::to_string(&metadata).unwrap(),
        )
        .unwrap();

        use chatbot_state::CheckpointIndexEntry;
        let entry = CheckpointIndexEntry::new(
            cp_id.to_string(),
            "session-1".to_string(),
            "shell".to_string(),
            "Shell command".to_string(),
            vec!["file1.txt".to_string(), "subdir/file2.txt".to_string()],
        );
        manager.index.upsert(entry);

        let result = manager.preview(cp_id);
        assert!(result.is_ok());
        let preview = result.unwrap();
        assert_eq!(
            preview.metadata.restore_status,
            Some("restored".to_string())
        );
        assert_eq!(preview.files.len(), 2);
    }
}
