//! Policy engine for chatbot.
//!
//! Manages permission profiles, path rules, and approval routing.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Permission profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionProfile {
    /// Strict profile - requires approval for most actions.
    Strict,
    /// Standard profile - moderate checks.
    Standard,
    /// Permissive profile - minimal restrictions.
    Permissive,
}

/// Path rule for file access.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathRule {
    /// Pattern to match (e.g., "/home/user/*").
    pub pattern: String,
    /// Whether this path is allowed.
    pub allowed: bool,
    /// Whether this path requires approval.
    pub requires_approval: bool,
}

/// Permission decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    Allow,
    Deny,
    Ask,
}

/// Policy engine.
pub struct PolicyEngine {
    /// Current permission profile.
    profile: PermissionProfile,
    /// Path rules.
    path_rules: Vec<PathRule>,
    /// Approved paths (writable roots).
    approved_paths: HashSet<String>,
    /// Allowed commands.
    allowed_commands: HashSet<String>,
}

impl PolicyEngine {
    /// Create a new policy engine with default settings.
    pub fn new() -> Self {
        Self {
            profile: PermissionProfile::Standard,
            path_rules: Vec::new(),
            approved_paths: HashSet::new(),
            allowed_commands: HashSet::from(
                ["git", "cargo", "rustc", "rustfmt", "clippy"].map(String::from),
            ),
        }
    }

    /// Set the permission profile.
    pub fn with_profile(mut self, profile: PermissionProfile) -> Self {
        self.profile = profile;
        self
    }

    /// Add a path rule.
    pub fn add_path_rule(mut self, rule: PathRule) -> Self {
        self.path_rules.push(rule);
        self
    }

    /// Add an approved path.
    pub fn add_approved_path(mut self, path: &str) -> Self {
        self.approved_paths.insert(path.to_string());
        self
    }

    /// Check if a path is allowed.
    pub fn check_path(&self, path: &str) -> Permission {
        for rule in &self.path_rules {
            if glob_match(&rule.pattern, path) {
                return if rule.allowed {
                    Permission::Allow
                } else {
                    Permission::Deny
                };
            }
        }

        // Default based on profile
        match self.profile {
            PermissionProfile::Strict => Permission::Ask,
            PermissionProfile::Standard => Permission::Ask,
            PermissionProfile::Permissive => Permission::Allow,
        }
    }

    /// Check if a command is allowed.
    pub fn check_command(&self, command: &str) -> Permission {
        if self.allowed_commands.contains(command)
            || matches!(self.profile, PermissionProfile::Permissive)
        {
            Permission::Allow
        } else {
            Permission::Ask
        }
    }

    /// Check if path is an approved writable root.
    pub fn is_approved_path(&self, path: &str) -> bool {
        self.approved_paths.contains(path)
    }

    /// Get the current profile.
    pub fn profile(&self) -> PermissionProfile {
        self.profile
    }

    /// Get all path rules.
    pub fn path_rules(&self) -> &[PathRule] {
        &self.path_rules
    }
}

impl Default for PolicyEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Simple glob pattern matching.
fn glob_match(pattern: &str, text: &str) -> bool {
    if pattern == "*" {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix("/*") {
        if !text.starts_with(prefix) {
            return false;
        }
        // remainder must be exactly one path segment after prefix (starting with /)
        let remainder = &text[prefix.len()..];
        // Must start with / and have no more slashes after the first char
        return remainder.starts_with('/') && !remainder[1..].contains('/');
    }
    if let Some(prefix) = pattern.strip_suffix("/**") {
        return text.starts_with(prefix);
    }
    if let Some(star) = pattern.find('*') {
        let (prefix, suffix) = pattern.split_at(star);
        if !text.starts_with(prefix) {
            return false;
        }
        let suffix = &suffix[1..];
        if suffix.is_empty() {
            return true;
        }
        if let Some(pos) = text[prefix.len()..].find(suffix) {
            return glob_match(suffix, &text[prefix.len()..][pos..]);
        }
        return false;
    }
    pattern == text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_policy_engine_new() {
        let engine = PolicyEngine::new();
        assert_eq!(engine.profile(), PermissionProfile::Standard);
    }

    #[test]
    fn test_policy_engine_with_profile() {
        let engine = PolicyEngine::new().with_profile(PermissionProfile::Strict);
        assert_eq!(engine.profile(), PermissionProfile::Strict);
    }

    #[test]
    fn test_policy_engine_check_command_allowed() {
        let engine = PolicyEngine::new();
        assert!(matches!(engine.check_command("git"), Permission::Allow));
        assert!(matches!(engine.check_command("cargo"), Permission::Allow));
    }

    #[test]
    fn test_policy_engine_check_path_approved() {
        let engine = PolicyEngine::new().add_approved_path("/home/user/project");
        assert!(engine.is_approved_path("/home/user/project"));
        assert!(!engine.is_approved_path("/tmp"));
    }

    #[test]
    fn test_glob_match_star() {
        assert!(glob_match("*", "anything"));
        assert!(glob_match("*", "something"));
    }

    #[test]
    fn test_glob_match_suffix() {
        let engine = PolicyEngine::new().add_path_rule(PathRule {
            pattern: "/home/user/*".to_string(),
            allowed: true,
            requires_approval: false,
        });

        assert!(matches!(
            engine.check_path("/home/user/file.txt"),
            Permission::Allow
        ));
        assert!(matches!(engine.check_path("/home/other"), Permission::Ask));
    }

    #[test]
    fn test_permission_profile_default() {
        let engine = PolicyEngine::new();
        // Standard profile should ask by default
        assert!(matches!(
            engine.check_path("/unknown/path"),
            Permission::Ask
        ));
    }
}
