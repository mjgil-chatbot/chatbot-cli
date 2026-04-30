use crate::error::{Error, Result};
use chatbot_context::WorkspaceInfo;
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitDiffOptions {
    pub path: Option<String>,
    pub base: Option<String>,
    pub target: Option<String>,
    pub staged: bool,
    pub file: Option<String>,
    pub include_binary: bool,
    pub commit_range: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitDiffResult {
    pub files: Vec<GitDiffFile>,
    pub has_diff: bool,
    pub total_changes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitDiffFile {
    pub path: String,
    pub old_path: Option<String>,
    pub new_path: Option<String>,
    pub status: String,
    pub hunks: Vec<GitDiffHunk>,
    pub is_binary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitDiffHunk {
    pub old_start: u32,
    pub old_count: u32,
    pub new_start: u32,
    pub new_count: u32,
    pub lines: Vec<GitDiffLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitDiffLine {
    pub line_type: String,
    pub content: String,
    pub old_line_no: Option<u32>,
    pub new_line_no: Option<u32>,
}

pub struct GitDiffTool {
    workspace_root: Option<PathBuf>,
}

impl GitDiffTool {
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

    pub fn git_diff(&self, options: &GitDiffOptions) -> Result<GitDiffResult> {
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

        // Build diff arguments
        let mut args = vec!["diff"];

        // Handle commit range (e.g., "abc..def")
        if let Some(ref range) = options.commit_range {
            let parts: Vec<&str> = range.split("..").collect();
            if parts.len() == 2 {
                args.push(parts[0]);
                args.push(parts[1]);
            } else {
                args.push(range);
            }
        } else {
            if options.staged {
                args.push("--cached");
            }
            if let Some(ref base) = options.base {
                args.push(base);
            }
            if let Some(ref target) = options.target {
                args.push(target);
            }
        }

        // Add file filter if specified
        if let Some(ref file) = options.file {
            args.push("--");
            args.push(file);
        }

        if !options.include_binary {
            args.push("--binary");
        }

        args.push("--unified=3");

        let output = std::process::Command::new("git")
            .args(&args)
            .current_dir(&path)
            .output()
            .map_err(|e| Error::IoError(format!("Failed to execute git diff: {}", e)))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(Error::IoError(format!("git diff failed: {}", stderr)));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);

        if stdout.trim().is_empty() {
            return Ok(GitDiffResult {
                files: vec![],
                has_diff: false,
                total_changes: 0,
            });
        }

        let files = self.parse_unified_diff(&stdout)?;
        let total_changes = files
            .iter()
            .map(|f| f.hunks.iter().map(|h| h.lines.len()).sum::<usize>())
            .sum();

        Ok(GitDiffResult {
            files,
            has_diff: true,
            total_changes,
        })
    }

    fn parse_unified_diff(&self, diff: &str) -> Result<Vec<GitDiffFile>> {
        let mut files = Vec::new();
        let mut current_file: Option<GitDiffFile> = None;
        let mut current_hunk: Option<GitDiffHunk> = None;
        for line in diff.lines() {
            if line.starts_with("diff --git") {
                if let Some(file) = current_file.take() {
                    if let Some(hunk) = current_hunk.take() {
                        let mut f = file.clone();
                        f.hunks.push(hunk);
                        files.push(f);
                    } else {
                        files.push(file);
                    }
                }
                let path_part = line.strip_prefix("diff --git a/").unwrap_or("");
                let path_parts: Vec<&str> = path_part.split(" b/").collect();
                let file_path = path_parts.last().unwrap_or(&path_part);
                current_file = Some(GitDiffFile {
                    path: file_path.to_string(),
                    old_path: None,
                    new_path: None,
                    status: "modified".to_string(),
                    hunks: vec![],
                    is_binary: false,
                });
                current_hunk = None;
            } else if line.starts_with("new file mode") || line.starts_with("deleted file mode") {
                if let Some(ref mut f) = current_file {
                    if line.starts_with("new file mode") {
                        f.status = "new".to_string();
                    } else {
                        f.status = "deleted".to_string();
                    }
                }
            } else if line.starts_with("rename from") {
                if let Some(ref mut f) = current_file {
                    f.old_path = Some(line.strip_prefix("rename from ").unwrap_or("").to_string());
                }
            } else if line.starts_with("rename to") {
                if let Some(ref mut f) = current_file {
                    f.new_path = Some(line.strip_prefix("rename to ").unwrap_or("").to_string());
                }
            } else if line.starts_with("Binary files") {
                if let Some(ref mut f) = current_file {
                    f.is_binary = true;
                }
            } else if line.starts_with("@@") {
                if let Some(hunk) = current_hunk.take() {
                    if let Some(ref mut f) = current_file {
                        f.hunks.push(hunk);
                    }
                }
                let parts: Vec<&str> = line.split("@@").collect();
                if parts.len() > 1 {
                    let range_part = parts[1].trim();
                    let (old_range, new_range) = if let Some(idx) = range_part.find('+') {
                        (&range_part[..idx], &range_part[idx + 1..])
                    } else {
                        (range_part, "")
                    };
                    let parse_range = |r: &str| -> (u32, u32) {
                        let r = r.trim().trim_start_matches('-');
                        let parts: Vec<&str> = r.split(',').collect();
                        let start: u32 = parts.first().and_then(|s| s.parse().ok()).unwrap_or(1);
                        let count: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
                        (start, count)
                    };
                    let (old_start, old_count) = parse_range(old_range);
                    let (new_start, new_count) = parse_range(new_range);
                    current_hunk = Some(GitDiffHunk {
                        old_start,
                        old_count,
                        new_start,
                        new_count,
                        lines: vec![],
                    });
                }
            } else if line.starts_with('-') && !line.starts_with("---") {
                if let Some(ref mut hunk) = current_hunk {
                    let old_line_no = hunk.old_start + hunk.lines.len() as u32;
                    hunk.lines.push(GitDiffLine {
                        line_type: "deleted".to_string(),
                        content: line[1..].to_string(),
                        old_line_no: Some(old_line_no),
                        new_line_no: None,
                    });
                }
            } else if line.starts_with('+') && !line.starts_with("+++") {
                if let Some(ref mut hunk) = current_hunk {
                    let new_line_no = hunk.new_start + hunk.lines.len() as u32;
                    hunk.lines.push(GitDiffLine {
                        line_type: "added".to_string(),
                        content: line[1..].to_string(),
                        old_line_no: None,
                        new_line_no: Some(new_line_no),
                    });
                }
            } else if let Some(stripped) = line.strip_prefix(' ') {
                if let Some(ref mut hunk) = current_hunk {
                    let old_line_no = hunk.old_start + hunk.lines.len() as u32;
                    let new_line_no = hunk.new_start + hunk.lines.len() as u32;
                    hunk.lines.push(GitDiffLine {
                        line_type: "context".to_string(),
                        content: stripped.to_string(),
                        old_line_no: Some(old_line_no),
                        new_line_no: Some(new_line_no),
                    });
                }
            } else if !line.starts_with("---") && !line.starts_with("+++") && !line.is_empty() {
                if let Some(ref mut hunk) = current_hunk {
                    hunk.lines.push(GitDiffLine {
                        line_type: "context".to_string(),
                        content: line.to_string(),
                        old_line_no: None,
                        new_line_no: None,
                    });
                }
            }
        }

        if let Some(hunk) = current_hunk.take() {
            if let Some(ref mut f) = current_file {
                f.hunks.push(hunk);
            }
        }
        if let Some(file) = current_file {
            files.push(file);
        }

        Ok(files)
    }
}

impl Default for GitDiffTool {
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
    fn test_git_diff_no_changes() {
        let temp = TempDir::new().unwrap();
        git2::Repository::init(temp.path()).unwrap();

        let workspace_info = create_workspace(temp.path());
        let tool = GitDiffTool::new().with_workspace(&workspace_info);
        let result = tool
            .git_diff(&GitDiffOptions {
                path: Some(temp.path().to_string_lossy().to_string()),
                base: None,
                target: None,
                staged: false,
                file: None,
                include_binary: false,
                commit_range: None,
            })
            .unwrap();
        assert!(!result.has_diff);
    }

    #[test]
    fn test_git_diff_with_changes() {
        let temp = TempDir::new().unwrap();
        let repo = git2::Repository::init(temp.path()).unwrap();
        fs::write(temp.path().join("test.txt"), "content").unwrap();

        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("test.txt")).unwrap();
        index.write().unwrap();

        let workspace_info = create_workspace(temp.path());
        let tool = GitDiffTool::new().with_workspace(&workspace_info);
        let result = tool
            .git_diff(&GitDiffOptions {
                path: Some(temp.path().to_string_lossy().to_string()),
                base: None,
                target: None,
                staged: true,
                file: None,
                include_binary: false,
                commit_range: None,
            })
            .unwrap();
        assert!(result.has_diff);
        assert!(result.total_changes > 0);
    }

    #[test]
    fn test_git_diff_outside_workspace() {
        let temp1 = TempDir::new().unwrap();
        let temp2 = TempDir::new().unwrap();

        git2::Repository::init(temp1.path()).unwrap();

        let workspace_info = create_workspace(temp1.path());
        let tool = GitDiffTool::new().with_workspace(&workspace_info);

        let result = tool.git_diff(&GitDiffOptions {
            path: Some(temp2.path().to_string_lossy().to_string()),
            base: None,
            target: None,
            staged: false,
            file: None,
            include_binary: false,
            commit_range: None,
        });
        assert!(matches!(result, Err(Error::OutsideWorkspace(_))));
    }

    #[test]
    fn test_git_diff_with_total_changes() {
        let temp = TempDir::new().unwrap();
        let repo = git2::Repository::init(temp.path()).unwrap();
        fs::write(temp.path().join("test.txt"), "line1\nline2\nline3\n").unwrap();

        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("test.txt")).unwrap();
        index.write().unwrap();

        let workspace_info = create_workspace(temp.path());
        let tool = GitDiffTool::new().with_workspace(&workspace_info);
        let result = tool
            .git_diff(&GitDiffOptions {
                path: Some(temp.path().to_string_lossy().to_string()),
                base: None,
                target: None,
                staged: true,
                file: None,
                include_binary: false,
                commit_range: None,
            })
            .unwrap();
        assert!(result.has_diff);
        assert!(result.total_changes > 0);
    }
}
