use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionProfile {
    ReadOnly,
    Plan,
    WorkspaceWrite,
    Auto,
    FullAccess,
}

impl PermissionProfile {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "read_only" | "readonly" | "read" => Some(Self::ReadOnly),
            "plan" => Some(Self::Plan),
            "workspace_write" | "workspace-write" | "write" => Some(Self::WorkspaceWrite),
            "auto" => Some(Self::Auto),
            "full_access" | "full-access" | "full" => Some(Self::FullAccess),
            _ => None,
        }
    }

    pub fn allows_read(&self) -> bool {
        matches!(
            self,
            Self::ReadOnly | Self::Plan | Self::WorkspaceWrite | Self::Auto | Self::FullAccess
        )
    }

    pub fn allows_write(&self) -> bool {
        matches!(self, Self::WorkspaceWrite | Self::Auto | Self::FullAccess)
    }

    pub fn allows_shell(&self) -> bool {
        matches!(self, Self::WorkspaceWrite | Self::Auto | Self::FullAccess)
    }

    pub fn allows_network(&self) -> bool {
        matches!(self, Self::Auto | Self::FullAccess)
    }

    pub fn allows_destructive(&self) -> bool {
        matches!(self, Self::FullAccess)
    }

    pub fn requires_approval(&self, tool_category: &ToolCategory) -> bool {
        match (self, tool_category) {
            (Self::ReadOnly, _) => false,
            (Self::Plan, ToolCategory::Read) => false,
            (Self::Plan, ToolCategory::Write) => false,
            (Self::WorkspaceWrite, ToolCategory::Write) => true,
            (Self::Auto, ToolCategory::Destructive) => true,
            (Self::FullAccess, _) => false,
            _ => false,
        }
    }
}

impl FromStr for PermissionProfile {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolCategory {
    Read,
    Write,
    Shell,
    Network,
    Destructive,
}

impl ToolCategory {
    pub fn from_tool_name(tool_name: &str) -> Self {
        let name_lower = tool_name.to_lowercase();
        if name_lower.contains("shell") {
            Self::Shell
        } else if name_lower.contains("write")
            || name_lower.contains("patch")
            || name_lower.contains("str_replace")
            || name_lower.contains("git_apply")
            || name_lower.contains("run_tests")
        {
            Self::Write
        } else if name_lower.contains("web_search")
            || name_lower.contains("web_fetch")
            || name_lower.contains("open_browser")
        {
            Self::Network
        } else if name_lower.contains("delete")
            || name_lower.contains("remove")
            || name_lower.contains("destroy")
        {
            Self::Destructive
        } else {
            Self::Read
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionChecker {
    profile: PermissionProfile,
    approved_tools: HashSet<String>,
    denied_tools: HashSet<String>,
}

impl PermissionChecker {
    pub fn new(profile: PermissionProfile) -> Self {
        Self {
            profile,
            approved_tools: HashSet::new(),
            denied_tools: HashSet::new(),
        }
    }

    pub fn with_approved_tools(mut self, tools: Vec<String>) -> Self {
        self.approved_tools.extend(tools);
        self
    }

    pub fn with_denied_tools(mut self, tools: Vec<String>) -> Self {
        self.denied_tools.extend(tools);
        self
    }

    pub fn can_use_tool(&self, tool_name: &str) -> bool {
        if !self.denied_tools.is_empty() && self.denied_tools.contains(tool_name) {
            return false;
        }

        if !self.approved_tools.is_empty() && self.approved_tools.contains(tool_name) {
            return true;
        }

        let category = ToolCategory::from_tool_name(tool_name);

        match category {
            ToolCategory::Read => self.profile.allows_read(),
            ToolCategory::Write => self.profile.allows_write(),
            ToolCategory::Shell => self.profile.allows_shell(),
            ToolCategory::Network => self.profile.allows_network(),
            ToolCategory::Destructive => self.profile.allows_destructive(),
        }
    }

    pub fn requires_approval_for_tool(&self, tool_name: &str) -> bool {
        let category = ToolCategory::from_tool_name(tool_name);
        self.profile.requires_approval(&category)
    }

    pub fn get_profile(&self) -> PermissionProfile {
        self.profile
    }
}

impl Default for PermissionChecker {
    fn default() -> Self {
        Self::new(PermissionProfile::ReadOnly)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_permission_profile_from_str() {
        assert_eq!(
            "read_only".parse::<PermissionProfile>().ok(),
            Some(PermissionProfile::ReadOnly)
        );
        assert_eq!(
            "plan".parse::<PermissionProfile>().ok(),
            Some(PermissionProfile::Plan)
        );
        assert_eq!(
            "workspace_write".parse::<PermissionProfile>().ok(),
            Some(PermissionProfile::WorkspaceWrite)
        );
        assert_eq!(
            "auto".parse::<PermissionProfile>().ok(),
            Some(PermissionProfile::Auto)
        );
        assert_eq!(
            "full_access".parse::<PermissionProfile>().ok(),
            Some(PermissionProfile::FullAccess)
        );
        assert_eq!("invalid".parse::<PermissionProfile>().ok(), None);
    }

    #[test]
    fn test_permission_profile_permissions() {
        assert!(PermissionProfile::ReadOnly.allows_read());
        assert!(!PermissionProfile::ReadOnly.allows_write());
        assert!(!PermissionProfile::ReadOnly.allows_shell());
        assert!(!PermissionProfile::ReadOnly.allows_network());

        assert!(PermissionProfile::FullAccess.allows_read());
        assert!(PermissionProfile::FullAccess.allows_write());
        assert!(PermissionProfile::FullAccess.allows_shell());
        assert!(PermissionProfile::FullAccess.allows_network());
        assert!(PermissionProfile::FullAccess.allows_destructive());
    }

    #[test]
    fn test_permission_checker_read_only() {
        let checker = PermissionChecker::new(PermissionProfile::ReadOnly);
        assert!(checker.can_use_tool("list_dir"));
        assert!(!checker.can_use_tool("write_file"));
        assert!(!checker.can_use_tool("shell"));
    }

    #[test]
    fn test_permission_checker_with_explicit_tools() {
        let checker = PermissionChecker::new(PermissionProfile::ReadOnly)
            .with_approved_tools(vec!["shell".to_string()]);
        assert!(checker.can_use_tool("list_dir"));
        assert!(checker.can_use_tool("shell"));
    }

    #[test]
    fn test_permission_checker_denied_tools() {
        let checker = PermissionChecker::new(PermissionProfile::FullAccess)
            .with_denied_tools(vec!["shell".to_string()]);
        assert!(checker.can_use_tool("write_file"));
        assert!(!checker.can_use_tool("shell"));
    }

    #[test]
    fn test_tool_category_from_name() {
        assert_eq!(ToolCategory::from_tool_name("list_dir"), ToolCategory::Read);
        assert_eq!(
            ToolCategory::from_tool_name("write_file"),
            ToolCategory::Write
        );
        assert_eq!(ToolCategory::from_tool_name("shell"), ToolCategory::Shell);
        assert_eq!(
            ToolCategory::from_tool_name("web_search"),
            ToolCategory::Network
        );
        assert_eq!(
            ToolCategory::from_tool_name("delete_file"),
            ToolCategory::Destructive
        );
    }
}
