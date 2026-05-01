use crate::error::{Error, Result};
use chatbot_context::{IgnoreRules, WorkspaceInfo};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadFileOptions {
    pub path: String,
    pub line_start: Option<usize>,
    pub line_end: Option<usize>,
    pub max_bytes: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadFileResult {
    pub content: String,
    pub path: String,
    pub lines: usize,
    pub bytes: usize,
    pub truncated: bool,
}

pub struct ReadFileTool {
    ignore_rules: IgnoreRules,
    workspace_root: Option<PathBuf>,
    max_file_size: usize,
}

impl ReadFileTool {
    pub fn new() -> Self {
        Self {
            ignore_rules: IgnoreRules::new(),
            workspace_root: None,
            max_file_size: 10 * 1024 * 1024, // 10MB default
        }
    }

    pub fn with_workspace(mut self, workspace_info: &WorkspaceInfo) -> Self {
        if let Some(root) = workspace_info.primary_root() {
            self.ignore_rules.load_gitignore(&root.path);
            self.ignore_rules.load_chatbotignore(&root.path);
            self.workspace_root = Some(root.path.clone());
        }
        self
    }

    pub fn with_max_file_size(mut self, size: usize) -> Self {
        self.max_file_size = size;
        self
    }

    pub fn read_file(&self, options: &ReadFileOptions) -> Result<ReadFileResult> {
        let path = PathBuf::from(&options.path);

        // Check if path exists
        if !path.exists() {
            return Err(Error::PathNotFound(options.path.clone()));
        }

        // Check if it's a file (not directory)
        if path.is_dir() {
            return Err(Error::NotADirectory(options.path.clone()));
        }

        // Check workspace boundary
        if let Some(ref ws_root) = self.workspace_root {
            if !path.starts_with(ws_root) {
                return Err(Error::OutsideWorkspace(options.path.clone()));
            }
        }

        // Check if binary first (binary files get BinaryFile error)
        if self.ignore_rules.is_binary(&path) {
            return Err(Error::BinaryFile(options.path.clone()));
        }

        // Check if ignored (non-binary ignore patterns)
        if self.ignore_rules.is_ignored(&path) {
            return Err(Error::PermissionDenied(options.path.clone()));
        }

        // Check file size
        if self.ignore_rules.is_too_large(&path) {
            return Err(Error::FileTooLarge(options.path.clone()));
        }

        let mut final_content = match (options.line_start, options.line_end) {
            (Some(start), Some(end)) if start > 0 && start <= end => std::fs::File::open(&path)
                .and_then(|file| {
                    BufReader::new(file)
                        .lines()
                        .skip(start - 1)
                        .take(end - start + 1)
                        .collect::<std::io::Result<Vec<_>>>()
                        .map(|lines| lines.join("\n"))
                }),
            (Some(_), Some(_)) => {
                return Err(Error::InvalidInput(
                    "expected a 1-based line range with start <= end".into(),
                ));
            }
            _ => std::fs::read_to_string(&path),
        }
        .map_err(|error| Error::IoError(format!("Failed to read file: {error}")))?;
        let mut truncated = false;

        // Apply max bytes limit
        if let Some(max_bytes) = options.max_bytes {
            if final_content.len() > max_bytes {
                final_content.truncate(max_bytes);
                truncated = true;
            }
        }

        let bytes = final_content.len();
        let lines = final_content.lines().count();

        Ok(ReadFileResult {
            content: final_content,
            path: options.path.clone(),
            lines,
            bytes,
            truncated,
        })
    }
}

impl Default for ReadFileTool {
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
    fn test_read_file_basic() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("test.txt"), "Hello\nWorld").unwrap();

        let tool = ReadFileTool::new();
        let result = tool
            .read_file(&ReadFileOptions {
                path: temp.path().join("test.txt").to_string_lossy().to_string(),
                line_start: None,
                line_end: None,
                max_bytes: None,
            })
            .unwrap();

        assert_eq!(result.content, "Hello\nWorld");
        assert_eq!(result.lines, 2);
    }

    #[test]
    fn test_read_file_with_line_range() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("test.txt"), "Line1\nLine2\nLine3\nLine4").unwrap();

        let tool = ReadFileTool::new();
        let result = tool
            .read_file(&ReadFileOptions {
                path: temp.path().join("test.txt").to_string_lossy().to_string(),
                line_start: Some(2),
                line_end: Some(3),
                max_bytes: None,
            })
            .unwrap();

        assert_eq!(result.content, "Line2\nLine3");
        assert_eq!(result.lines, 2);
    }

    #[test]
    fn test_read_file_nonexistent() {
        let tool = ReadFileTool::new();
        let result = tool.read_file(&ReadFileOptions {
            path: "/nonexistent/file.txt".to_string(),
            line_start: None,
            line_end: None,
            max_bytes: None,
        });
        assert!(matches!(result, Err(Error::PathNotFound(_))));
    }

    #[test]
    fn test_read_file_max_bytes() {
        let temp = TempDir::new().unwrap();
        fs::write(
            temp.path().join("test.txt"),
            "This is a long file with lots of content",
        )
        .unwrap();

        let tool = ReadFileTool::new();
        let result = tool
            .read_file(&ReadFileOptions {
                path: temp.path().join("test.txt").to_string_lossy().to_string(),
                line_start: None,
                line_end: None,
                max_bytes: Some(10),
            })
            .unwrap();

        assert!(result.truncated);
        assert_eq!(result.content.len(), 10);
    }

    #[test]
    fn test_read_file_binary_denied() {
        let temp = TempDir::new().unwrap();
        // PNG extension triggers binary detection even with short content
        fs::write(temp.path().join("image.png"), b"PNG").unwrap();

        let tool = ReadFileTool::new();
        let result = tool.read_file(&ReadFileOptions {
            path: temp.path().join("image.png").to_string_lossy().to_string(),
            line_start: None,
            line_end: None,
            max_bytes: None,
        });
        assert!(
            matches!(result, Err(Error::BinaryFile(_))),
            "Got {:?}",
            result
        );
    }

    #[test]
    fn test_read_file_directory_denied() {
        let temp = TempDir::new().unwrap();
        let tool = ReadFileTool::new();
        let result = tool.read_file(&ReadFileOptions {
            path: temp.path().to_string_lossy().to_string(),
            line_start: None,
            line_end: None,
            max_bytes: None,
        });
        assert!(matches!(result, Err(Error::NotADirectory(_))));
    }

    #[test]
    fn test_read_file_workspace_boundary() {
        let temp1 = TempDir::new().unwrap();
        let temp2 = TempDir::new().unwrap();

        // Create a file inside temp2 (outside temp1 workspace)
        fs::write(temp2.path().join("outside.txt"), "outside content").unwrap();

        let workspace_info = create_workspace_with_gitignore(temp1.path());
        let tool = ReadFileTool::new().with_workspace(&workspace_info);

        // Try to read a file outside the workspace
        let result = tool.read_file(&ReadFileOptions {
            path: temp2
                .path()
                .join("outside.txt")
                .to_string_lossy()
                .to_string(),
            line_start: None,
            line_end: None,
            max_bytes: None,
        });

        assert!(result.is_err());
        if let Err(Error::OutsideWorkspace(_)) = result {
            // Expected
        } else {
            panic!("Expected OutsideWorkspace error, got {:?}", result);
        }
    }

    #[test]
    fn test_read_file_respects_gitignore() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("visible.txt"), "visible").unwrap();
        fs::write(temp.path().join("secret.txt"), "secret").unwrap();
        fs::write(temp.path().join(".gitignore"), "secret.txt\n").unwrap();

        let mut tool = ReadFileTool::new();
        tool.ignore_rules.load_gitignore(temp.path());
        tool.ignore_rules.load_chatbotignore(temp.path());

        let result = tool.read_file(&ReadFileOptions {
            path: temp.path().join("secret.txt").to_string_lossy().to_string(),
            line_start: None,
            line_end: None,
            max_bytes: None,
        });

        assert!(matches!(result, Err(Error::PermissionDenied(_))));
    }

    #[test]
    fn test_read_file_line_range_out_of_bounds() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("test.txt"), "Line1\nLine2\nLine3").unwrap();

        let tool = ReadFileTool::new();
        let result = tool
            .read_file(&ReadFileOptions {
                path: temp.path().join("test.txt").to_string_lossy().to_string(),
                line_start: Some(10),
                line_end: Some(20),
                max_bytes: None,
            })
            .unwrap();

        assert!(result.content.is_empty());
    }

    #[test]
    fn test_read_file_single_line_range() {
        let temp = TempDir::new().unwrap();
        fs::write(
            temp.path().join("test.txt"),
            "Line1\nLine2\nLine3\nLine4\nLine5",
        )
        .unwrap();

        let tool = ReadFileTool::new();
        let result = tool
            .read_file(&ReadFileOptions {
                path: temp.path().join("test.txt").to_string_lossy().to_string(),
                line_start: Some(3),
                line_end: Some(3),
                max_bytes: None,
            })
            .unwrap();

        assert_eq!(result.content, "Line3");
        assert_eq!(result.lines, 1);
    }
}
