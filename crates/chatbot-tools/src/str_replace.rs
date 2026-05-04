use crate::error::{Error, Result};
use chatbot_context::{IgnoreRules, WorkspaceInfo};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrReplaceOptions {
    pub path: String,
    #[serde(alias = "old_string")]
    pub old_text: String,
    #[serde(alias = "new_string")]
    pub new_text: String,
    #[serde(default = "default_true")]
    pub strict: bool,
    #[serde(default)]
    pub exact_occurrence: Option<usize>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrReplaceResult {
    pub path: String,
    pub success: bool,
    pub replacements_made: usize,
    pub lines_modified: usize,
}

pub struct StrReplaceTool {
    workspace_root: Option<PathBuf>,
    ignore_rules: IgnoreRules,
    require_checkpoint: bool,
}

impl StrReplaceTool {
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

    pub fn str_replace(&self, options: &StrReplaceOptions) -> Result<StrReplaceResult> {
        let path = PathBuf::from(&options.path);

        // Validate path is within workspace
        if let Some(ref root) = self.workspace_root {
            if !path.starts_with(root) {
                return Err(Error::OutsideWorkspace(options.path.clone()));
            }
        }

        // Check if file is binary (extension or content based)
        if self.ignore_rules.is_binary(&path) {
            return Err(Error::BinaryFile(options.path.clone()));
        }

        // Check if file is ignored
        if self.ignore_rules.is_ignored(&path) {
            return Err(Error::PermissionDenied(format!(
                "Path '{}' matches ignore rules",
                options.path
            )));
        }

        // Read file content
        if !path.exists() {
            return Err(Error::PathNotFound(options.path.clone()));
        }

        let mut content = std::fs::read_to_string(&path)
            .map_err(|e| Error::IoError(format!("Failed to read file: {}", e)))?;

        // Normalize line endings in content
        let content_normalized = content.replace("\r\n", "\n");
        content = content_normalized;

        // Normalize line endings in search/replace strings
        let old_text_normalized = options.old_text.replace("\r\n", "\n");
        let new_text_normalized = options.new_text.replace("\r\n", "\n");

        // Count occurrences before replacement
        let occurrences = content.matches(&old_text_normalized).count();

        if occurrences == 0 {
            return Err(Error::InvalidInput(
                "No match found for old_text in file".to_string(),
            ));
        }

        // Handle strict mode or exact_occurrence
        if occurrences > 1 {
            if options.strict {
                return Err(Error::InvalidInput(format!(
                    "Multiple matches ({}) found - use strict=false to allow multiple replacements",
                    occurrences
                )));
            }

            if let Some(occurrence) = options.exact_occurrence {
                if occurrence == 0 || occurrence > occurrences {
                    return Err(Error::InvalidInput(format!(
                        "Invalid occurrence number {} (file has {} occurrences)",
                        occurrence, occurrences
                    )));
                }
            }
        }

        // Perform replacement
        let mut replacements_made = 0;
        let lines_before = content.lines().count();

        if options.strict {
            // Replace only the first occurrence
            if let Some(pos) = content.find(&old_text_normalized) {
                content = format!(
                    "{}{}{}",
                    &content[..pos],
                    new_text_normalized,
                    &content[pos + old_text_normalized.len()..]
                );
                replacements_made = 1;
            }
        } else if let Some(occurrence) = options.exact_occurrence {
            // Replace specific occurrence
            let mut current_occurrence = 0;
            let mut search_start = 0;
            while let Some(pos) = content[search_start..].find(&old_text_normalized) {
                current_occurrence += 1;
                if current_occurrence == occurrence {
                    let actual_pos = search_start + pos;
                    content = format!(
                        "{}{}{}",
                        &content[..actual_pos],
                        new_text_normalized,
                        &content[actual_pos + old_text_normalized.len()..]
                    );
                    replacements_made = 1;
                    break;
                }
                search_start += pos + old_text_normalized.len();
            }
        } else {
            // Replace all occurrences (non-strict default)
            content = content.replace(&old_text_normalized, &new_text_normalized);
            replacements_made = occurrences;
        }

        let lines_after = content.lines().count();
        let lines_modified = lines_after.abs_diff(lines_before);

        // Write back atomically
        let temp_path = path.with_extension(format!("tmp_{}", std::process::id()));
        std::fs::write(&temp_path, &content)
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

        Ok(StrReplaceResult {
            path: options.path.clone(),
            success: true,
            replacements_made,
            lines_modified,
        })
    }
}

impl Default for StrReplaceTool {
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
        fs::write(&gitignore_path, "secret.txt\n").unwrap();
        WorkspaceInfo::new(root.to_path_buf())
    }

    #[test]
    fn test_str_replace_simple() {
        let temp = TempDir::new().unwrap();
        let file_path = temp.path().join("test.txt");
        fs::write(&file_path, "Hello World").unwrap();

        let tool = StrReplaceTool::new();
        let result = tool
            .str_replace(&StrReplaceOptions {
                path: file_path.to_string_lossy().to_string(),
                old_text: "World".to_string(),
                new_text: "Rust".to_string(),
                strict: true,
                exact_occurrence: None,
            })
            .unwrap();

        assert!(result.success);
        assert_eq!(result.replacements_made, 1);

        let content = fs::read_to_string(&file_path).unwrap();
        assert!(content.contains("Rust"));
        assert!(!content.contains("World"));
    }

    #[test]
    fn test_str_replace_no_match() {
        let temp = TempDir::new().unwrap();
        let file_path = temp.path().join("test.txt");
        fs::write(&file_path, "Hello World").unwrap();

        let tool = StrReplaceTool::new();
        let result = tool.str_replace(&StrReplaceOptions {
            path: file_path.to_string_lossy().to_string(),
            old_text: "NotFound".to_string(),
            new_text: "Replaced".to_string(),
            strict: true,
            exact_occurrence: None,
        });

        assert!(result.is_err());
        assert!(matches!(result, Err(Error::InvalidInput(_))));
    }

    #[test]
    fn test_str_replace_multiple_strict() {
        let temp = TempDir::new().unwrap();
        let file_path = temp.path().join("test.txt");
        fs::write(&file_path, "foo bar foo").unwrap();

        let tool = StrReplaceTool::new();
        let result = tool.str_replace(&StrReplaceOptions {
            path: file_path.to_string_lossy().to_string(),
            old_text: "foo".to_string(),
            new_text: "baz".to_string(),
            strict: true,
            exact_occurrence: None,
        });

        assert!(result.is_err());
        assert!(matches!(result, Err(Error::InvalidInput(_))));
    }

    #[test]
    fn test_str_replace_multiple_nonstrict() {
        let temp = TempDir::new().unwrap();
        let file_path = temp.path().join("test.txt");
        fs::write(&file_path, "foo bar foo").unwrap();

        let tool = StrReplaceTool::new();
        let result = tool
            .str_replace(&StrReplaceOptions {
                path: file_path.to_string_lossy().to_string(),
                old_text: "foo".to_string(),
                new_text: "baz".to_string(),
                strict: false,
                exact_occurrence: None,
            })
            .unwrap();

        assert!(result.success);
        assert_eq!(result.replacements_made, 2);

        let content = fs::read_to_string(&file_path).unwrap();
        assert_eq!(content, "baz bar baz");
    }

    #[test]
    fn test_str_replace_normalizes_line_endings() {
        let temp = TempDir::new().unwrap();
        let file_path = temp.path().join("test.txt");
        fs::write(&file_path, "Line1\r\nLine2").unwrap();

        let tool = StrReplaceTool::new();
        let result = tool
            .str_replace(&StrReplaceOptions {
                path: file_path.to_string_lossy().to_string(),
                old_text: "Line1\nLine2".to_string(),
                new_text: "NewLine1\nNewLine2".to_string(),
                strict: true,
                exact_occurrence: None,
            })
            .unwrap();

        assert!(result.success);
    }

    #[test]
    fn test_str_replace_exact_occurrence() {
        let temp = TempDir::new().unwrap();
        let file_path = temp.path().join("test.txt");
        fs::write(&file_path, "foo bar foo baz foo").unwrap();

        let tool = StrReplaceTool::new();
        let result = tool
            .str_replace(&StrReplaceOptions {
                path: file_path.to_string_lossy().to_string(),
                old_text: "foo".to_string(),
                new_text: "FIRST".to_string(),
                strict: false,
                exact_occurrence: Some(1),
            })
            .unwrap();

        assert!(result.success);
        assert_eq!(result.replacements_made, 1);

        let content = fs::read_to_string(&file_path).unwrap();
        assert_eq!(content, "FIRST bar foo baz foo");
    }

    #[test]
    fn test_str_replace_second_occurrence() {
        let temp = TempDir::new().unwrap();
        let file_path = temp.path().join("test.txt");
        fs::write(&file_path, "foo bar foo baz foo").unwrap();

        let tool = StrReplaceTool::new();
        let result = tool
            .str_replace(&StrReplaceOptions {
                path: file_path.to_string_lossy().to_string(),
                old_text: "foo".to_string(),
                new_text: "SECOND".to_string(),
                strict: false,
                exact_occurrence: Some(2),
            })
            .unwrap();

        assert!(result.success);
        assert_eq!(result.replacements_made, 1);

        let content = fs::read_to_string(&file_path).unwrap();
        assert_eq!(content, "foo bar SECOND baz foo");
    }

    #[test]
    fn test_str_replace_invalid_occurrence() {
        let temp = TempDir::new().unwrap();
        let file_path = temp.path().join("test.txt");
        fs::write(&file_path, "foo bar foo").unwrap();

        let tool = StrReplaceTool::new();
        let result = tool.str_replace(&StrReplaceOptions {
            path: file_path.to_string_lossy().to_string(),
            old_text: "foo".to_string(),
            new_text: "baz".to_string(),
            strict: false,
            exact_occurrence: Some(5), // Only 2 occurrences exist
        });

        assert!(result.is_err());
        assert!(matches!(result, Err(Error::InvalidInput(_))));
    }

    #[test]
    fn test_str_replace_workspace_boundary() {
        let temp1 = TempDir::new().unwrap();
        let temp2 = TempDir::new().unwrap();

        fs::write(temp2.path().join("file.txt"), "content").unwrap();

        let workspace_info = create_workspace_with_gitignore(temp1.path());
        let tool = StrReplaceTool::new().with_workspace(&workspace_info);

        let result = tool.str_replace(&StrReplaceOptions {
            path: temp2.path().join("file.txt").to_string_lossy().to_string(),
            old_text: "content".to_string(),
            new_text: "changed".to_string(),
            strict: true,
            exact_occurrence: None,
        });

        assert!(matches!(result, Err(Error::OutsideWorkspace(_))));
    }

    #[test]
    fn test_str_replace_binary_denied() {
        let temp = TempDir::new().unwrap();
        // Create a larger binary file to ensure content detection triggers
        // Using PNG header bytes repeated to make it > 16 bytes with non-printable ratio > 30%
        fs::write(
            temp.path().join("image.png"),
            [
                0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00,
            ],
        )
        .unwrap();

        let tool = StrReplaceTool::new();
        let result = tool.str_replace(&StrReplaceOptions {
            path: temp.path().join("image.png").to_string_lossy().to_string(),
            old_text: "PNG".to_string(),
            new_text: "JPEG".to_string(),
            strict: true,
            exact_occurrence: None,
        });

        // Either binary extension or ignored triggers PermissionDenied
        assert!(result.is_err());
        match result {
            Err(Error::BinaryFile(_)) | Err(Error::PermissionDenied(_)) => {}
            other => panic!("Expected BinaryFile or PermissionDenied, got {:?}", other),
        }
    }

    #[test]
    fn test_str_replace_nonexistent_file() {
        let tool = StrReplaceTool::new();
        let result = tool.str_replace(&StrReplaceOptions {
            path: "/nonexistent/file.txt".to_string(),
            old_text: "old".to_string(),
            new_text: "new".to_string(),
            strict: true,
            exact_occurrence: None,
        });

        assert!(matches!(result, Err(Error::PathNotFound(_))));
    }
}
