use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoMap {
    pub root: PathBuf,
    pub directories: Vec<DirectoryEntry>,
    pub important_files: Vec<ImportantFile>,
    pub git_status: GitStatusSummary,
    pub language_stats: Vec<LanguageStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectoryEntry {
    pub path: PathBuf,
    pub depth: usize,
    pub file_count: usize,
    pub dir_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportantFile {
    pub path: PathBuf,
    pub category: FileCategory,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FileCategory {
    Config,
    Source,
    Test,
    Documentation,
    Build,
    Data,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitStatusSummary {
    pub branch: Option<String>,
    pub is_dirty: bool,
    pub staged_count: usize,
    pub unstaged_count: usize,
    pub untracked_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageStat {
    pub language: String,
    pub file_count: usize,
    pub line_count: usize,
}

pub struct RepoMapGenerator {
    max_depth: usize,
}

impl RepoMapGenerator {
    pub fn new() -> Self {
        Self { max_depth: 5 }
    }

    pub fn with_max_depth(mut self, depth: usize) -> Self {
        self.max_depth = depth;
        self
    }

    pub fn generate(&self, root: &Path) -> RepoMap {
        let directories = self.scan_directories(root, 0);
        let important_files = self.find_important_files(root);
        let git_status = self.get_git_status(root);
        let language_stats = self.compute_language_stats(root);

        RepoMap {
            root: root.to_path_buf(),
            directories,
            important_files,
            git_status,
            language_stats,
        }
    }

    fn scan_directories(&self, root: &Path, depth: usize) -> Vec<DirectoryEntry> {
        let mut entries = Vec::new();

        if depth > self.max_depth {
            return entries;
        }

        let read_dir = match std::fs::read_dir(root) {
            Ok(dir) => dir,
            Err(_) => return entries,
        };

        let mut file_count = 0;
        let mut dir_count = 0;

        for entry in read_dir.flatten() {
            let path = entry.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();

            // Skip hidden and common ignore dirs
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }

            if path.is_dir() {
                dir_count += 1;
                let mut sub_entries = self.scan_directories(&path, depth + 1);
                entries.append(&mut sub_entries);
            } else {
                file_count += 1;
            }
        }

        if file_count > 0 || dir_count > 0 {
            entries.push(DirectoryEntry {
                path: root.to_path_buf(),
                depth,
                file_count,
                dir_count,
            });
        }

        entries
    }

    fn find_important_files(&self, root: &Path) -> Vec<ImportantFile> {
        let mut files = Vec::new();

        let important_names = [
            ("Cargo.toml", FileCategory::Config),
            ("package.json", FileCategory::Config),
            ("go.mod", FileCategory::Config),
            ("pyproject.toml", FileCategory::Config),
            ("Makefile", FileCategory::Build),
            ("CMakeLists.txt", FileCategory::Build),
            ("build.gradle", FileCategory::Build),
            ("pom.xml", FileCategory::Build),
            ("README.md", FileCategory::Documentation),
            ("CONTRIBUTING.md", FileCategory::Documentation),
            ("LICENSE", FileCategory::Documentation),
            ("src/main.rs", FileCategory::Source),
            ("src/lib.rs", FileCategory::Source),
            ("src/index.ts", FileCategory::Source),
            ("src/main.py", FileCategory::Source),
            ("main.go", FileCategory::Source),
            ("tests/", FileCategory::Test),
            ("__tests__/", FileCategory::Test),
            ("test/", FileCategory::Test),
            ("*.test.ts", FileCategory::Test),
            ("*_test.go", FileCategory::Test),
        ];

        for (name, category) in &important_names {
            if name.ends_with('/') {
                // Directory pattern
                let dir_path = root.join(name.trim_end_matches('/'));
                if dir_path.is_dir() {
                    files.push(ImportantFile {
                        path: dir_path,
                        category: category.clone(),
                    });
                }
            } else if name.contains('*') {
                // Glob pattern - simplified
                let pattern = name.trim_start_matches("*.");
                if let Ok(read_dir) = std::fs::read_dir(root) {
                    for entry in read_dir.flatten() {
                        if let Some(ext) = entry.path().extension() {
                            if ext.to_string_lossy() == pattern {
                                files.push(ImportantFile {
                                    path: entry.path(),
                                    category: category.clone(),
                                });
                            }
                        }
                    }
                }
            } else {
                let file_path = root.join(name);
                if file_path.exists() {
                    files.push(ImportantFile {
                        path: file_path,
                        category: category.clone(),
                    });
                }
            }
        }

        files
    }

    fn get_git_status(&self, root: &Path) -> GitStatusSummary {
        // Check if .git exists
        if !root.join(".git").is_dir() {
            return GitStatusSummary {
                branch: None,
                is_dirty: false,
                staged_count: 0,
                unstaged_count: 0,
                untracked_count: 0,
            };
        }

        // Get branch name
        let branch = std::process::Command::new("git")
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .current_dir(root)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_string());

        // Get detailed status using git status --porcelain
        let status_output = std::process::Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(root)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .unwrap_or_default();

        let mut staged_count = 0;
        let mut unstaged_count = 0;
        let mut untracked_count = 0;
        let mut is_dirty = false;

        for line in status_output.lines() {
            if line.len() < 2 {
                continue;
            }
            let index_status = line.chars().next().unwrap_or(' ');
            let worktree_status = line.chars().nth(1).unwrap_or(' ');

            // X           Y  meaning
            // -------------------------------------------------
            // ' '          '  unmodified
            // 'M'          '  modified in index (staged)
            // 'M'      ' M'  modified in index, modified in worktree
            // 'A'          '  added to index (staged)
            // 'A'      ' A'  added to index, added to worktree
            // 'D'          '  deleted from index (staged)
            // 'D'      ' D'  deleted from index, deleted from worktree
            // 'R'          '  renamed in index (staged)
            // 'R'      ' R'  renamed in index, renamed in worktree
            // 'C'          '  copied in index (staged)
            // 'C'      ' C'  copied in index, copied in worktree
            // '?'          '  untracked file
            // '!'          '  ignored file
            // 'I'          '  ignored file ( indoor )
            // -------------------------------------------------

            if index_status == '?' && worktree_status == '?' {
                untracked_count += 1;
                is_dirty = true;
            } else if index_status == '!' || index_status == 'I' {
                // Ignored files - don't count as dirty
            } else if index_status != ' ' || worktree_status != ' ' {
                // Something changed
                if index_status != ' ' && worktree_status == ' ' {
                    staged_count += 1;
                }
                if worktree_status == 'M' || worktree_status == 'D' || worktree_status == 'R' {
                    unstaged_count += 1;
                }
                if index_status != ' ' && worktree_status != ' ' {
                    // Both index and worktree changed - count as staged (primary)
                    // but also unstaged for the worktree portion
                    unstaged_count += 1;
                }
                is_dirty = true;
            }
        }

        GitStatusSummary {
            branch,
            is_dirty,
            staged_count,
            unstaged_count,
            untracked_count,
        }
    }

    fn compute_language_stats(&self, root: &Path) -> Vec<LanguageStat> {
        let mut stats: std::collections::HashMap<String, (usize, usize)> =
            std::collections::HashMap::new();

        self.walk_and_count(root, &mut stats, 0);

        stats
            .into_iter()
            .map(|(lang, (files, lines))| LanguageStat {
                language: lang,
                file_count: files,
                line_count: lines,
            })
            .collect()
    }

    fn walk_and_count(
        &self,
        dir: &Path,
        stats: &mut std::collections::HashMap<String, (usize, usize)>,
        depth: usize,
    ) {
        if depth > self.max_depth {
            return;
        }

        let read_dir = match std::fs::read_dir(dir) {
            Ok(d) => d,
            Err(_) => return,
        };

        for entry in read_dir.flatten() {
            let path = entry.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();

            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }

            if path.is_dir() {
                self.walk_and_count(&path, stats, depth + 1);
            } else if let Some(ext) = path.extension() {
                let ext_str = ext.to_string_lossy().to_string();
                let lang = self.extension_to_language(&ext_str);

                let file_size: usize = std::fs::read_to_string(&path)
                    .map(|c| c.lines().count())
                    .unwrap_or(0);

                let entry = stats.entry(lang).or_insert((0, 0));
                entry.0 += 1;
                entry.1 += file_size;
            }
        }
    }

    fn extension_to_language(&self, ext: &str) -> String {
        match ext {
            "rs" => "Rust".to_string(),
            "ts" | "tsx" => "TypeScript".to_string(),
            "js" | "jsx" => "JavaScript".to_string(),
            "py" => "Python".to_string(),
            "go" => "Go".to_string(),
            "java" => "Java".to_string(),
            "toml" => "TOML".to_string(),
            "yaml" | "yml" => "YAML".to_string(),
            "json" => "JSON".to_string(),
            "md" => "Markdown".to_string(),
            _ => "Other".to_string(),
        }
    }
}

impl Default for RepoMapGenerator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};

    use tempfile::TempDir;

    #[test]
    fn test_repo_map_generator_new() {
        let gen = RepoMapGenerator::new();
        assert_eq!(gen.max_depth, 5);
    }

    #[test]
    fn test_generator_with_max_depth() {
        let gen = RepoMapGenerator::new().with_max_depth(3);
        assert_eq!(gen.max_depth, 3);
    }

    #[test]
    fn test_generate_empty_dir() {
        let temp = TempDir::new().unwrap();
        let gen = RepoMapGenerator::new();
        let map = gen.generate(temp.path());

        assert_eq!(map.root, temp.path().to_path_buf());
        assert!(map.important_files.is_empty());
    }

    #[test]
    fn test_find_important_files() {
        let temp = TempDir::new().unwrap();
        File::create(temp.path().join("Cargo.toml")).unwrap();
        File::create(temp.path().join("README.md")).unwrap();
        fs::create_dir(temp.path().join("src")).unwrap();
        File::create(temp.path().join("src/main.rs")).unwrap();

        let gen = RepoMapGenerator::new();
        let map = gen.generate(temp.path());

        assert!(!map.important_files.is_empty());
    }

    #[test]
    fn test_language_detection() {
        let gen = RepoMapGenerator::new();
        assert_eq!(gen.extension_to_language("rs"), "Rust");
        assert_eq!(gen.extension_to_language("py"), "Python");
        assert_eq!(gen.extension_to_language("js"), "JavaScript");
    }

    #[test]
    fn test_directory_entry_serialization() {
        let entry = DirectoryEntry {
            path: PathBuf::from("/test"),
            depth: 1,
            file_count: 5,
            dir_count: 2,
        };
        let json = serde_json::to_string(&entry).unwrap();
        assert!(json.contains("file_count"));
    }

    #[test]
    fn test_language_stat_serialization() {
        let stat = LanguageStat {
            language: "Rust".to_string(),
            file_count: 10,
            line_count: 1000,
        };
        let json = serde_json::to_string(&stat).unwrap();
        assert!(json.contains("Rust"));
    }
}
