use crate::error::{Error, Result};
use chatbot_context::{IgnoreRules, WorkspaceInfo};
use regex::Regex;
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrepOptions {
    pub pattern: String,
    pub path: String,
    pub case_sensitive: bool,
    pub context_lines: usize,
    pub max_results: usize,
    pub is_regex: bool,
    pub path_filter: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrepMatch {
    pub file: String,
    pub line_number: usize,
    pub content: String,
    pub context_before: Vec<String>,
    pub context_after: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrepResult {
    pub matches: Vec<GrepMatch>,
    pub total_matches: usize,
    pub files_searched: usize,
}

pub struct GrepTool {
    ignore_rules: IgnoreRules,
    workspace_root: Option<PathBuf>,
    max_results: usize,
}

impl GrepTool {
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

    pub fn grep(&self, options: &GrepOptions) -> Result<GrepResult> {
        let path = PathBuf::from(&options.path);

        // Verify path is within workspace if configured
        if let Some(ref ws_root) = self.workspace_root {
            if !path.starts_with(ws_root) {
                return Err(Error::OutsideWorkspace(options.path.clone()));
            }
        }

        if !path.exists() {
            return Err(Error::PathNotFound(options.path.clone()));
        }

        let pattern = if options.is_regex {
            options.pattern.clone()
        } else {
            regex::escape(&options.pattern)
        };

        let case_flag = if options.case_sensitive { "" } else { "(?i)" };
        let full_pattern = format!("{}{}", case_flag, pattern);

        let regex = match Regex::new(&full_pattern) {
            Ok(r) => r,
            Err(e) => return Err(Error::InvalidInput(format!("Invalid regex: {}", e))),
        };

        let mut matches = Vec::new();
        let mut files_searched = 0;

        if path.is_dir() {
            self.search_directory(
                &path,
                &path,
                &regex,
                options,
                &mut matches,
                &mut files_searched,
            )?;
        } else {
            files_searched = 1;
            self.search_file(&path, &path, &regex, options, &mut matches)?;
        }

        let total = matches.len();

        Ok(GrepResult {
            matches,
            total_matches: total,
            files_searched,
        })
    }

    fn search_directory(
        &self,
        base: &PathBuf,
        dir: &PathBuf,
        regex: &Regex,
        options: &GrepOptions,
        matches: &mut Vec<GrepMatch>,
        files_searched: &mut usize,
    ) -> Result<()> {
        if matches.len() >= options.max_results {
            return Ok(());
        }

        // Check workspace boundary
        if let Some(ref ws_root) = self.workspace_root {
            if !dir.starts_with(ws_root) {
                return Ok(());
            }
        }

        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return Ok(()),
        };

        for entry in entries.flatten() {
            if matches.len() >= options.max_results {
                return Ok(());
            }

            let path = entry.path();

            // Skip hidden files
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if name.starts_with('.') {
                continue;
            }

            // Skip ignored files
            if self.ignore_rules.is_ignored(&path) {
                continue;
            }

            if path.is_dir() && !path.is_symlink() {
                self.search_directory(base, &path, regex, options, matches, files_searched)?;
            } else if path.is_file() && !self.ignore_rules.is_binary(&path) {
                // Apply path filter if specified
                if let Some(ref filter) = options.path_filter {
                    let relative = path.strip_prefix(base).unwrap_or(&path);
                    let relative_str = relative.to_string_lossy();
                    if !relative_str.contains(filter) {
                        continue;
                    }
                }
                *files_searched += 1;
                self.search_file(base, &path, regex, options, matches)?;
            }
        }

        Ok(())
    }

    fn search_file(
        &self,
        base: &PathBuf,
        file: &PathBuf,
        regex: &Regex,
        options: &GrepOptions,
        matches: &mut Vec<GrepMatch>,
    ) -> Result<()> {
        let content = match std::fs::read_to_string(file) {
            Ok(c) => c,
            Err(_) => return Ok(()), // Skip files we can't read
        };

        let relative = file.strip_prefix(base).unwrap_or(file);
        let file_str = relative.to_string_lossy().to_string();

        let lines: Vec<&str> = content.lines().collect();

        for (i, line) in lines.iter().enumerate() {
            if matches.len() >= options.max_results {
                return Ok(());
            }

            if regex.is_match(line) {
                let context_start = i.saturating_sub(options.context_lines);
                let context_end = (i + 1 + options.context_lines).min(lines.len());

                let context_before: Vec<String> = lines[context_start..i]
                    .iter()
                    .map(|s| s.to_string())
                    .collect();

                let context_after: Vec<String> = lines[i + 1..context_end]
                    .iter()
                    .map(|s| s.to_string())
                    .collect();

                matches.push(GrepMatch {
                    file: file_str.clone(),
                    line_number: i + 1,
                    content: line.to_string(),
                    context_before,
                    context_after,
                });
            }
        }

        Ok(())
    }
}

impl Default for GrepTool {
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
    fn test_grep_simple() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("test.txt"), "Hello World\nRust is great").unwrap();

        let tool = GrepTool::new();
        let result = tool
            .grep(&GrepOptions {
                pattern: "Rust".to_string(),
                path: temp.path().to_string_lossy().to_string(),
                case_sensitive: true,
                context_lines: 0,
                max_results: 100,
                is_regex: false,
                path_filter: None,
            })
            .unwrap();

        assert_eq!(result.total_matches, 1);
        assert!(result.matches[0].content.contains("Rust"));
    }

    #[test]
    fn test_grep_context_lines() {
        let temp = TempDir::new().unwrap();
        fs::write(
            temp.path().join("test.txt"),
            "line1\nline2\nline3\nline4\nline5",
        )
        .unwrap();

        let tool = GrepTool::new();
        let result = tool
            .grep(&GrepOptions {
                pattern: "line3".to_string(),
                path: temp.path().join("test.txt").to_string_lossy().to_string(),
                case_sensitive: true,
                context_lines: 1,
                max_results: 100,
                is_regex: false,
                path_filter: None,
            })
            .unwrap();

        assert_eq!(result.total_matches, 1);
        assert_eq!(result.matches[0].context_before, vec!["line2"]);
        assert_eq!(result.matches[0].context_after, vec!["line4"]);
    }

    #[test]
    fn test_grep_regex() {
        let temp = TempDir::new().unwrap();
        fs::write(
            temp.path().join("test.txt"),
            "error: foo\nwarning: bar\ninfo: baz",
        )
        .unwrap();

        let tool = GrepTool::new();
        let result = tool
            .grep(&GrepOptions {
                pattern: "(error|warning):".to_string(),
                path: temp.path().to_string_lossy().to_string(),
                case_sensitive: true,
                context_lines: 0,
                max_results: 100,
                is_regex: true,
                path_filter: None,
            })
            .unwrap();

        assert_eq!(result.total_matches, 2);
    }

    #[test]
    fn test_grep_case_insensitive() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("test.txt"), "Hello World\nhello world").unwrap();

        let tool = GrepTool::new();
        let result = tool
            .grep(&GrepOptions {
                pattern: "hello".to_string(),
                path: temp.path().to_string_lossy().to_string(),
                case_sensitive: false,
                context_lines: 0,
                max_results: 100,
                is_regex: false,
                path_filter: None,
            })
            .unwrap();

        assert_eq!(result.total_matches, 2);
    }

    #[test]
    fn test_grep_invalid_regex() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("test.txt"), "some content").unwrap();

        let tool = GrepTool::new();
        let result = tool.grep(&GrepOptions {
            pattern: "[invalid".to_string(),
            path: temp.path().to_string_lossy().to_string(),
            case_sensitive: true,
            context_lines: 0,
            max_results: 100,
            is_regex: true,
            path_filter: None,
        });

        assert!(matches!(result, Err(Error::InvalidInput(_))));
    }

    #[test]
    fn test_grep_nonexistent_path() {
        let tool = GrepTool::new();
        let result = tool.grep(&GrepOptions {
            pattern: "test".to_string(),
            path: "/nonexistent/path".to_string(),
            case_sensitive: true,
            context_lines: 0,
            max_results: 100,
            is_regex: false,
            path_filter: None,
        });

        assert!(matches!(result, Err(Error::PathNotFound(_))));
    }

    #[test]
    fn test_grep_respects_gitignore() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("visible.txt"), "visible content").unwrap();
        fs::write(temp.path().join("secret.txt"), "secret content").unwrap();
        fs::write(temp.path().join(".gitignore"), "secret.txt\n").unwrap();

        let mut tool = GrepTool::new();
        tool.ignore_rules.load_gitignore(temp.path());
        tool.ignore_rules.load_chatbotignore(temp.path());

        let result = tool
            .grep(&GrepOptions {
                pattern: "content".to_string(),
                path: temp.path().to_string_lossy().to_string(),
                case_sensitive: true,
                context_lines: 0,
                max_results: 100,
                is_regex: false,
                path_filter: None,
            })
            .unwrap();

        assert!(result.files_searched >= 1);
        assert!(result
            .matches
            .iter()
            .any(|m| m.file.contains("visible.txt")));
        assert!(!result.matches.iter().any(|m| m.file.contains("secret.txt")));
    }

    #[test]
    fn test_grep_binary_excluded() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("text.txt"), "text content").unwrap();
        fs::write(temp.path().join("image.png"), b"\x89PNG\r\n\x1a\n").unwrap();

        let tool = GrepTool::new();
        let result = tool
            .grep(&GrepOptions {
                pattern: "content".to_string(),
                path: temp.path().to_string_lossy().to_string(),
                case_sensitive: true,
                context_lines: 0,
                max_results: 100,
                is_regex: false,
                path_filter: None,
            })
            .unwrap();

        assert!(result.matches.iter().all(|m| m.file.ends_with(".txt")));
    }

    #[test]
    fn test_grep_path_filter() {
        let temp = TempDir::new().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::create_dir_all(temp.path().join("tests")).unwrap();
        fs::write(temp.path().join("src/main.rs"), "fn main()").unwrap();
        fs::write(temp.path().join("tests/main.rs"), "test main").unwrap();

        let tool = GrepTool::new();
        let result = tool
            .grep(&GrepOptions {
                pattern: "main".to_string(),
                path: temp.path().to_string_lossy().to_string(),
                case_sensitive: true,
                context_lines: 0,
                max_results: 100,
                is_regex: false,
                path_filter: Some("src".to_string()),
            })
            .unwrap();

        assert!(result.matches.iter().all(|m| m.file.contains("src")));
    }

    #[test]
    fn test_grep_workspace_boundary() {
        let temp1 = TempDir::new().unwrap();
        let temp2 = TempDir::new().unwrap();

        fs::write(temp2.path().join("outside.txt"), "outside content").unwrap();

        let workspace_info = create_workspace_with_gitignore(temp1.path());
        let tool = GrepTool::new().with_workspace(&workspace_info);

        let result = tool.grep(&GrepOptions {
            pattern: "content".to_string(),
            path: temp2.path().to_string_lossy().to_string(),
            case_sensitive: true,
            context_lines: 0,
            max_results: 100,
            is_regex: false,
            path_filter: None,
        });

        assert!(matches!(result, Err(Error::OutsideWorkspace(_))));
    }

    #[test]
    fn test_grep_max_results() {
        let temp = TempDir::new().unwrap();
        for i in 0..20 {
            fs::write(temp.path().join(format!("file{}.txt", i)), "match content").unwrap();
        }

        let tool = GrepTool::new();
        let result = tool
            .grep(&GrepOptions {
                pattern: "content".to_string(),
                path: temp.path().to_string_lossy().to_string(),
                case_sensitive: true,
                context_lines: 0,
                max_results: 5,
                is_regex: false,
                path_filter: None,
            })
            .unwrap();

        assert!(result.total_matches <= 5 || result.matches.len() <= 5);
    }
}
