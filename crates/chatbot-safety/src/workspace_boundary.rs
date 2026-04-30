use crate::error::{Error, Result};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub struct WorkspaceBoundary {
    allowed_roots: Vec<PathBuf>,
    protected_paths: Vec<PathBuf>,
    allow_symlinks: bool,
    allow_parent_traversal: bool,
}

impl WorkspaceBoundary {
    pub fn new() -> Self {
        Self {
            allowed_roots: vec![],
            protected_paths: vec![],
            allow_symlinks: false,
            allow_parent_traversal: false,
        }
    }

    pub fn with_allowed_roots(mut self, roots: Vec<PathBuf>) -> Self {
        self.allowed_roots = roots;
        self
    }

    pub fn with_protected_paths(mut self, paths: Vec<PathBuf>) -> Self {
        self.protected_paths = paths;
        self
    }

    pub fn with_allow_symlinks(mut self, allow: bool) -> Self {
        self.allow_symlinks = allow;
        self
    }

    pub fn with_allow_parent_traversal(mut self, allow: bool) -> Self {
        self.allow_parent_traversal = allow;
        self
    }

    pub fn is_path_allowed(&self, path: &Path) -> bool {
        if self.has_disallowed_parent_traversal(path) {
            return false;
        }
        let path = path.to_path_buf();

        if !self.allow_parent_traversal {
            if let Ok(normalized) = path.canonicalize() {
                let normalized_str = normalized.to_string_lossy();
                for root in &self.allowed_roots {
                    if let Ok(root_canonical) = root.canonicalize() {
                        if !normalized_str.starts_with(&*root_canonical.to_string_lossy()) {
                            return false;
                        }
                    }
                }
            }
        }

        if self.allowed_roots.is_empty() {
            return true;
        }

        for root in &self.allowed_roots {
            if path.starts_with(root) || path == *root {
                return true;
            }
            if let Ok(path_canonical) = path.canonicalize() {
                if let Ok(root_canonical) = root.canonicalize() {
                    if path_canonical.starts_with(&root_canonical) {
                        return true;
                    }
                }
            }
        }

        false
    }

    pub fn is_path_protected(&self, path: &Path) -> bool {
        for protected in &self.protected_paths {
            if path.starts_with(protected) || path == *protected {
                return true;
            }
            if let Ok(path_canonical) = path.canonicalize() {
                if let Ok(protected_canonical) = protected.canonicalize() {
                    if path_canonical.starts_with(protected_canonical) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn validate_path(&self, path: &Path) -> Result<()> {
        if self.has_disallowed_parent_traversal(path) {
            return Err(Error::Safety("Parent traversal not allowed".to_string()));
        }

        if !self.is_path_allowed(path) {
            return Err(Error::Safety(format!(
                "Path '{}' is outside allowed workspace boundaries",
                path.display()
            )));
        }

        if self.is_path_protected(path) {
            return Err(Error::Safety(format!(
                "Path '{}' is protected and cannot be accessed",
                path.display()
            )));
        }

        Ok(())
    }

    fn has_disallowed_parent_traversal(&self, path: &Path) -> bool {
        !self.allow_parent_traversal
            && path
                .components()
                .any(|component| component == Component::ParentDir)
    }

    pub fn validate_paths(&self, paths: &[PathBuf]) -> Result<()> {
        for path in paths {
            self.validate_path(path)?;
        }
        Ok(())
    }
}

impl Default for WorkspaceBoundary {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_workspace_boundary_empty() {
        let boundary = WorkspaceBoundary::new();
        assert!(boundary.is_path_allowed(Path::new("/any/path")));
    }

    #[test]
    fn test_workspace_boundary_with_roots() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        assert!(boundary.is_path_allowed(temp.path()));
        assert!(boundary.is_path_allowed(&temp.path().join("file.txt")));
        assert!(!boundary.is_path_allowed(Path::new("/tmp/outside")));
    }

    #[test]
    fn test_workspace_boundary_protected() {
        let temp = TempDir::new().unwrap();
        let protected_dir = temp.path().join("protected");
        std::fs::create_dir(&protected_dir).unwrap();

        let boundary = WorkspaceBoundary::new()
            .with_allowed_roots(vec![temp.path().to_path_buf()])
            .with_protected_paths(vec![protected_dir.clone()]);

        assert!(boundary.is_path_allowed(temp.path()));
        assert!(boundary.is_path_protected(&protected_dir));
        assert!(boundary.is_path_protected(&protected_dir.join("secret.txt")));

        let result = boundary.validate_path(&protected_dir.join("secret.txt"));
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_path_allowed() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        let result = boundary.validate_path(&temp.path().join("test.txt"));
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_path_denied() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        let result = boundary.validate_path(Path::new("/tmp/outside"));
        assert!(result.is_err());
    }

    // Task 116: Canonical path handling tests

    #[test]
    fn test_missing_parent_directory() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new()
            .with_allowed_roots(vec![temp.path().to_path_buf()])
            .with_allow_parent_traversal(false);

        // Path with missing parent - canonicalize will fail or resolve symlinks
        let missing_parent = temp.path().join("nonexistent").join("file.txt");
        // When parent doesn't exist, canonicalize fails on some systems
        // But the path should still be checked via starts_with
        let is_allowed = boundary.is_path_allowed(&missing_parent);
        // Path is in workspace based on starts_with
        assert!(is_allowed);
    }

    #[test]
    fn test_symlink_to_outside_denied() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        // Create a symlink inside workspace pointing outside
        let link_path = temp.path().join("link_to_outside");
        #[cfg(unix)]
        std::os::unix::fs::symlink("/tmp", &link_path).unwrap();

        // With canonicalization, symlinks pointing outside workspace are DENIED
        // This is correct security behavior
        assert!(!boundary.is_path_allowed(&link_path));
    }

    #[test]
    fn test_symlink_within_workspace_allowed() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        // Create a symlink inside workspace pointing to another in-workspace path
        let target = temp.path().join("target.txt");
        std::fs::write(&target, "content").unwrap();

        let link_path = temp.path().join("link_to_target");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, &link_path).unwrap();

        // Symlink to in-workspace target should be allowed
        assert!(boundary.is_path_allowed(&link_path));
    }

    #[test]
    fn test_nested_symlink_to_outside_denied() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        // Create nested directories with symlink pointing outside
        let src_dir = temp.path().join("src");
        std::fs::create_dir(&src_dir).unwrap();

        let link_to_etc = src_dir.join("etc_link");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc", &link_to_etc).unwrap();
            // Symlink pointing to /etc (outside workspace) should be denied
            assert!(!boundary.is_path_allowed(&link_to_etc));
        }
    }

    #[test]
    fn test_unix_path_handling() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        // Standard Unix paths within workspace
        assert!(boundary.is_path_allowed(&temp.path().join("src/main.rs")));
        assert!(boundary.is_path_allowed(&temp.path().join("./src/main.rs")));

        // Paths outside workspace - only allowed if they pass starts_with
        // /usr/bin is not inside /tmp/xxx so it should be denied
        assert!(!boundary.is_path_allowed(Path::new("/usr/bin")));
    }

    #[test]
    fn test_path_with_dotdot_escape() {
        let temp = TempDir::new().unwrap();
        let workspace = temp.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        let boundary = WorkspaceBoundary::new()
            .with_allowed_roots(vec![workspace.clone()])
            .with_allow_parent_traversal(false);

        let missing_outside = workspace.join("../missing.txt");
        assert!(missing_outside.canonicalize().is_err());
        for path in [&missing_outside, Path::new("../missing.txt")] {
            assert!(!boundary.is_path_allowed(path));
            assert!(boundary.validate_path(path).is_err());
        }
        assert!(boundary.validate_path(&workspace.join("new.txt")).is_ok());
    }

    #[test]
    fn test_symlink_escape_detection() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        // Symlink pointing outside workspace is denied
        let link_in_workspace = temp.path().join("workspace_link");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc", &link_in_workspace).unwrap();
            // Symlink target is outside workspace, so denied
            assert!(!boundary.is_path_allowed(&link_in_workspace));
        }
    }

    #[test]
    fn test_nested_symlinks() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        // Create nested directories with symlink
        let src_dir = temp.path().join("src");
        std::fs::create_dir(&src_dir).unwrap();

        let link_to_etc = src_dir.join("etc_link");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc", &link_to_etc).unwrap();
            // Symlink to outside workspace should be denied
            assert!(!boundary.is_path_allowed(&link_to_etc));
        }
    }

    #[test]
    fn test_new_file_path_preservation() {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let boundary =
            WorkspaceBoundary::new().with_allowed_roots(vec![temp_dir.path().to_path_buf()]);

        // For new files that don't exist yet, canonicalize will fail
        // We need to preserve the intended target path
        let new_file_path = temp_dir.path().join("new").join("file.txt");

        // This file doesn't exist, so canonicalize fails
        // We should use the raw path for validation
        let is_allowed = boundary.is_path_allowed(&new_file_path);
        // The parent directory "new" doesn't exist but path starts with root
        assert!(is_allowed);
    }

    #[test]
    fn test_windows_style_paths_on_unix() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        // Unix-style absolute paths
        let unix_path = Path::new("/home/user/project");
        // This is absolute but not in workspace, so should be denied
        assert!(!boundary.is_path_allowed(unix_path));

        let in_workspace = temp.path().join("project");
        assert!(boundary.is_path_allowed(&in_workspace));
    }

    #[test]
    fn test_path_normalization() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        // Multiple slashes - should still work
        assert!(boundary.is_path_allowed(&temp.path().join("src//main.rs")));
        assert!(boundary.is_path_allowed(&temp.path().join("src///main.rs")));

        // Dot components
        assert!(boundary.is_path_allowed(&temp.path().join("./src/main.rs")));
        assert!(boundary.is_path_allowed(&temp.path().join("src/./main.rs")));
    }

    #[test]
    fn test_protected_path_with_symlink() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new()
            .with_allowed_roots(vec![temp.path().to_path_buf()])
            .with_protected_paths(vec![temp.path().join(".ssh")]);

        let ssh_dir = temp.path().join(".ssh");
        std::fs::create_dir(&ssh_dir).unwrap();

        // Direct access to protected path
        assert!(boundary.is_path_protected(&ssh_dir));
        assert!(boundary.is_path_protected(&ssh_dir.join("id_rsa")));

        // Create symlink to .ssh from inside workspace
        let link_to_ssh = temp.path().join("link_to_ssh");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&ssh_dir, &link_to_ssh).unwrap();
            // The symlink itself is not protected as a path
            assert!(boundary.is_path_allowed(&link_to_ssh));
        }
    }

    #[test]
    fn test_preserve_intended_target_for_new_file() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        // Path to a new file in a new directory
        let intended_path = temp.path().join("new_project").join("src").join("lib.rs");

        // We want to preserve this exact path for error messages
        // even if canonicalize() would fail
        let is_allowed = boundary.is_path_allowed(&intended_path);
        // The path passes allowed check because it starts with root
        assert!(is_allowed);
    }

    #[test]
    fn test_path_with_trailing_slash() {
        let temp = TempDir::new().unwrap();
        let boundary = WorkspaceBoundary::new().with_allowed_roots(vec![temp.path().to_path_buf()]);

        // Paths with trailing slashes
        assert!(boundary.is_path_allowed(&temp.path().join("src/")));
        assert!(boundary.is_path_allowed(&temp.path().join("src")));
    }
}
