use std::path::{Path, PathBuf};

/// Resolves effective writable roots from workspace, additional paths, and overrides.
pub struct WritableRootResolver {
    /// Base workspace root.
    workspace_root: PathBuf,
    /// Additional allowed paths beyond workspace.
    additional_paths: Vec<PathBuf>,
    /// Explicit overrides (these bypass additional path checks).
    overrides: Vec<PathBuf>,
}

impl WritableRootResolver {
    /// Create a new resolver with the given workspace root.
    pub fn new(workspace_root: PathBuf) -> Self {
        Self {
            workspace_root,
            additional_paths: Vec::new(),
            overrides: Vec::new(),
        }
    }

    /// Add an additional allowed path.
    pub fn add_additional_path(&mut self, path: PathBuf) {
        self.additional_paths.push(path);
    }

    /// Add an explicit override path.
    pub fn add_override(&mut self, path: PathBuf) {
        self.overrides.push(path);
    }

    /// Get all effective writable roots.
    pub fn writable_roots(&self) -> Vec<PathBuf> {
        let mut roots = vec![self.workspace_root.clone()];
        roots.extend(self.additional_paths.clone());
        roots.extend(self.overrides.clone());
        roots
    }

    /// Check if a path is within any writable root.
    pub fn is_writable(&self, path: &Path) -> bool {
        let path = path.strip_prefix("/").unwrap_or(path);
        for root in &self.writable_roots() {
            let root = root.strip_prefix("/").unwrap_or(root);
            if path.starts_with(root) {
                return true;
            }
        }
        false
    }
}
