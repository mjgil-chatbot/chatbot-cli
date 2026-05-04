use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ProtectedPaths {
    patterns: Vec<ProtectedPattern>,
}

#[derive(Debug, Clone)]
enum ProtectedPattern {
    Exact(PathBuf),
    Prefix(String),
}

impl ProtectedPaths {
    pub fn new() -> Self {
        let mut paths = Self {
            patterns: Vec::new(),
        };
        paths.add_defaults();
        paths
    }

    fn add_defaults(&mut self) {
        // Git directory
        self.add_prefix(".git");

        // Environment files
        self.add_exact(".env");
        self.add_exact(".env.local");
        self.add_exact(".env.production");
        self.add_exact(".env.development");
        self.add_exact(".env.test");

        // SSH keys and credentials
        self.add_prefix(".ssh");
        self.add_prefix(".aws");
        self.add_prefix(".gcloud");
        self.add_prefix(".docker");
        self.add_prefix(".azure");
        self.add_prefix(".kube");

        // Certificate and keychain files
        self.add_prefix("/etc/ssl");
        self.add_prefix("/etc/pki");
        self.add_prefix("/etc/certs");
        self.add_prefix("/root/.pki");
        self.add_prefix("/root/.guile");
        self.add_exact(".gnupg");
        self.add_prefix(".gnupg");
        self.add_exact(".netrc");
        self.add_exact(".npmrc");
        self.add_exact(".pypirc");
        self.add_exact(".git-credentials");
        self.add_exact(".gitconfig");

        // System paths
        self.add_prefix("/etc");
        self.add_prefix("/root");
        self.add_prefix("/home");

        // Temporary system paths
        self.add_prefix("/tmp");
        self.add_prefix("/var");

        // Cloud provider credentials
        self.add_exact("credentials.json");
        self.add_exact("access_tokens.json");
        self.add_exact("sa-key.json");
    }

    pub fn add_exact(&mut self, path: &str) {
        self.patterns
            .push(ProtectedPattern::Exact(PathBuf::from(path)));
    }

    pub fn add_prefix(&mut self, path: &str) {
        self.patterns
            .push(ProtectedPattern::Prefix(path.to_string()));
    }

    pub fn is_protected(&self, path: &Path) -> bool {
        let path_str = path.to_string_lossy().to_string();

        for pattern in &self.patterns {
            match pattern {
                ProtectedPattern::Exact(p) => {
                    if path == p || path_str == p.to_string_lossy() {
                        return true;
                    }
                    // Check if path ends with the protected path
                    let p_str = p.to_string_lossy().to_string();
                    if path_str.ends_with(&p_str) {
                        let path_parts: Vec<&str> = path_str.split('/').collect();
                        let p_parts: Vec<&str> = p_str.split('/').collect();
                        if path_parts.len() >= p_parts.len() {
                            let end_parts: Vec<&str> =
                                path_parts[path_parts.len() - p_parts.len()..].to_vec();
                            if end_parts.iter().zip(p_parts.iter()).all(|(a, b)| *a == *b) {
                                return true;
                            }
                        }
                    }
                }
                ProtectedPattern::Prefix(p) => {
                    if path_str.starts_with(p) {
                        return true;
                    }
                    // Check if any path component matches the prefix
                    let path_parts: Vec<&str> = path_str.split('/').collect();
                    for part in &path_parts {
                        if part == p {
                            return true;
                        }
                    }
                }
            }
        }

        false
    }

    pub fn check_path(&self, path: &Path, profile: super::PermissionProfile) -> PathCheckResult {
        if !profile.allows_write() && self.is_protected(path) {
            return PathCheckResult::Denied {
                reason: "Path is protected".to_string(),
            };
        }

        if self.is_protected(path) && !profile.allows_git_mutation() {
            let path_str = path.to_string_lossy();
            if path_str.contains(".git") {
                return PathCheckResult::Denied {
                    reason: "Git mutations are not allowed in this profile".to_string(),
                };
            }
        }

        PathCheckResult::Allowed
    }
}

impl Default for ProtectedPaths {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub enum PathCheckResult {
    Allowed,
    Denied { reason: String },
}
