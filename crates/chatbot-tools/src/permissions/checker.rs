use std::path::{Path, PathBuf};

use super::{PathCheckResult, PermissionProfile, ProtectedPaths};

pub struct PermissionsChecker {
    profile: PermissionProfile,
    protected_paths: ProtectedPaths,
    workspace_root: Option<PathBuf>,
}

impl PermissionsChecker {
    pub fn new(profile: PermissionProfile) -> Self {
        Self {
            profile,
            protected_paths: ProtectedPaths::new(),
            workspace_root: None,
        }
    }

    pub fn with_workspace_root(mut self, root: PathBuf) -> Self {
        self.workspace_root = Some(root);
        self
    }

    pub fn with_protected_paths(mut self, paths: ProtectedPaths) -> Self {
        self.protected_paths = paths;
        self
    }

    pub fn check_tool_permission(
        &self,
        tool_name: &str,
        path: Option<&Path>,
    ) -> Result<(), String> {
        // Check write permissions for mutating tools
        let write_tools = [
            "write_file",
            "str_replace",
            "apply_patch",
            "git_apply_patch",
            "shell",
            "run_tests",
        ];

        let is_write_tool = write_tools.contains(&tool_name);

        if is_write_tool && !self.profile.allows_write() {
            return Err(format!(
                "Tool '{}' requires write permissions (current profile: {:?})",
                tool_name, self.profile
            ));
        }

        // Check shell permissions
        if tool_name == "shell" && !self.profile.allows_shell() {
            return Err(format!(
                "Shell execution is not allowed in profile {:?}",
                self.profile
            ));
        }

        // Check network permissions for web tools
        let network_tools = ["web_search", "web_fetch"];
        if network_tools.contains(&tool_name) && !self.profile.allows_network() {
            return Err(format!(
                "Network access is not allowed in profile {:?}",
                self.profile
            ));
        }

        // Check workspace boundary
        if let Some(p) = path {
            if let Some(ref root) = self.workspace_root {
                if !p.starts_with(root) && !p.is_relative() {
                    return Err(format!(
                        "Path '{}' is outside workspace boundary",
                        p.display()
                    ));
                }
            }
        }

        Ok(())
    }

    pub fn check_path_access(&self, path: &Path) -> PathCheckResult {
        self.protected_paths.check_path(path, self.profile)
    }

    /// Check read access for a path.
    /// Returns Ok(()) if read is allowed, Err(reason) if denied.
    pub fn check_read_access(&self, path: &Path) -> Result<(), String> {
        // Check workspace boundary for read tools
        if let Some(ref root) = self.workspace_root {
            if !path.is_relative() && !path.starts_with(root) {
                return Err(format!(
                    "Path '{}' is outside workspace boundary",
                    path.display()
                ));
            }
        }
        Ok(())
    }

    /// Check write access for a path.
    /// Returns Ok(()) if write is allowed, Err(reason) if denied.
    pub fn check_write_access(&self, path: &Path) -> Result<(), String> {
        // Profile must allow writes
        if !self.profile.allows_write() {
            return Err(format!(
                "Profile {:?} does not allow write operations",
                self.profile
            ));
        }

        // Check workspace boundary
        if let Some(ref root) = self.workspace_root {
            if !path.is_relative() && !path.starts_with(root) {
                return Err(format!(
                    "Path '{}' is outside workspace boundary",
                    path.display()
                ));
            }
        }

        // Check protected paths
        match self.protected_paths.check_path(path, self.profile) {
            PathCheckResult::Denied { reason } => {
                return Err(reason);
            }
            PathCheckResult::Allowed => {}
        }

        Ok(())
    }
}

impl Default for PermissionsChecker {
    fn default() -> Self {
        Self::new(PermissionProfile::Auto)
    }
}
