use crate::error::{Error, Result};
use chatbot_context::WorkspaceInfo;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GitStatusOptions {
    pub path: Option<String>,
    pub include_stash: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitStatusResult {
    pub is_repo: bool,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub staged_files: Vec<GitFileStatus>,
    pub unstaged_files: Vec<GitFileStatus>,
    pub untracked_files: Vec<String>,
    pub conflicted_files: Vec<String>,
    pub clean: bool,
    pub is_dirty: bool,
    pub ahead: usize,
    pub behind: usize,
    pub stash_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitFileStatus {
    pub path: String,
    pub status: String,
    pub old_mode: Option<String>,
    pub new_mode: Option<String>,
    pub old_path: Option<String>,
    pub new_path: Option<String>,
}

pub struct GitStatusTool {
    workspace_root: Option<PathBuf>,
}

impl GitStatusTool {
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

    pub fn git_status(&self, options: &GitStatusOptions) -> Result<GitStatusResult> {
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

        // Get branch name
        let branch_output = std::process::Command::new("git")
            .args(["branch", "--show-current"])
            .current_dir(&path)
            .output();

        let branch = branch_output.ok().and_then(|o| {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        });

        // Get HEAD commit hash
        let head_output = std::process::Command::new("git")
            .args(["rev-parse", "--short", "HEAD"])
            .current_dir(&path)
            .output();

        let head = head_output.ok().and_then(|o| {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if s.is_empty() || s.starts_with("fatal") {
                None
            } else {
                Some(s)
            }
        });

        // Get ahead/behind count vs upstream
        let (ahead, behind) = self.get_ahead_behind(&path);

        // Get stash count
        let stash_count = if options.include_stash {
            self.get_stash_count(&path)
        } else {
            0
        };

        // Get porcelain status
        let output = std::process::Command::new("git")
            .args(["status", "--porcelain=v1"])
            .current_dir(&path)
            .output()
            .map_err(|e| Error::IoError(format!("Failed to execute git status: {}", e)))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("fatal: not a git repository") {
                return Ok(GitStatusResult {
                    is_repo: false,
                    branch: None,
                    head: None,
                    staged_files: vec![],
                    unstaged_files: vec![],
                    untracked_files: vec![],
                    conflicted_files: vec![],
                    clean: true,
                    is_dirty: false,
                    ahead: 0,
                    behind: 0,
                    stash_count: 0,
                });
            }
            return Err(Error::IoError(format!("git status failed: {}", stderr)));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut staged_files = Vec::new();
        let mut unstaged_files = Vec::new();
        let mut untracked_files = Vec::new();
        let mut conflicted_files = Vec::new();
        let mut is_dirty = false;

        for line in stdout.lines() {
            if line.is_empty() {
                continue;
            }

            // Porcelain v1 format: XY path
            // X = index status, Y = worktree status
            if line.len() < 3 {
                continue;
            }

            let (status, path_str) = line.split_at(2);
            let path_str = path_str.trim();

            let index_status = status.chars().next().unwrap_or(' ');
            let worktree_status = status.chars().nth(1).unwrap_or(' ');

            // Check for conflicts (UU, AA, DD, etc.)
            if index_status == 'u'
                || worktree_status == 'u'
                || (index_status == 'A' && worktree_status == 'A')
            {
                conflicted_files.push(path_str.to_string());
                is_dirty = true;
                continue;
            }

            // Untracked files (??)
            if index_status == '?' && worktree_status == '?' {
                untracked_files.push(path_str.to_string());
                is_dirty = true;
                continue;
            }

            // Staged changes (X is not space, Y is space)
            if index_status != ' ' && worktree_status == ' ' {
                let status_str = self.status_char_to_string(index_status);
                let (old_path, new_path) = self.extract_renamed_info(index_status, path_str);
                staged_files.push(GitFileStatus {
                    path: path_str.to_string(),
                    status: status_str,
                    old_mode: None,
                    new_mode: None,
                    old_path,
                    new_path,
                });
                is_dirty = true;
            }
            // Staged AND unstaged changes (both X and Y are not space)
            else if index_status != ' ' && worktree_status != ' ' {
                let status_str = format!(
                    "{}{}",
                    self.status_char_to_string(index_status),
                    self.status_char_to_string(worktree_status)
                );
                unstaged_files.push(GitFileStatus {
                    path: path_str.to_string(),
                    status: status_str,
                    old_mode: None,
                    new_mode: None,
                    old_path: None,
                    new_path: None,
                });
                is_dirty = true;
            }
            // Unstaged changes (X is space, Y is not space)
            else if index_status == ' ' && worktree_status != ' ' {
                let status_str = self.status_char_to_string(worktree_status);
                unstaged_files.push(GitFileStatus {
                    path: path_str.to_string(),
                    status: status_str,
                    old_mode: None,
                    new_mode: None,
                    old_path: None,
                    new_path: None,
                });
                is_dirty = true;
            }
        }

        Ok(GitStatusResult {
            is_repo: true,
            branch,
            head,
            staged_files,
            unstaged_files,
            untracked_files,
            conflicted_files,
            clean: !is_dirty,
            is_dirty,
            ahead,
            behind,
            stash_count,
        })
    }

    fn status_char_to_string(&self, c: char) -> String {
        match c {
            'M' => "modified".to_string(),
            'A' => "added".to_string(),
            'D' => "deleted".to_string(),
            'R' => "renamed".to_string(),
            'C' => "copied".to_string(),
            'U' => "unmerged".to_string(),
            '?' => "untracked".to_string(),
            _ => format!("unknown({})", c),
        }
    }

    fn extract_renamed_info(
        &self,
        status: char,
        path_str: &str,
    ) -> (Option<String>, Option<String>) {
        if status == 'R' || status == 'C' {
            if let Some(from) = path_str.find(" -> ") {
                return (
                    Some(path_str[..from].to_string()),
                    Some(path_str[from + 4..].to_string()),
                );
            }
        }
        (None, Some(path_str.to_string()))
    }

    fn get_ahead_behind(&self, path: &Path) -> (usize, usize) {
        let output = std::process::Command::new("git")
            .args(["rev-list", "--left-right", "--count", "@{upstream}...HEAD"])
            .current_dir(path)
            .output();

        output
            .ok()
            .and_then(|o| {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                let parts: Vec<&str> = s.split_whitespace().collect();
                if parts.len() >= 2 {
                    let ahead = parts[0].parse().unwrap_or(0);
                    let behind = parts[1].parse().unwrap_or(0);
                    return Some((ahead, behind));
                }
                None
            })
            .unwrap_or((0, 0))
    }

    fn get_stash_count(&self, path: &Path) -> usize {
        let output = std::process::Command::new("git")
            .args(["stash", "list", "--format=%gd"])
            .current_dir(path)
            .output();

        output
            .ok()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .filter(|line| !line.is_empty())
                    .count()
            })
            .unwrap_or(0)
    }
}

impl Default for GitStatusTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn create_workspace(root: &Path) -> WorkspaceInfo {
        WorkspaceInfo::new(root.to_path_buf())
    }

    #[test]
    fn test_git_status_non_repo() {
        let temp = TempDir::new().unwrap();
        let tool = GitStatusTool::new();
        let result = tool
            .git_status(&GitStatusOptions {
                path: Some(temp.path().to_string_lossy().to_string()),
                include_stash: false,
            })
            .unwrap();
        assert!(!result.is_repo);
        assert!(result.clean);
    }

    #[test]
    fn test_git_status_clean_repo() {
        let temp = TempDir::new().unwrap();
        git2::Repository::init(temp.path()).unwrap();

        let workspace_info = create_workspace(temp.path());
        let tool = GitStatusTool::new().with_workspace(&workspace_info);
        let result = tool
            .git_status(&GitStatusOptions {
                path: Some(temp.path().to_string_lossy().to_string()),
                include_stash: false,
            })
            .unwrap();
        assert!(result.is_repo);
        assert!(result.clean);
        assert!(result.branch.is_some());
        // HEAD might be None in a fresh repo without commits
    }

    #[test]
    fn test_git_status_with_changes() {
        let temp = TempDir::new().unwrap();
        git2::Repository::init(temp.path()).unwrap();
        fs::write(temp.path().join("test.txt"), "content").unwrap();

        let workspace_info = create_workspace(temp.path());
        let tool = GitStatusTool::new().with_workspace(&workspace_info);
        let result = tool
            .git_status(&GitStatusOptions {
                path: Some(temp.path().to_string_lossy().to_string()),
                include_stash: false,
            })
            .unwrap();
        assert!(result.is_repo);
        assert!(result.is_dirty);
        assert!(!result.untracked_files.is_empty() || !result.unstaged_files.is_empty());
    }

    #[test]
    fn test_git_status_staged_changes() {
        let temp = TempDir::new().unwrap();
        git2::Repository::init(temp.path()).unwrap();
        let file_path = temp.path().join("test.txt");
        fs::write(&file_path, "content").unwrap();

        // Stage the file
        std::process::Command::new("git")
            .args(["add", "test.txt"])
            .current_dir(temp.path())
            .output()
            .unwrap();

        let workspace_info = create_workspace(temp.path());
        let tool = GitStatusTool::new().with_workspace(&workspace_info);
        let result = tool
            .git_status(&GitStatusOptions {
                path: Some(temp.path().to_string_lossy().to_string()),
                include_stash: false,
            })
            .unwrap();

        assert!(result.is_repo);
        assert!(!result.staged_files.is_empty() || !result.unstaged_files.is_empty());
    }

    #[test]
    fn test_git_status_outside_workspace() {
        let temp1 = TempDir::new().unwrap();
        let temp2 = TempDir::new().unwrap();

        git2::Repository::init(temp1.path()).unwrap();

        let workspace_info = create_workspace(temp1.path());
        let tool = GitStatusTool::new().with_workspace(&workspace_info);

        let result = tool.git_status(&GitStatusOptions {
            path: Some(temp2.path().to_string_lossy().to_string()),
            include_stash: false,
        });
        assert!(matches!(result, Err(Error::OutsideWorkspace(_))));
    }

    #[test]
    fn test_git_status_conflicted_files() {
        let temp = TempDir::new().unwrap();
        git2::Repository::init(temp.path()).unwrap();

        let workspace_info = create_workspace(temp.path());
        let tool = GitStatusTool::new().with_workspace(&workspace_info);
        let result = tool
            .git_status(&GitStatusOptions {
                path: Some(temp.path().to_string_lossy().to_string()),
                include_stash: false,
            })
            .unwrap();

        // Even clean repo should have empty conflicted_files
        assert!(result.conflicted_files.is_empty());
    }

    #[test]
    fn test_git_status_ahead_behind_zero() {
        let temp = TempDir::new().unwrap();
        git2::Repository::init(temp.path()).unwrap();

        let workspace_info = create_workspace(temp.path());
        let tool = GitStatusTool::new().with_workspace(&workspace_info);
        let result = tool
            .git_status(&GitStatusOptions {
                path: Some(temp.path().to_string_lossy().to_string()),
                include_stash: false,
            })
            .unwrap();

        // Fresh repo should have 0 ahead/behind (or error if no upstream)
        assert_eq!(result.ahead, 0);
        assert_eq!(result.behind, 0);
    }
}
