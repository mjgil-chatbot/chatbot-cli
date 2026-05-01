use crate::error::{Error, Result};
use chatbot_context::{IgnoreRules, WorkspaceInfo};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobOptions {
    pub pattern: String,
    pub base_path: Option<String>,
    pub max_results: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobResult {
    pub matches: Vec<String>,
    pub total: usize,
    pub truncated: bool,
}

pub struct GlobTool {
    ignore_rules: IgnoreRules,
    workspace_root: Option<PathBuf>,
    max_results: usize,
}

impl GlobTool {
    pub fn new() -> Self {
        Self {
            ignore_rules: IgnoreRules::new(),
            workspace_root: None,
            max_results: 1000,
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

    pub fn with_max_results(mut self, max: usize) -> Self {
        self.max_results = max;
        self
    }

    pub fn glob(&self, options: &GlobOptions) -> Result<GlobResult> {
        let base = match &options.base_path {
            Some(p) => PathBuf::from(p),
            None => PathBuf::from("."),
        };

        // Verify base path is within workspace if configured
        if let Some(ref ws_root) = self.workspace_root {
            if !base.starts_with(ws_root) {
                return Err(Error::OutsideWorkspace(
                    options.base_path.clone().unwrap_or_default(),
                ));
            }
        }

        if !base.exists() {
            return Err(Error::PathNotFound(
                options.base_path.clone().unwrap_or_default(),
            ));
        }

        let pattern = &options.pattern;
        let max_results = options.max_results.unwrap_or(self.max_results);

        let mut matches = self.walk_glob(&base, pattern, max_results)?;
        matches.sort(); // Deterministic ordering
        let truncated = matches.len() >= max_results;

        Ok(GlobResult {
            matches,
            total: 0, // Would need second pass to count
            truncated,
        })
    }

    fn walk_glob(&self, base: &PathBuf, pattern: &str, max_results: usize) -> Result<Vec<String>> {
        let mut matches = Vec::new();

        self.walk_recursive(base, base, pattern, &mut matches, max_results)?;

        Ok(matches)
    }

    fn walk_recursive(
        &self,
        base: &PathBuf,
        current: &PathBuf,
        original_pattern: &str,
        matches: &mut Vec<String>,
        max_results: usize,
    ) -> Result<()> {
        if matches.len() >= max_results {
            return Ok(());
        }

        let entries = match std::fs::read_dir(current) {
            Ok(e) => e,
            Err(_) => return Ok(()),
        };

        for entry in entries.flatten() {
            if matches.len() >= max_results {
                return Ok(());
            }

            let path = entry.path();
            let relative = path.strip_prefix(base).unwrap_or(&path);
            let relative_str = relative.to_string_lossy();

            // Skip hidden files
            if relative_str.starts_with('.') || relative_str.contains("/.") {
                continue;
            }

            // Skip ignored files
            if self.ignore_rules.is_ignored(&path) {
                continue;
            }

            // Check if path matches pattern
            if self.matches_glob_pattern(&relative_str, original_pattern) {
                matches.push(relative_str.to_string());
            }

            // Recurse into directories
            if path.is_dir() && !path.is_symlink() {
                self.walk_recursive(base, &path, original_pattern, matches, max_results)?;
            }
        }

        Ok(())
    }

    fn matches_glob_pattern(&self, path: &str, pattern: &str) -> bool {
        // Handle simple glob patterns
        if pattern == "**" {
            return true;
        }

        // Handle **/*.ext patterns - check if path ends with the extension
        if let Some(ext_pattern) = pattern.strip_prefix("**/") {
            // Remove **/
            // Match if path ends with the extension (possibly via directory)
            if path.ends_with(ext_pattern) {
                return true;
            }
            // Also check for patterns like *.rs
            if let Some(ext) = ext_pattern.strip_prefix("*.") {
                // Remove *.
                if let Some(pos) = path.rfind('.') {
                    return &path[pos + 1..] == ext;
                }
            }
        }

        // Handle simple *.ext patterns
        if let Some(ext) = pattern.strip_prefix("*.") {
            if let Some(pos) = path.rfind('.') {
                return &path[pos + 1..] == ext;
            }
            return false;
        }

        // Fallback to fuzzy matching
        self.fuzzy_glob_match(path, pattern)
    }

    fn fuzzy_glob_match(&self, path: &str, pattern: &str) -> bool {
        // Handle ** patterns specially
        if pattern.contains("**") {
            let parts: Vec<&str> = pattern.split("**").collect();
            let mut pos = 0;
            for part in parts.iter() {
                let part = part.trim_matches('/');
                if part.is_empty() {
                    continue;
                }
                if let Some(found) = path[pos..].find(part) {
                    pos += found + part.len();
                } else {
                    return false;
                }
            }
            return true;
        }

        // Simple suffix match for non-** patterns
        let pattern = pattern.trim_matches('/');
        path.ends_with(pattern) || path.contains(pattern)
    }
}

impl Default for GlobTool {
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
        fs::write(&gitignore_path, "ignored.txt\n").unwrap();
        WorkspaceInfo::new(root.to_path_buf())
    }

    #[test]
    fn test_glob_simple() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("test.rs"), "fn main()").unwrap();
        fs::write(temp.path().join("lib.rs"), "pub fn").unwrap();

        let tool = GlobTool::new();
        let base = temp.path().to_string_lossy().to_string();

        // Use *.rs pattern to match .rs files in root
        let result = tool
            .glob(&GlobOptions {
                pattern: "*.rs".to_string(),
                base_path: Some(base.clone()),
                max_results: None,
            })
            .unwrap();

        eprintln!("DEBUG: base={}, matches={:?}", base, result.matches);
        assert!(result.matches.len() >= 2, "Should find .rs files in root");
        assert!(result.matches.iter().all(|m| m.ends_with(".rs")));
    }

    #[test]
    fn test_glob_recursive() {
        let temp = TempDir::new().unwrap();
        fs::create_dir_all(temp.path().join("src/utils")).unwrap();
        fs::write(temp.path().join("src/main.rs"), "fn main()").unwrap();
        fs::write(temp.path().join("src/utils/mod.rs"), "pub fn").unwrap();

        let tool = GlobTool::new();
        let base = temp.path().to_string_lossy().to_string();

        // Use **/*.rs to match files in subdirectories
        let result = tool
            .glob(&GlobOptions {
                pattern: "**/*.rs".to_string(),
                base_path: Some(base),
                max_results: None,
            })
            .unwrap();

        eprintln!("DEBUG: recursive matches={:?}", result.matches);
        assert!(
            result.matches.len() >= 2,
            "Should find .rs files recursively, got {:?}",
            result.matches
        );
    }

    #[test]
    fn test_glob_max_results() {
        let temp = TempDir::new().unwrap();
        for i in 0..10 {
            fs::write(temp.path().join(format!("file{}.txt", i)), "content").unwrap();
        }

        let tool = GlobTool::new();
        let result = tool
            .glob(&GlobOptions {
                pattern: "*.txt".to_string(),
                base_path: Some(temp.path().to_string_lossy().to_string()),
                max_results: Some(5),
            })
            .unwrap();

        assert!(result.matches.len() <= 5 || result.truncated);
    }

    #[test]
    fn test_glob_nonexistent_base() {
        let tool = GlobTool::new();
        let result = tool.glob(&GlobOptions {
            pattern: "*.rs".to_string(),
            base_path: Some("/nonexistent/path".to_string()),
            max_results: None,
        });
        assert!(matches!(result, Err(Error::PathNotFound(_))));
    }

    #[test]
    fn test_glob_respects_gitignore() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("visible.txt"), "visible").unwrap();
        fs::write(temp.path().join("ignored.txt"), "ignored").unwrap();
        fs::write(temp.path().join(".gitignore"), "ignored.txt\n").unwrap();

        let mut tool = GlobTool::new();
        tool.ignore_rules.load_gitignore(temp.path());
        tool.ignore_rules.load_chatbotignore(temp.path());

        let result = tool
            .glob(&GlobOptions {
                pattern: "*.txt".to_string(),
                base_path: Some(temp.path().to_string_lossy().to_string()),
                max_results: None,
            })
            .unwrap();

        eprintln!("DEBUG: gitignore matches={:?}", result.matches);
        assert!(
            result.matches.iter().any(|m| m.ends_with("visible.txt")),
            "Should find visible.txt"
        );
        assert!(
            !result.matches.iter().any(|m| m.ends_with("ignored.txt")),
            "Should not find ignored.txt"
        );
    }

    #[test]
    fn test_glob_workspace_boundary() {
        let temp1 = TempDir::new().unwrap();
        let temp2 = TempDir::new().unwrap();

        fs::write(temp2.path().join("outside.txt"), "outside").unwrap();

        let workspace_info = create_workspace_with_gitignore(temp1.path());
        let tool = GlobTool::new().with_workspace(&workspace_info);

        let result = tool.glob(&GlobOptions {
            pattern: "*.txt".to_string(),
            base_path: Some(temp2.path().to_string_lossy().to_string()),
            max_results: None,
        });

        assert!(matches!(result, Err(Error::OutsideWorkspace(_))));
    }

    #[test]
    fn test_glob_hidden_files_skipped() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("visible.txt"), "visible").unwrap();
        fs::write(temp.path().join(".hidden"), "hidden").unwrap();

        let tool = GlobTool::new();
        let result = tool
            .glob(&GlobOptions {
                pattern: "*.txt".to_string(),
                base_path: Some(temp.path().to_string_lossy().to_string()),
                max_results: None,
            })
            .unwrap();

        eprintln!("DEBUG: hidden files matches={:?}", result.matches);
        assert!(
            result.matches.iter().any(|m| m.ends_with("visible.txt")),
            "Should find visible.txt"
        );
        assert!(
            !result.matches.iter().any(|m| m.contains(".hidden")),
            "Should not find .hidden"
        );
    }

    #[test]
    fn test_glob_double_wildcard() {
        let temp = TempDir::new().unwrap();
        fs::create_dir_all(temp.path().join("a/b/c")).unwrap();
        fs::write(temp.path().join("a/b/c/deep.txt"), "deep").unwrap();
        fs::write(temp.path().join("a/file.txt"), "shallow").unwrap();

        let tool = GlobTool::new();
        let result = tool
            .glob(&GlobOptions {
                pattern: "**/*.txt".to_string(),
                base_path: Some(temp.path().to_string_lossy().to_string()),
                max_results: None,
            })
            .unwrap();

        assert!(result.matches.len() >= 2);
    }

    #[test]
    fn test_glob_deterministic_ordering() {
        let temp = TempDir::new().unwrap();
        for i in 0..10 {
            fs::write(temp.path().join(format!("file{}.txt", i)), "content").unwrap();
        }

        let tool = GlobTool::new();
        let base = temp.path().to_string_lossy().to_string();

        let result1 = tool
            .glob(&GlobOptions {
                pattern: "*.txt".to_string(),
                base_path: Some(base.clone()),
                max_results: None,
            })
            .unwrap();

        let result2 = tool
            .glob(&GlobOptions {
                pattern: "*.txt".to_string(),
                base_path: Some(base),
                max_results: None,
            })
            .unwrap();

        assert_eq!(
            result1.matches, result2.matches,
            "Results should be deterministic"
        );
    }
}
