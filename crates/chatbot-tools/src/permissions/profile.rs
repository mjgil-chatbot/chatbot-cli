#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PermissionProfile {
    ReadOnly,
    Plan,
    WorkspaceWrite,
    #[default]
    Auto,
    FullAccess,
}

impl PermissionProfile {
    pub fn allows_write(&self) -> bool {
        match self {
            PermissionProfile::ReadOnly => false,
            PermissionProfile::Plan => false,
            PermissionProfile::WorkspaceWrite => true,
            PermissionProfile::Auto => true,
            PermissionProfile::FullAccess => true,
        }
    }

    pub fn allows_shell(&self) -> bool {
        match self {
            PermissionProfile::ReadOnly => false,
            PermissionProfile::Plan => false,
            PermissionProfile::WorkspaceWrite => true,
            PermissionProfile::Auto => true,
            PermissionProfile::FullAccess => true,
        }
    }

    pub fn allows_network(&self) -> bool {
        match self {
            PermissionProfile::ReadOnly => false,
            PermissionProfile::Plan => false,
            PermissionProfile::WorkspaceWrite => true,
            PermissionProfile::Auto => true,
            PermissionProfile::FullAccess => true,
        }
    }

    pub fn allows_git_mutation(&self) -> bool {
        match self {
            PermissionProfile::ReadOnly => false,
            PermissionProfile::Plan => false,
            PermissionProfile::WorkspaceWrite => true,
            PermissionProfile::Auto => true,
            PermissionProfile::FullAccess => true,
        }
    }
}
