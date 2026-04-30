use crate::managed_policy::policy::*;
use std::collections::HashMap;
use std::path::PathBuf;

/// Manager for handling multiple managed policies
pub struct PolicyManager {
    policies: HashMap<String, ManagedPolicy>,
    active_org_id: Option<String>,
}

impl PolicyManager {
    pub fn new() -> Self {
        Self {
            policies: HashMap::new(),
            active_org_id: None,
        }
    }

    pub fn load_policy(&mut self, org_id: &str, path: PathBuf) -> std::io::Result<()> {
        let policy = ManagedPolicy::load_from_file(&path)?;
        if policy.org_id != org_id {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "Policy org_id {} does not match requested {}",
                    policy.org_id, org_id
                ),
            ));
        }
        self.policies.insert(org_id.to_string(), policy);
        Ok(())
    }

    pub fn set_active_org(&mut self, org_id: &str) {
        self.active_org_id = Some(org_id.to_string());
    }

    pub fn get_active_policy(&self) -> Option<&ManagedPolicy> {
        self.active_org_id
            .as_ref()
            .and_then(|id| self.policies.get(id))
    }

    pub fn get_policy(&self, org_id: &str) -> Option<&ManagedPolicy> {
        self.policies.get(org_id)
    }

    pub fn is_tool_allowed(&self, tool_name: &str) -> bool {
        self.get_active_policy()
            .map(|p| p.is_tool_allowed(tool_name))
            .unwrap_or(true)
    }

    pub fn is_provider_allowed(&self, provider_name: &str) -> bool {
        self.get_active_policy()
            .map(|p| p.is_provider_allowed(provider_name))
            .unwrap_or(true)
    }

    pub fn is_mcp_server_allowed(&self, server_name: &str) -> bool {
        self.get_active_policy()
            .map(|p| p.is_mcp_server_allowed(server_name))
            .unwrap_or(true)
    }

    pub fn get_locked_permission_profile(&self) -> Option<String> {
        self.get_active_policy()
            .and_then(|p| p.get_locked_permission_profile().map(String::from))
    }

    pub fn get_locked_approval_mode(&self) -> Option<String> {
        self.get_active_policy()
            .and_then(|p| p.get_locked_approval_mode().map(String::from))
    }

    pub fn is_sandbox_locked(&self) -> Option<bool> {
        self.get_active_policy().and_then(|p| p.is_sandbox_locked())
    }

    pub fn can_override_setting(&self, setting_name: &str) -> bool {
        self.get_active_policy()
            .map(|p| {
                !matches!(
                    setting_name,
                    "permission_profile"
                        | "approval_mode"
                        | "sandbox_enabled"
                        | "network_policy"
                        | "guardian_rules"
                )
            })
            .unwrap_or(true)
    }
}

impl Default for PolicyManager {
    fn default() -> Self {
        Self::new()
    }
}
