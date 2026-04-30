//! Temp directory utilities for testing.

use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

/// A temporary workspace that is automatically cleaned up.
pub struct TempWorkspace {
    _temp_dir: TempDir,
    path: PathBuf,
}

impl TempWorkspace {
    /// Create a new temporary workspace.
    pub fn new() -> std::io::Result<Self> {
        let temp_dir = tempfile::tempdir()?;
        let path = temp_dir.path().to_path_buf();

        // Create standard workspace structure
        fs::create_dir_all(path.join(".git"))?;
        fs::create_dir_all(path.join("src"))?;

        Ok(Self {
            _temp_dir: temp_dir,
            path,
        })
    }

    /// Create a temp workspace with a file.
    pub fn with_file(name: &str, content: &str) -> std::io::Result<Self> {
        let workspace = Self::new()?;
        let file_path = workspace.path.join(name);
        fs::write(&file_path, content)?;
        Ok(workspace)
    }

    /// Get the workspace root path.
    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    /// Create a subdirectory.
    pub fn create_dir(&self, name: &str) -> std::io::Result<PathBuf> {
        let dir = self.path.join(name);
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    /// Write a file to the workspace.
    pub fn write_file(&self, name: &str, content: &str) -> std::io::Result<PathBuf> {
        let file_path = self.path.join(name);
        if let Some(parent) = file_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&file_path, content)?;
        Ok(file_path)
    }

    /// Read a file from the workspace.
    pub fn read_file(&self, name: &str) -> std::io::Result<String> {
        fs::read_to_string(self.path.join(name))
    }

    /// Check if a file exists in the workspace.
    pub fn exists(&self, name: &str) -> bool {
        self.path.join(name).exists()
    }
}

impl Default for TempWorkspace {
    fn default() -> Self {
        Self::new().expect("Failed to create temp workspace")
    }
}

impl std::fmt::Debug for TempWorkspace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TempWorkspace")
            .field("path", &self.path)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_temp_workspace_new() {
        let workspace = TempWorkspace::new().unwrap();
        assert!(workspace.path().exists());
        assert!(workspace.path().join(".git").exists());
    }

    #[test]
    fn test_temp_workspace_with_file() {
        let workspace = TempWorkspace::with_file("test.txt", "hello").unwrap();
        assert!(workspace.exists("test.txt"));
        assert_eq!(workspace.read_file("test.txt").unwrap(), "hello");
    }

    #[test]
    fn test_temp_workspace_create_dir() {
        let workspace = TempWorkspace::new().unwrap();
        let dir = workspace.create_dir("subdir/deep").unwrap();
        assert!(dir.exists());
    }

    #[test]
    fn test_temp_workspace_write_file() {
        let workspace = TempWorkspace::new().unwrap();
        let path = workspace.write_file("nested/path.txt", "content").unwrap();
        assert!(path.exists());
        assert_eq!(workspace.read_file("nested/path.txt").unwrap(), "content");
    }
}
