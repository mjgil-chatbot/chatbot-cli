use crate::error::{Error, Result};
use chatbot_context::WorkspaceInfo;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitApplyPatchOptions {
    pub patch: String,
    pub path: Option<String>,
    pub dry_run: bool,
    pub check_index: bool,
    pub ignore_whitespace: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitApplyPatchResult {
    pub success: bool,
    pub applied: bool,
    pub conflicts: Vec<String>,
    pub files_modified: Vec<String>,
    pub patch_level: i32,
}

pub struct GitApplyPatchTool {
    workspace_root: Option<PathBuf>,
}

impl GitApplyPatchTool {
    pub fn new() -> Self {
        Self {
            workspace_root: None,
        }
    }

    pub fn with_workspace(mut self, workspace_info: &WorkspaceInfo) -> Self {
        if let Some(root) = workspace_info.primary_root() {
            self.workspace_root = Some(root.path.clone());
        }
        self
    }

    pub fn git_apply_patch(&self, options: &GitApplyPatchOptions) -> Result<GitApplyPatchResult> {
        let path = options.path.as_ref().map(PathBuf::from).unwrap_or_else(|| {
            self.workspace_root
                .clone()
                .unwrap_or_else(|| PathBuf::from("."))
        });

        if let Some(ref root) = self.workspace_root {
            if !path.starts_with(root) {
                return Err(Error::OutsideWorkspace(path.to_string_lossy().to_string()));
            }
        }

        if !path.exists() {
            return Err(Error::PathNotFound(path.to_string_lossy().to_string()));
        }

        let check_output = std::process::Command::new("git")
            .args(["apply", "--check", "--verbose"])
            .current_dir(&path)
            .output();

        match check_output {
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                if !output.status.success() {
                    return Ok(GitApplyPatchResult {
                        success: false,
                        applied: false,
                        conflicts: vec![stderr.to_string()],
                        files_modified: vec![],
                        patch_level: 1,
                    });
                }
            }
            Err(e) => {
                return Err(Error::IoError(format!("Failed to check patch: {}", e)));
            }
        }

        if options.dry_run {
            return Ok(GitApplyPatchResult {
                success: true,
                applied: false,
                conflicts: vec![],
                files_modified: vec![],
                patch_level: 1,
            });
        }

        let mut args = vec!["apply"];
        if options.check_index {
            args.push("--index");
        }
        if options.ignore_whitespace {
            args.push("--ignore-whitespace");
        }
        args.push("--verbose");

        let mut cmd = std::process::Command::new("git");
        cmd.args(&args)
            .current_dir(&path)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|e| Error::IoError(format!("Failed to spawn git apply: {}", e)))?;

        if let Some(ref mut stdin) = child.stdin {
            stdin
                .write_all(options.patch.as_bytes())
                .map_err(|e| Error::IoError(format!("Failed to write patch to stdin: {}", e)))?;
        }

        let output = child
            .wait_with_output()
            .map_err(|e| Error::IoError(format!("Failed to wait for git apply: {}", e)))?;

        let stderr = String::from_utf8_lossy(&output.stderr);
        if output.status.success() {
            let mut files_modified = vec![];
            for line in stderr.lines() {
                if line.starts_with("Adding")
                    || line.starts_with("Removing")
                    || line.starts_with("Rewriting")
                {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 2 {
                        files_modified.push(parts[1].to_string());
                    }
                }
            }
            Ok(GitApplyPatchResult {
                success: true,
                applied: true,
                conflicts: vec![],
                files_modified,
                patch_level: 1,
            })
        } else {
            Ok(GitApplyPatchResult {
                success: false,
                applied: false,
                conflicts: vec![stderr.to_string()],
                files_modified: vec![],
                patch_level: 1,
            })
        }
    }
}

impl Default for GitApplyPatchTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use tempfile::TempDir;

    fn create_workspace(root: &Path) -> WorkspaceInfo {
        WorkspaceInfo::new(root.to_path_buf())
    }

    #[test]
    fn test_git_apply_patch_dry_run() {
        let temp = TempDir::new().unwrap();
        git2::Repository::init(temp.path()).unwrap();

        let tool = GitApplyPatchTool::new();
        let result = tool.git_apply_patch(&GitApplyPatchOptions {
            patch: "diff --git a/nonexistent.txt b/nonexistent.txt\nindex 0000000..1234567 100644\n--- a/nonexistent.txt\n+++ b/nonexistent.txt\n@@ -1 +1 @@\n-old\n+new".to_string(),
            path: Some(temp.path().to_string_lossy().to_string()),
            dry_run: false,
            check_index: false,
            ignore_whitespace: false,
        }).unwrap();
        assert!(!result.success);
    }

    #[test]
    fn test_git_apply_patch_invalid() {
        let temp = TempDir::new().unwrap();
        git2::Repository::init(temp.path()).unwrap();

        let tool = GitApplyPatchTool::new();
        let result = tool
            .git_apply_patch(&GitApplyPatchOptions {
                patch: "invalid patch content".to_string(),
                path: Some(temp.path().to_string_lossy().to_string()),
                dry_run: false,
                check_index: false,
                ignore_whitespace: false,
            })
            .unwrap();
        assert!(!result.success);
    }

    #[test]
    fn test_git_apply_patch_dry_run_real_file() {
        let temp = TempDir::new().unwrap();
        git2::Repository::init(temp.path()).unwrap();
        std::fs::write(temp.path().join("test.txt"), "old content").unwrap();

        let tool = GitApplyPatchTool::new();
        let result = tool.git_apply_patch(&GitApplyPatchOptions {
            patch: "diff --git a/test.txt b/test.txt\nindex 1234567..abcdefg 100644\n--- a/test.txt\n+++ b/test.txt\n@@ -1 +1 @@\n-old content\n+new content".to_string(),
            path: Some(temp.path().to_string_lossy().to_string()),
            dry_run: true,
            check_index: false,
            ignore_whitespace: false,
        });
        assert!(result.is_ok());
    }

    #[test]
    fn test_git_apply_patch_outside_workspace() {
        let temp1 = TempDir::new().unwrap();
        let temp2 = TempDir::new().unwrap();

        git2::Repository::init(temp1.path()).unwrap();

        let workspace_info = create_workspace(temp1.path());
        let tool = GitApplyPatchTool::new().with_workspace(&workspace_info);

        let result = tool.git_apply_patch(&GitApplyPatchOptions {
            patch: "--- a/test.txt\n+++ b/test.txt".to_string(),
            path: Some(temp2.path().to_string_lossy().to_string()),
            dry_run: true,
            check_index: false,
            ignore_whitespace: false,
        });
        assert!(matches!(result, Err(Error::OutsideWorkspace(_))));
    }
}
