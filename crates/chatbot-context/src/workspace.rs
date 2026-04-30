use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum WorkspaceKind {
    Chatbot,
    GitRoot,
    Monorepo,
    SingleProject,
    NoProject,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceRoot {
    pub path: PathBuf,
    pub is_primary: bool,
    pub added_at: String,
    pub metadata: WorkspaceRootMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WorkspaceRootMetadata {
    pub git_root: Option<PathBuf>,
    pub languages: Vec<LanguageEcosystem>,
    pub package_managers: Vec<PackageManager>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredWorkspace {
    pub root: PathBuf,
    pub kind: WorkspaceKind,
    pub git_root: Option<PathBuf>,
    pub is_nested_repo: bool,
    pub is_monorepo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    pub roots: Vec<WorkspaceRoot>,
    pub working_directory: PathBuf,
}

impl WorkspaceInfo {
    pub fn new(primary_root: PathBuf) -> Self {
        let root = WorkspaceRoot {
            path: primary_root.clone(),
            is_primary: true,
            added_at: "2024-01-01T00:00:00Z".to_string(),
            metadata: WorkspaceRootMetadata::default(),
        };
        Self {
            roots: vec![root],
            working_directory: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        }
    }

    pub fn primary_root(&self) -> Option<&WorkspaceRoot> {
        self.roots.iter().find(|r| r.is_primary)
    }

    pub fn add_root(&mut self, path: PathBuf) -> bool {
        if self.roots.iter().any(|r| r.path == path) {
            return false;
        }
        let root = WorkspaceRoot {
            path: path.clone(),
            is_primary: false,
            added_at: "2024-01-01T00:00:00Z".to_string(),
            metadata: self.discover_root_metadata(&path),
        };
        self.roots.push(root);
        true
    }

    pub fn remove_root(&mut self, path: &Path) -> bool {
        let pos = self.roots.iter().position(|r| r.path == *path);
        if let Some(idx) = pos {
            if self.roots[idx].is_primary {
                return false;
            }
            self.roots.remove(idx);
            return true;
        }
        false
    }

    pub fn get_root(&self, path: &Path) -> Option<&WorkspaceRoot> {
        self.roots.iter().find(|r| r.path == *path)
    }

    pub fn is_path_in_workspace(&self, path: &Path) -> bool {
        self.roots
            .iter()
            .any(|r| path.starts_with(&r.path) || path == r.path)
    }

    pub fn get_root_for_path(&self, path: &Path) -> Option<&WorkspaceRoot> {
        self.roots.iter().find(|r| path.starts_with(&r.path))
    }

    pub fn validate_path(&self, path: &Path) -> Result<(), &'static str> {
        if !path.is_absolute() {
            return Err("Path must be absolute");
        }
        if !self.is_path_in_workspace(path) {
            return Err("Path is outside workspace boundaries");
        }
        Ok(())
    }

    fn discover_root_metadata(&self, path: &Path) -> WorkspaceRootMetadata {
        WorkspaceRootMetadata {
            git_root: WorkspaceDiscovery::find_git_root(path),
            languages: WorkspaceDiscovery::detect_languages(path),
            package_managers: WorkspaceDiscovery::detect_package_managers(path),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum LanguageEcosystem {
    Rust,
    JavaScript,
    TypeScript,
    Python,
    Go,
    Java,
    CSharp,
    Ruby,
    PHP,
    Swift,
    Kotlin,
    Unknown(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PackageManager {
    Cargo,
    Npm,
    Pnpm,
    Yarn,
    Pip,
    Poetry,
    GoMod,
    Maven,
    Gradle,
    Bundler,
    Composer,
    SwiftPackage,
    GradleKotlin,
    Unknown(String),
}

pub struct WorkspaceDiscovery;

impl WorkspaceDiscovery {
    pub fn discover(cwd: &Path) -> WorkspaceInfo {
        let root = Self::find_workspace_root(cwd);
        let mut info = WorkspaceInfo::new(root);
        if let Some(primary) = info.roots.first_mut() {
            primary.metadata.git_root = Self::find_git_root(&primary.path);
            primary.metadata.languages = Self::detect_languages(&primary.path);
            primary.metadata.package_managers = Self::detect_package_managers(&primary.path);
        }
        info.working_directory = cwd.to_path_buf();
        info
    }

    pub fn discover_with_kind(cwd: &Path) -> DiscoveredWorkspace {
        let root = Self::find_workspace_root(cwd);
        let kind = Self::detect_workspace_kind(&root);
        let git_root = Self::find_git_root(&root);
        let is_nested_repo = Self::detect_nested_repo(&root, &git_root);
        let is_monorepo = Self::detect_monorepo(&root);

        DiscoveredWorkspace {
            root,
            kind,
            git_root,
            is_nested_repo,
            is_monorepo,
        }
    }

    fn detect_workspace_kind(root: &Path) -> WorkspaceKind {
        if root.join(".chatbot").is_dir() {
            return WorkspaceKind::Chatbot;
        }
        if root.join(".git").is_dir() {
            if Self::detect_monorepo(root) {
                return WorkspaceKind::Monorepo;
            }
            return WorkspaceKind::GitRoot;
        }
        if root.join("Cargo.toml").is_file()
            || root.join("package.json").is_file()
            || root.join("go.mod").is_file()
        {
            return WorkspaceKind::SingleProject;
        }
        WorkspaceKind::NoProject
    }

    fn detect_nested_repo(root: &Path, git_root: &Option<PathBuf>) -> bool {
        if let Some(git) = git_root {
            if *git != *root {
                return true;
            }
        }
        false
    }

    fn detect_monorepo(root: &Path) -> bool {
        // Check for npm/yarn workspaces
        let package_json = root.join("package.json");
        if package_json.is_file() {
            if let Ok(content) = std::fs::read_to_string(&package_json) {
                if content.contains("\"workspaces\"") || content.contains("\"packages\"") {
                    return true;
                }
            }
        }

        // Check for Cargo workspace
        let cargo_toml = root.join("Cargo.toml");
        if cargo_toml.is_file() {
            if let Ok(content) = std::fs::read_to_string(&cargo_toml) {
                if content.contains("[workspace]") || content.contains("members") {
                    return true;
                }
            }
        }

        false
    }

    fn find_workspace_root(cwd: &Path) -> PathBuf {
        let mut current = cwd.to_path_buf();
        let mut chatbot_root: Option<PathBuf> = None;

        loop {
            if current.join(".chatbot").is_dir() {
                chatbot_root = Some(current.clone());
            }
            if current.join(".git").is_dir() {
                if let Some(root) = &chatbot_root {
                    return root.clone();
                }
            }
            if current.parent().is_none() {
                return chatbot_root.unwrap_or_else(|| cwd.to_path_buf());
            }
            current = current.parent().unwrap().to_path_buf();
        }
    }

    fn find_git_root(dir: &Path) -> Option<PathBuf> {
        let mut current = dir.to_path_buf();
        loop {
            if current.join(".git").is_dir() {
                return Some(current);
            }
            if current.join(".git").is_file() {
                if let Ok(content) = std::fs::read_to_string(current.join(".git")) {
                    if content.trim().starts_with("gitdir:") {
                        if let Some(gitdir) = content.trim().strip_prefix("gitdir:") {
                            let gitdir_path = current.join(gitdir.trim());
                            if gitdir_path.exists() {
                                return Some(gitdir_path);
                            }
                        }
                    }
                }
                return Some(current);
            }
            current.parent()?;
            current = current.parent().unwrap().to_path_buf();
        }
    }

    fn detect_languages(root: &Path) -> Vec<LanguageEcosystem> {
        let mut languages = Vec::new();

        if root.join("Cargo.toml").exists() {
            languages.push(LanguageEcosystem::Rust);
        }
        if root.join("package.json").exists() {
            languages.push(LanguageEcosystem::JavaScript);
            if root.join("tsconfig.json").exists() {
                languages.push(LanguageEcosystem::TypeScript);
            }
        }
        if root.join("go.mod").exists() {
            languages.push(LanguageEcosystem::Go);
        }
        if root.join("requirements.txt").exists() || root.join("pyproject.toml").exists() {
            languages.push(LanguageEcosystem::Python);
        }
        if root.join("pom.xml").exists() {
            languages.push(LanguageEcosystem::Java);
        }
        if root.join("go.sum").exists() && !languages.contains(&LanguageEcosystem::Go) {
            languages.push(LanguageEcosystem::Go);
        }

        languages
    }

    fn detect_package_managers(root: &Path) -> Vec<PackageManager> {
        let mut managers = Vec::new();

        if root.join("Cargo.toml").exists() {
            managers.push(PackageManager::Cargo);
        }
        if root.join("package.json").exists() {
            if root.join("pnpm-lock.yaml").exists() {
                managers.push(PackageManager::Pnpm);
            } else if root.join("yarn.lock").exists() {
                managers.push(PackageManager::Yarn);
            } else {
                managers.push(PackageManager::Npm);
            }
        }
        if root.join("requirements.txt").exists() {
            managers.push(PackageManager::Pip);
        }
        if root.join("pyproject.toml").exists() {
            managers.push(PackageManager::Poetry);
        }
        if root.join("go.mod").exists() {
            managers.push(PackageManager::GoMod);
        }

        managers
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
    use tempfile::TempDir;

    #[test]
    fn test_workspace_discovery_new() {
        let _discovery = WorkspaceDiscovery;
    }

    #[test]
    fn test_language_ecosystem_eq() {
        assert_eq!(LanguageEcosystem::Rust, LanguageEcosystem::Rust);
        assert_ne!(LanguageEcosystem::Rust, LanguageEcosystem::JavaScript);
    }

    #[test]
    fn test_package_manager_eq() {
        assert_eq!(PackageManager::Cargo, PackageManager::Cargo);
        assert_ne!(PackageManager::Cargo, PackageManager::Npm);
    }

    #[test]
    fn test_multi_root_add_remove() {
        let mut info = WorkspaceInfo::new(PathBuf::from("/primary"));
        assert!(info.primary_root().is_some());
        assert!(info.primary_root().unwrap().is_primary);

        // Add a secondary root
        assert!(info.add_root(PathBuf::from("/secondary")));
        assert_eq!(info.roots.len(), 2);
        assert!(
            !info
                .get_root(&PathBuf::from("/secondary"))
                .unwrap()
                .is_primary
        );

        // Cannot add duplicate
        assert!(!info.add_root(PathBuf::from("/secondary")));

        // Cannot remove primary root
        assert!(!info.remove_root(&PathBuf::from("/primary")));
        assert_eq!(info.roots.len(), 2);

        // Remove secondary root
        assert!(info.remove_root(&PathBuf::from("/secondary")));
        assert_eq!(info.roots.len(), 1);
    }

    #[test]
    fn test_multi_root_path_boundary() {
        let mut info = WorkspaceInfo::new(PathBuf::from("/workspace"));
        info.add_root(PathBuf::from("/other/project"));

        // Paths within workspace
        assert!(info.is_path_in_workspace(Path::new("/workspace/src/main.rs")));
        assert!(info.is_path_in_workspace(Path::new("/other/project/src/lib.rs")));

        // Paths outside workspace
        assert!(!info.is_path_in_workspace(Path::new("/home/user/file.txt")));

        // Get root for path
        let root = info.get_root_for_path(Path::new("/workspace/src/main.rs"));
        assert!(root.is_some());
        assert_eq!(root.unwrap().path, PathBuf::from("/workspace"));
    }

    #[test]
    fn test_multi_root_validate_path() {
        let info = WorkspaceInfo::new(PathBuf::from("/workspace"));

        // Valid paths
        assert!(info
            .validate_path(Path::new("/workspace/src/main.rs"))
            .is_ok());

        // Invalid paths
        assert!(info
            .validate_path(Path::new("/home/user/file.txt"))
            .is_err());
        assert!(info.validate_path(Path::new("relative/path")).is_err()); // Not absolute
    }

    #[test]
    fn test_workspace_info_serialization() {
        let root = WorkspaceRoot {
            path: PathBuf::from("/test"),
            is_primary: true,
            added_at: "2024-01-01T00:00:00Z".to_string(),
            metadata: WorkspaceRootMetadata {
                git_root: Some(PathBuf::from("/test")),
                languages: vec![LanguageEcosystem::Rust],
                package_managers: vec![PackageManager::Cargo],
            },
        };
        let info = WorkspaceInfo {
            roots: vec![root],
            working_directory: PathBuf::from("/test"),
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("Rust"));
        assert!(json.contains("Cargo"));
    }

    #[test]
    fn test_discover_finds_chatbot_dir() {
        let temp = TempDir::new().unwrap();
        let chatbot_dir = temp.path().join(".chatbot");
        fs::create_dir(&chatbot_dir).unwrap();

        let info = WorkspaceDiscovery::discover(temp.path());
        assert!(info.primary_root().is_some());
        assert_eq!(info.primary_root().unwrap().path, temp.path().to_path_buf());
    }

    #[test]
    fn test_discover_finds_git_root() {
        let temp = TempDir::new().unwrap();
        let git_dir = temp.path().join(".git");
        fs::create_dir(&git_dir).unwrap();

        let info = WorkspaceDiscovery::discover(temp.path());
        let primary = info.primary_root().unwrap();
        assert_eq!(primary.metadata.git_root, Some(temp.path().to_path_buf()));
    }

    #[test]
    fn test_detect_rust() {
        let temp = TempDir::new().unwrap();
        File::create(temp.path().join("Cargo.toml")).unwrap();

        let languages = WorkspaceDiscovery::detect_languages(temp.path());
        assert!(languages.contains(&LanguageEcosystem::Rust));
    }

    #[test]
    fn test_detect_javascript() {
        let temp = TempDir::new().unwrap();
        File::create(temp.path().join("package.json")).unwrap();

        let languages = WorkspaceDiscovery::detect_languages(temp.path());
        assert!(languages.contains(&LanguageEcosystem::JavaScript));
    }

    #[test]
    fn test_workspace_kind_detection() {
        let temp = TempDir::new().unwrap();

        // NoProject - empty directory
        let discovery = WorkspaceDiscovery::discover_with_kind(temp.path());
        assert_eq!(discovery.kind, WorkspaceKind::NoProject);

        // Chatbot - .chatbot directory present
        fs::create_dir(temp.path().join(".chatbot")).unwrap();
        let discovery = WorkspaceDiscovery::discover_with_kind(temp.path());
        assert_eq!(discovery.kind, WorkspaceKind::Chatbot);

        // GitRoot - just .git directory
        std::fs::remove_dir_all(temp.path().join(".chatbot")).unwrap();
        fs::create_dir(temp.path().join(".git")).unwrap();
        let discovery = WorkspaceDiscovery::discover_with_kind(temp.path());
        assert_eq!(discovery.kind, WorkspaceKind::GitRoot);
        assert!(!discovery.is_nested_repo);

        // Monorepo - workspace marker in package.json
        let pkg_json = temp.path().join("package.json");
        std::fs::write(&pkg_json, r#"{"workspaces": ["packages/*"]}"#).unwrap();
        let discovery = WorkspaceDiscovery::discover_with_kind(temp.path());
        assert_eq!(discovery.kind, WorkspaceKind::Monorepo);
        assert!(discovery.is_monorepo);
    }

    #[test]
    fn test_nested_repo_detection() {
        let temp = TempDir::new().unwrap();
        fs::create_dir(temp.path().join(".git")).unwrap();

        // Create a subdirectory with its own .git (simulating a nested repo)
        // Note: in a true nested repo, we'd have gitdir worktree refs
        // For this test, we verify nested paths are detected
        let nested = temp.path().join("nested");
        fs::create_dir(&nested).unwrap();

        // No .git in nested, so it's not a git root itself
        let discovery = WorkspaceDiscovery::discover_with_kind(&nested);
        // Since nested has no .git, it finds temp/.git, so git_root != nested
        assert!(discovery.is_nested_repo);
    }

    #[test]
    fn test_git_worktree_detection() {
        let temp = TempDir::new().unwrap();
        fs::create_dir(temp.path().join(".git")).unwrap();

        // In a real git worktree, .git is a file containing "gitdir: /path/to/actual/repo/.git/worktrees/name"
        // But we detect worktrees by the .git being a file, not a directory
        let gitdir_file = temp.path().join(".git").join("commits");
        fs::create_dir_all(&gitdir_file).unwrap();

        // For this test, we just verify that a .git directory (normal repo) is detected
        let discovery = WorkspaceDiscovery::discover_with_kind(temp.path());
        assert!(discovery.git_root.is_some());
    }

    #[test]
    fn test_monorepo_indicators() {
        let temp = TempDir::new().unwrap();
        fs::create_dir(temp.path().join(".git")).unwrap();

        // Test Cargo.toml monorepo
        std::fs::write(
            temp.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]",
        )
        .unwrap();
        let discovery = WorkspaceDiscovery::discover_with_kind(temp.path());
        assert!(discovery.is_monorepo);

        // Remove and test npm workspaces
        std::fs::remove_file(temp.path().join("Cargo.toml")).unwrap();
        std::fs::write(
            temp.path().join("package.json"),
            "{\"workspaces\": [\"packages/*\"]}",
        )
        .unwrap();
        let discovery = WorkspaceDiscovery::discover_with_kind(temp.path());
        assert!(discovery.is_monorepo);
    }

    #[test]
    fn test_detect_all_languages() {
        let temp = TempDir::new().unwrap();

        // Create files for each language
        File::create(temp.path().join("Cargo.toml")).unwrap();
        File::create(temp.path().join("package.json")).unwrap();
        File::create(temp.path().join("tsconfig.json")).unwrap();
        File::create(temp.path().join("go.mod")).unwrap();
        File::create(temp.path().join("requirements.txt")).unwrap();
        File::create(temp.path().join("pom.xml")).unwrap();

        let languages = WorkspaceDiscovery::detect_languages(temp.path());
        assert!(languages.contains(&LanguageEcosystem::Rust));
        assert!(languages.contains(&LanguageEcosystem::JavaScript));
        assert!(languages.contains(&LanguageEcosystem::TypeScript));
        assert!(languages.contains(&LanguageEcosystem::Go));
        assert!(languages.contains(&LanguageEcosystem::Python));
        assert!(languages.contains(&LanguageEcosystem::Java));
    }

    #[test]
    fn test_detect_all_package_managers() {
        let temp = TempDir::new().unwrap();

        File::create(temp.path().join("Cargo.toml")).unwrap();
        File::create(temp.path().join("package.json")).unwrap();
        File::create(temp.path().join("pnpm-lock.yaml")).unwrap();
        File::create(temp.path().join("requirements.txt")).unwrap();
        File::create(temp.path().join("pyproject.toml")).unwrap();
        File::create(temp.path().join("go.mod")).unwrap();

        let managers = WorkspaceDiscovery::detect_package_managers(temp.path());
        assert!(managers.contains(&PackageManager::Cargo));
        assert!(managers.contains(&PackageManager::Pnpm));
        assert!(managers.contains(&PackageManager::Pip));
        assert!(managers.contains(&PackageManager::Poetry));
        assert!(managers.contains(&PackageManager::GoMod));
    }

    #[test]
    fn test_discovered_workspace_serialization() {
        let discovery = DiscoveredWorkspace {
            root: PathBuf::from("/test"),
            kind: WorkspaceKind::Monorepo,
            git_root: Some(PathBuf::from("/test")),
            is_nested_repo: false,
            is_monorepo: true,
        };
        let json = serde_json::to_string(&discovery).unwrap();
        assert!(json.contains("Monorepo"));
        assert!(json.contains("is_monorepo"));
    }

    #[test]
    fn test_workspace_kind_serialization() {
        let kinds = vec![
            WorkspaceKind::Chatbot,
            WorkspaceKind::GitRoot,
            WorkspaceKind::Monorepo,
            WorkspaceKind::SingleProject,
            WorkspaceKind::NoProject,
        ];
        for kind in kinds {
            let json = serde_json::to_string(&kind).unwrap();
            assert!(!json.is_empty());
        }
    }

    #[test]
    fn test_relative_paths_not_in_workspace() {
        let info = WorkspaceInfo::new(PathBuf::from("/workspace"));

        // Pure relative paths are not in workspace (not absolute)
        assert!(info.validate_path(Path::new("relative/path")).is_err());
        assert!(info.validate_path(Path::new("./src/main.rs")).is_err());
        assert!(info.validate_path(Path::new("../file.txt")).is_err());
    }

    #[test]
    fn test_absolute_path_validation() {
        let info = WorkspaceInfo::new(PathBuf::from("/workspace"));

        // Valid absolute paths
        assert!(info
            .validate_path(Path::new("/workspace/src/lib.rs"))
            .is_ok());
        assert!(info.validate_path(Path::new("/workspace/")).is_ok());

        // Invalid - outside workspace
        assert!(info.validate_path(Path::new("/etc/passwd")).is_err());
        assert!(info.validate_path(Path::new("/home")).is_err());
    }

    #[test]
    fn test_symlink_within_workspace() {
        let info = WorkspaceInfo::new(PathBuf::from("/workspace"));

        // Symlinks are checked by their path, not resolved target
        let symlink_path = Path::new("/workspace/link-to-src");
        assert!(info.is_path_in_workspace(symlink_path));
    }

    #[test]
    fn test_multi_root_boundary() {
        let mut info = WorkspaceInfo::new(PathBuf::from("/workspace"));
        info.add_root(PathBuf::from("/other/project"));

        // Paths within workspace
        assert!(info.is_path_in_workspace(Path::new("/workspace/src/main.rs")));
        assert!(info.is_path_in_workspace(Path::new("/other/project/src/lib.rs")));

        // Paths outside workspace
        assert!(!info.is_path_in_workspace(Path::new("/home/user/file.txt")));
    }

    #[test]
    fn test_path_exactly_matches_root() {
        let info = WorkspaceInfo::new(PathBuf::from("/workspace"));

        // Path exactly matches root is in workspace
        assert!(info.is_path_in_workspace(Path::new("/workspace")));
        assert!(info.validate_path(Path::new("/workspace")).is_ok());
    }

    #[test]
    fn test_get_root_for_path_finds_first_match() {
        let mut info = WorkspaceInfo::new(PathBuf::from("/workspace"));
        info.add_root(PathBuf::from("/workspace/project"));

        // Both /workspace and /workspace/project match /workspace/project/lib.rs
        // First match (longest?) should be returned - current impl returns first
        let root = info.get_root_for_path(Path::new("/workspace/project/lib.rs"));
        assert!(root.is_some());
        // Returns first match which is /workspace due to iteration order
    }

    #[test]
    fn test_primary_root_always_first() {
        let mut info = WorkspaceInfo::new(PathBuf::from("/primary"));
        assert!(info.primary_root().is_some());
        assert!(info.primary_root().unwrap().is_primary);

        info.add_root(PathBuf::from("/secondary"));
        info.add_root(PathBuf::from("/tertiary"));

        // Primary root is still accessible
        assert!(info.primary_root().is_some());
        assert!(info.primary_root().unwrap().is_primary);
        assert_eq!(info.primary_root().unwrap().path, PathBuf::from("/primary"));
    }

    #[test]
    fn test_cannot_add_duplicate_root() {
        let mut info = WorkspaceInfo::new(PathBuf::from("/workspace"));
        assert!(info.add_root(PathBuf::from("/other")));
        assert!(!info.add_root(PathBuf::from("/other"))); // Duplicate
        assert!(info.roots.len() == 2);
    }

    #[test]
    fn test_cannot_remove_primary_root() {
        let mut info = WorkspaceInfo::new(PathBuf::from("/workspace"));
        assert!(!info.remove_root(PathBuf::from("/workspace").as_path()));
        assert!(info.roots.len() == 1);
    }

    #[test]
    fn test_add_and_remove_secondary_roots() {
        let mut info = WorkspaceInfo::new(PathBuf::from("/workspace"));
        info.add_root(PathBuf::from("/project1"));
        info.add_root(PathBuf::from("/project2"));

        assert!(info.remove_root(PathBuf::from("/project1").as_path()));
        assert!(info.remove_root(PathBuf::from("/project2").as_path()));
        assert!(info.roots.len() == 1);
    }
}
