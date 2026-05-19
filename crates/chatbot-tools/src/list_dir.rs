use crate::error::{Error, Result};
use chatbot_context::{IgnoreRules, WorkspaceInfo};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ListDirOptions {
    pub path: String,
    pub max_depth: Option<usize>,
    pub include_metadata: bool,
    pub max_entries: Option<usize>,
    pub follow_symlinks: bool,
}

impl Default for ListDirOptions {
    fn default() -> Self {
        Self {
            path: String::new(),
            max_depth: Some(10),
            include_metadata: false,
            max_entries: Some(10000),
            follow_symlinks: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: u64,
    pub modified: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SymlinkPolicy {
    Deny,
    Allow,
    Follow,
}

pub struct ListDirTool {
    ignore_rules: IgnoreRules,
    workspace_root: Option<PathBuf>,
    max_depth: usize,
    max_entries: usize,
    symlink_policy: SymlinkPolicy,
}

impl ListDirTool {
    pub fn new() -> Self {
        Self {
            ignore_rules: IgnoreRules::new(),
            workspace_root: None,
            max_depth: 10,
            max_entries: 10000,
            symlink_policy: SymlinkPolicy::Deny,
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

    pub fn with_max_depth(mut self, depth: usize) -> Self {
        self.max_depth = depth;
        self
    }

    pub fn with_max_entries(mut self, max: usize) -> Self {
        self.max_entries = max;
        self
    }

    pub fn with_symlink_policy(mut self, policy: SymlinkPolicy) -> Self {
        self.symlink_policy = policy;
        self
    }

    pub fn list_dir(&self, options: &ListDirOptions) -> Result<Vec<FileEntry>> {
        let root = PathBuf::from(&options.path);

        if !root.exists() {
            return Err(Error::PathNotFound(options.path.clone()));
        }

        if !root.is_dir() {
            return Err(Error::NotADirectory(options.path.clone()));
        }

        if let Some(ref ws_root) = self.workspace_root {
            if !root.starts_with(ws_root) && !self.is_subpath_of_workspace(&root, ws_root) {
                return Err(Error::OutsideWorkspace(options.path.clone()));
            }
        }

        let depth = options.max_depth.unwrap_or(self.max_depth);
        let max_entries = options.max_entries.unwrap_or(self.max_entries);
        let follow_symlinks =
            options.follow_symlinks || matches!(self.symlink_policy, SymlinkPolicy::Follow);

        let mut entries = Vec::new();
        let mut symlink_targets: Vec<PathBuf> = Vec::new();
        self.walk_dir(
            &root,
            0,
            depth,
            max_entries,
            follow_symlinks,
            &mut entries,
            &mut symlink_targets,
        )?;

        Ok(entries)
    }

    fn is_subpath_of_workspace(&self, path: &Path, workspace_root: &Path) -> bool {
        path.starts_with(workspace_root) || path == workspace_root
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_dir(
        &self,
        dir: &Path,
        current_depth: usize,
        max_depth: usize,
        mut remaining_entries: usize,
        follow_symlinks: bool,
        entries: &mut Vec<FileEntry>,
        symlink_targets: &mut Vec<PathBuf>,
    ) -> Result<()> {
        if current_depth >= max_depth {
            return Ok(());
        }

        if remaining_entries == 0 {
            return Ok(());
        }

        if let Some(ref ws_root) = self.workspace_root {
            if !self.is_subpath_of_workspace(dir, ws_root) {
                return Ok(());
            }
        }

        let read_dir = std::fs::read_dir(dir)
            .map_err(|e| Error::IoError(format!("Failed to read directory: {}", e)))?;

        for entry in read_dir.flatten() {
            if remaining_entries == 0 {
                break;
            }

            let path = entry.path();
            let file_name = path.file_name().unwrap_or_default().to_string_lossy();

            if file_name.starts_with('.') {
                continue;
            }

            if self.ignore_rules.is_ignored(&path) {
                continue;
            }

            let metadata = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };

            let is_symlink = metadata.file_type().is_symlink();

            if is_symlink {
                match self.symlink_policy {
                    SymlinkPolicy::Deny => continue,
                    SymlinkPolicy::Allow => {
                        // Allow symlinks but don't follow them
                    }
                    SymlinkPolicy::Follow => {
                        if let Ok(target) = path.read_link() {
                            symlink_targets.push(target);
                        }
                        if !follow_symlinks {
                            continue;
                        }
                    }
                }
            }

            let size = metadata.len();
            let modified = metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs());

            let path_str = path.to_string_lossy();
            entries.push(FileEntry {
                path: path_str.to_string(),
                is_dir: metadata.is_dir(),
                is_symlink,
                size,
                modified,
            });

            remaining_entries -= 1;

            if metadata.is_dir() && !is_symlink {
                self.walk_dir(
                    &path,
                    current_depth + 1,
                    max_depth,
                    remaining_entries,
                    follow_symlinks,
                    entries,
                    symlink_targets,
                )?;
            }
        }

        Ok(())
    }
}

impl Default for ListDirTool {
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
        fs::write(&gitignore_path, "ignored_dir/\n*.log\n").unwrap();
        WorkspaceInfo::new(root.to_path_buf())
    }

    #[test]
    fn test_list_dir_empty() {
        let temp = TempDir::new().unwrap();
        let tool = ListDirTool::new();
        let result = tool
            .list_dir(&ListDirOptions {
                path: temp.path().to_string_lossy().to_string(),
                max_depth: None,
                include_metadata: false,
                max_entries: None,
                follow_symlinks: false,
            })
            .unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn test_list_dir_with_files() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("test.txt"), "content").unwrap();
        fs::create_dir(temp.path().join("subdir")).unwrap();
        fs::write(temp.path().join("subdir/inner.txt"), "inner").unwrap();

        let tool = ListDirTool::new();
        let result = tool
            .list_dir(&ListDirOptions {
                path: temp.path().to_string_lossy().to_string(),
                max_depth: Some(2),
                include_metadata: true,
                max_entries: None,
                follow_symlinks: false,
            })
            .unwrap();

        assert!(result.len() >= 2, "Expected at least 2 files");
    }

    #[test]
    fn test_list_dir_max_depth() {
        let temp = TempDir::new().unwrap();
        fs::create_dir_all(temp.path().join("a/b/c")).unwrap();
        fs::write(temp.path().join("a/b/c/deep.txt"), "deep").unwrap();

        let tool = ListDirTool::new();
        let result = tool
            .list_dir(&ListDirOptions {
                path: temp.path().to_string_lossy().to_string(),
                max_depth: Some(1),
                include_metadata: false,
                max_entries: None,
                follow_symlinks: false,
            })
            .unwrap();

        // Should only get entries at depth 0 and 1, not deep.txt
        let paths: Vec<&str> = result.iter().map(|e| e.path.as_str()).collect();
        assert!(!paths.iter().any(|p| p.contains("deep.txt")));
    }

    #[test]
    fn test_list_dir_nonexistent() {
        let tool = ListDirTool::new();
        let result = tool.list_dir(&ListDirOptions {
            path: "/nonexistent/path".to_string(),
            max_depth: None,
            include_metadata: false,
            max_entries: None,
            follow_symlinks: false,
        });
        assert!(result.is_err());
    }

    #[test]
    fn test_list_dir_respects_gitignore() {
        let temp = TempDir::new().unwrap();
        fs::create_dir_all(temp.path().join("ignored_dir")).unwrap();
        fs::write(temp.path().join("ignored_dir/secret.txt"), "secret").unwrap();
        fs::write(temp.path().join("keep.txt"), "keep").unwrap();
        fs::write(temp.path().join(".gitignore"), "ignored_dir/\n").unwrap();

        let mut tool = ListDirTool::new();
        tool.ignore_rules.load_gitignore(temp.path());
        tool.ignore_rules.load_chatbotignore(temp.path());

        let result = tool
            .list_dir(&ListDirOptions {
                path: temp.path().to_string_lossy().to_string(),
                max_depth: Some(10),
                include_metadata: false,
                max_entries: None,
                follow_symlinks: false,
            })
            .unwrap();

        let paths: Vec<&str> = result.iter().map(|e| e.path.as_str()).collect();
        assert!(
            paths.iter().any(|p| p.ends_with("keep.txt")),
            "Should find keep.txt"
        );
        assert!(
            !paths.iter().any(|p| p.contains("ignored_dir")),
            "Should not find ignored_dir"
        );
    }

    #[test]
    fn test_list_dir_workspace_boundary() {
        let temp1 = TempDir::new().unwrap();
        let temp2 = TempDir::new().unwrap();

        let workspace_info = create_workspace_with_gitignore(temp1.path());

        let tool = ListDirTool::new().with_workspace(&workspace_info);
        let result = tool.list_dir(&ListDirOptions {
            path: temp2.path().to_string_lossy().to_string(),
            max_depth: None,
            include_metadata: false,
            max_entries: None,
            follow_symlinks: false,
        });

        assert!(result.is_err());
        if let Err(Error::OutsideWorkspace(_)) = result {
            // Expected
        } else {
            panic!("Expected OutsideWorkspace error");
        }
    }

    #[test]
    fn test_list_dir_symlink_deny() {
        let temp = TempDir::new().unwrap();
        let target = temp.path().join("target.txt");
        fs::write(&target, "content").unwrap();
        let link = temp.path().join("link.txt");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let tool = ListDirTool::new().with_symlink_policy(SymlinkPolicy::Deny);
        let result = tool
            .list_dir(&ListDirOptions {
                path: temp.path().to_string_lossy().to_string(),
                max_depth: Some(10),
                include_metadata: false,
                max_entries: None,
                follow_symlinks: false,
            })
            .unwrap();

        let paths: Vec<&str> = result.iter().map(|e| e.path.as_str()).collect();
        assert!(
            paths.iter().any(|p| p.ends_with("target.txt")),
            "Should find target"
        );
        #[cfg(unix)]
        assert!(
            !paths.iter().any(|p| p.ends_with("link.txt")),
            "Should not find symlink when denied"
        );
    }

    #[test]
    fn test_list_dir_max_entries_limit() {
        let temp = TempDir::new().unwrap();
        for i in 0..20 {
            fs::write(temp.path().join(format!("file{}.txt", i)), "content").unwrap();
        }

        let tool = ListDirTool::new();
        let result = tool
            .list_dir(&ListDirOptions {
                path: temp.path().to_string_lossy().to_string(),
                max_depth: Some(1),
                include_metadata: false,
                max_entries: Some(5),
                follow_symlinks: false,
            })
            .unwrap();

        assert!(result.len() <= 5, "Should respect max_entries limit");
    }

    #[test]
    fn test_list_dir_hidden_files_skipped() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join(".hidden"), "hidden").unwrap();
        fs::write(temp.path().join("visible.txt"), "visible").unwrap();

        let tool = ListDirTool::new();
        let result = tool
            .list_dir(&ListDirOptions {
                path: temp.path().to_string_lossy().to_string(),
                max_depth: Some(1),
                include_metadata: false,
                max_entries: None,
                follow_symlinks: false,
            })
            .unwrap();

        let paths: Vec<&str> = result.iter().map(|e| e.path.as_str()).collect();
        assert!(paths.iter().any(|p| p.ends_with("visible.txt")));
        assert!(!paths.iter().any(|p| p.ends_with(".hidden")));
    }

    #[test]
    fn test_list_dir_binary_detection() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("code.rs"), "fn main() {}").unwrap();
        // Use .dat extension to avoid binary extension filtering
        // but write actual binary content (null bytes)
        let bin_path = temp.path().join("data.dat");
        fs::write(&bin_path, b"\x00\x01\x02\x03binary").unwrap();

        let tool = ListDirTool::new();
        let result = tool
            .list_dir(&ListDirOptions {
                path: temp.path().to_string_lossy().to_string(),
                max_depth: Some(1),
                include_metadata: true,
                max_entries: None,
                follow_symlinks: false,
            })
            .unwrap();

        // Should find both files (binary content doesn't trigger extension filtering)
        assert!(
            result.len() >= 2,
            "Should find code.rs and data.dat, found: {:?}",
            result.iter().map(|e| &e.path).collect::<Vec<_>>()
        );
    }
}
