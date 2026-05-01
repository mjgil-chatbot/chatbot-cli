use crate::error::{Error, Result};
use chatbot_context::{IgnoreRules, WorkspaceInfo};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WriteFileOptions {
    pub path: String,
    pub content: String,
    #[serde(default = "default_true")]
    pub create_dirs: bool,
    #[serde(default = "default_true")]
    pub atomic: bool,
    #[serde(default = "default_true")]
    pub normalize_newlines: bool,
}

fn default_true() -> bool {
    true
}

impl Default for WriteFileOptions {
    fn default() -> Self {
        Self {
            path: String::new(),
            content: String::new(),
            create_dirs: true,
            atomic: true,
            normalize_newlines: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WriteFileResult {
    pub path: String,
    pub bytes_written: usize,
    pub created: bool,
    pub truncated: bool,
}

pub struct WriteFileTool {
    workspace_root: Option<PathBuf>,
    ignore_rules: IgnoreRules,
    require_checkpoint: bool,
}

impl WriteFileTool {
    pub fn new() -> Self {
        Self {
            workspace_root: None,
            ignore_rules: IgnoreRules::new(),
            require_checkpoint: false,
        }
    }

    pub fn with_workspace(mut self, workspace_info: &WorkspaceInfo) -> Self {
        if let Some(root) = workspace_info.primary_root() {
            self.workspace_root = Some(root.path.clone());
            self.ignore_rules.load_gitignore(&root.path);
            self.ignore_rules.load_chatbotignore(&root.path);
        }
        self
    }

    pub fn with_checkpoint_required(mut self, required: bool) -> Self {
        self.require_checkpoint = required;
        self
    }

    pub fn write_file(&self, options: &WriteFileOptions) -> Result<WriteFileResult> {
        let path = PathBuf::from(&options.path);

        // Validate path is within workspace
        if let Some(root) = &self.workspace_root {
            if !path.starts_with(root) {
                return Err(Error::OutsideWorkspace(options.path.clone()));
            }
        }

        // Check if file is ignored
        if self.ignore_rules.is_ignored(&path) {
            return Err(Error::PermissionDenied(format!(
                "Path '{}' matches ignore rules",
                options.path
            )));
        }

        // Check if file would be binary (protected by extension)
        if self.ignore_rules.is_binary(&path) {
            return Err(Error::PermissionDenied(format!(
                "Binary files cannot be written: {}",
                options.path
            )));
        }

        // Check if file exists
        let created = !path.exists();

        // Create parent directories if requested
        if options.create_dirs {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| Error::IoError(format!("Failed to create directory: {}", e)))?;
            }
        } else if let Some(parent) = path.parent() {
            if !parent.exists() {
                return Err(Error::IoError(format!(
                    "Parent directory does not exist: {}",
                    parent.display()
                )));
            }
        }

        // Normalize content
        let mut final_content = options.content.clone();
        if options.normalize_newlines {
            // Normalize to platform line endings
            final_content = final_content.replace("\r\n", "\n").replace("\r", "\n");
        }

        // Atomic write using temp file + rename
        let bytes_written = if options.atomic {
            let temp_path = path.with_extension(format!("tmp_{}", std::process::id()));

            std::fs::write(&temp_path, &final_content)
                .map_err(|e| Error::IoError(format!("Failed to write temp file: {}", e)))?;

            // Sync to disk
            let file = std::fs::OpenOptions::new()
                .write(true)
                .open(&temp_path)
                .map_err(|e| Error::IoError(format!("Failed to open temp file: {}", e)))?;
            file.sync_all()
                .map_err(|e| Error::IoError(format!("Failed to sync file: {}", e)))?;

            // Atomic rename
            std::fs::rename(&temp_path, &path)
                .map_err(|e| Error::IoError(format!("Failed to rename temp file: {}", e)))?;

            final_content.len()
        } else {
            std::fs::write(&path, &final_content)
                .map_err(|e| Error::IoError(format!("Failed to write file: {}", e)))?;
            final_content.len()
        };

        Ok(WriteFileResult {
            path: options.path.clone(),
            bytes_written,
            created,
            truncated: false,
        })
    }
}

impl Default for WriteFileTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn create_workspace_with_gitignore(root: &Path) -> WorkspaceInfo {
        let gitignore_path = root.join(".gitignore");
        fs::write(&gitignore_path, "protected.txt\n").unwrap();
        WorkspaceInfo::new(root.to_path_buf())
    }

    #[test]
    fn test_write_file_new() {
        let temp = TempDir::new().unwrap();
        let tool = WriteFileTool::new();

        let result = tool
            .write_file(&WriteFileOptions {
                path: temp.path().join("new.txt").to_string_lossy().to_string(),
                content: "Hello World".to_string(),
                create_dirs: false,
                atomic: true,
                normalize_newlines: true,
            })
            .unwrap();

        assert!(result.created);
        assert_eq!(result.bytes_written, 11);
    }

    #[test]
    fn test_write_file_overwrite() {
        let temp = TempDir::new().unwrap();
        let file_path = temp.path().join("existing.txt");
        std::fs::write(&file_path, "original").unwrap();

        let tool = WriteFileTool::new();
        let result = tool
            .write_file(&WriteFileOptions {
                path: file_path.to_string_lossy().to_string(),
                content: "updated".to_string(),
                create_dirs: false,
                atomic: true,
                normalize_newlines: true,
            })
            .unwrap();

        assert!(!result.created);
        assert_eq!(result.bytes_written, 7);
    }

    #[test]
    fn test_write_file_create_dirs() {
        let temp = TempDir::new().unwrap();

        let tool = WriteFileTool::new();
        let result = tool
            .write_file(&WriteFileOptions {
                path: temp
                    .path()
                    .join("subdir/new.txt")
                    .to_string_lossy()
                    .to_string(),
                content: "content".to_string(),
                create_dirs: true,
                atomic: true,
                normalize_newlines: true,
            })
            .unwrap();

        assert!(result.created);
    }

    #[test]
    fn test_write_file_outside_workspace() {
        let temp = TempDir::new().unwrap();
        let workspace_info = create_workspace_with_gitignore(temp.path());
        let tool = WriteFileTool::new().with_workspace(&workspace_info);

        let result = tool.write_file(&WriteFileOptions {
            path: "/tmp/outside.txt".to_string(),
            content: "bad".to_string(),
            create_dirs: false,
            atomic: true,
            normalize_newlines: true,
        });

        assert!(matches!(result, Err(Error::OutsideWorkspace(_))));
    }

    #[test]
    fn test_write_file_normalizes_newlines() {
        let temp = TempDir::new().unwrap();
        let tool = WriteFileTool::new();

        let _result = tool
            .write_file(&WriteFileOptions {
                path: temp
                    .path()
                    .join("newlines.txt")
                    .to_string_lossy()
                    .to_string(),
                content: "Line1\r\nLine2\rLine3\n".to_string(),
                create_dirs: false,
                atomic: true,
                normalize_newlines: true,
            })
            .unwrap();

        let content = fs::read_to_string(temp.path().join("newlines.txt")).unwrap();
        assert!(!content.contains("\r"), "Should normalize CRLF to LF");
        assert_eq!(content, "Line1\nLine2\nLine3\n");
    }

    #[test]
    fn test_write_file_ignores_protected_path() {
        let temp = TempDir::new().unwrap();
        let workspace_info = create_workspace_with_gitignore(temp.path());
        let mut tool = WriteFileTool::new().with_workspace(&workspace_info);
        tool.ignore_rules.load_gitignore(temp.path());
        tool.ignore_rules.load_chatbotignore(temp.path());

        let result = tool.write_file(&WriteFileOptions {
            path: temp
                .path()
                .join("protected.txt")
                .to_string_lossy()
                .to_string(),
            content: "bad".to_string(),
            create_dirs: false,
            atomic: true,
            normalize_newlines: true,
        });

        assert!(matches!(result, Err(Error::PermissionDenied(_))));
    }

    #[test]
    fn test_write_file_binary_denied() {
        let temp = TempDir::new().unwrap();
        let tool = WriteFileTool::new();

        // PNG extension is in the binary extensions list
        let result = tool.write_file(&WriteFileOptions {
            path: temp.path().join("image.png").to_string_lossy().to_string(),
            content: "binary".to_string(),
            create_dirs: false,
            atomic: true,
            normalize_newlines: true,
        });

        assert!(matches!(result, Err(Error::PermissionDenied(_))));
    }

    #[test]
    fn test_write_file_atomic() {
        let temp = TempDir::new().unwrap();
        let tool = WriteFileTool::new();

        let result = tool
            .write_file(&WriteFileOptions {
                path: temp.path().join("atomic.txt").to_string_lossy().to_string(),
                content: "atomic content".to_string(),
                create_dirs: false,
                atomic: true,
                normalize_newlines: true,
            })
            .unwrap();

        // Verify the file was written correctly
        let content = fs::read_to_string(temp.path().join("atomic.txt")).unwrap();
        assert_eq!(content, "atomic content");
        assert_eq!(result.bytes_written, 14);
    }

    #[test]
    fn test_write_file_non_atomic() {
        let temp = TempDir::new().unwrap();
        let tool = WriteFileTool::new();

        let _result = tool
            .write_file(&WriteFileOptions {
                path: temp
                    .path()
                    .join("nonatomic.txt")
                    .to_string_lossy()
                    .to_string(),
                content: "nonatomic content".to_string(),
                create_dirs: false,
                atomic: false,
                normalize_newlines: true,
            })
            .unwrap();

        let content = fs::read_to_string(temp.path().join("nonatomic.txt")).unwrap();
        assert_eq!(content, "nonatomic content");
    }
}
