use regex::Regex;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct ProtectedPathPolicy {
    protected_paths: Vec<PathBuf>,
    protected_patterns: Vec<Regex>,
    #[allow(dead_code)]
    custom_protected: Vec<String>,
}

impl ProtectedPathPolicy {
    pub fn new() -> Self {
        let mut policy = Self {
            protected_paths: vec![],
            protected_patterns: vec![],
            custom_protected: vec![],
        };
        policy.init_default_protected();
        policy
    }

    fn init_default_protected(&mut self) {
        #[cfg(unix)]
        {
            self.protected_paths.push(PathBuf::from("/.git"));
            self.protected_paths.push(PathBuf::from("/.ssh"));
            self.protected_paths.push(PathBuf::from("/etc/passwd"));
            self.protected_paths.push(PathBuf::from("/etc/shadow"));
        }
        #[cfg(windows)]
        {
            self.protected_paths
                .push(PathBuf::from(r"C:\Windows\System32"));
            self.protected_paths
                .push(PathBuf::from(r"C:\Program Files"));
        }

        self.protected_patterns.push(Regex::new(r"\.env$").unwrap());
        self.protected_patterns
            .push(Regex::new(r"\.git/hooks").unwrap());
        self.protected_patterns.push(Regex::new(r"\.ssh/").unwrap());
        self.protected_patterns
            .push(Regex::new(r"credential").unwrap());
        self.protected_patterns.push(Regex::new(r"\.key$").unwrap());
        self.protected_patterns.push(Regex::new(r"\.pem$").unwrap());
        self.protected_patterns
            .push(Regex::new(r"password").unwrap());
    }

    pub fn add_protected_path(&mut self, path: PathBuf) {
        self.protected_paths.push(path);
    }

    pub fn add_protected_pattern(&mut self, pattern: &str) {
        if let Ok(regex) = Regex::new(pattern) {
            self.protected_patterns.push(regex);
        }
    }

    pub fn is_path_protected(&self, path: &std::path::Path) -> bool {
        let path_str = path.to_string_lossy();

        if self
            .protected_patterns
            .iter()
            .any(|r| r.is_match(&path_str))
        {
            return true;
        }

        for protected in &self.protected_paths {
            if path.starts_with(protected) || path == protected {
                return true;
            }
        }

        false
    }

    pub fn check_read_allowed(&self, path: &std::path::Path) -> bool {
        !self.is_path_protected(path)
    }

    pub fn check_write_allowed(&self, path: &std::path::Path) -> bool {
        !self.is_path_protected(path)
    }

    pub fn get_protected_paths(&self) -> Vec<String> {
        self.protected_paths
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect()
    }
}

impl Default for ProtectedPathPolicy {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_protected_git_directory() {
        let temp = tempfile::TempDir::new().unwrap();
        let git_dir = temp.path().join(".git");
        std::fs::create_dir(&git_dir).unwrap();

        let mut policy = ProtectedPathPolicy::new();
        policy.add_protected_path(git_dir.clone());
        assert!(policy.is_path_protected(&git_dir));
    }

    #[test]
    fn test_protected_env_file() {
        let temp = tempfile::TempDir::new().unwrap();
        let env_file = temp.path().join(".env");
        std::fs::write(&env_file, "SECRET=value").unwrap();

        let policy = ProtectedPathPolicy::new();
        assert!(policy.is_path_protected(&env_file));
    }

    #[test]
    fn test_add_custom_protected() {
        let temp = tempfile::TempDir::new().unwrap();
        let mut policy = ProtectedPathPolicy::new();
        policy.add_protected_path(temp.path().to_path_buf());
        assert!(policy.is_path_protected(temp.path()));
    }

    #[test]
    fn test_custom_pattern() {
        let mut policy = ProtectedPathPolicy::new();
        policy.add_protected_pattern(r"^/important/.*\.txt$");
        assert!(policy.is_path_protected(std::path::Path::new("/important/file.txt")));
        assert!(!policy.is_path_protected(std::path::Path::new("/other/file.txt")));
    }
}
