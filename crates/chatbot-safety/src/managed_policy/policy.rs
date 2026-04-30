use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagedPolicy {
    pub version: String,
    pub org_id: String,
    pub locked_settings: LockedSettings,
    pub allowed_tools: Option<Vec<String>>,
    pub denied_tools: Option<Vec<String>>,
    pub allowed_providers: Option<Vec<String>>,
    pub denied_providers: Option<Vec<String>>,
    pub allowed_mcp_servers: Option<Vec<String>>,
    pub denied_mcp_servers: Option<Vec<String>>,
    pub telemetry_enabled: bool,
    pub max_session_age_hours: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockedSettings {
    pub permission_profile: Option<String>,
    pub approval_mode: Option<String>,
    pub guardian_rules: Option<bool>,
    pub sandbox_enabled: Option<bool>,
    pub network_policy: Option<String>,
}

impl ManagedPolicy {
    pub fn load_from_file(path: &PathBuf) -> std::io::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        serde_json::from_str(&content)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }

    pub fn is_tool_allowed(&self, tool_name: &str) -> bool {
        if let Some(ref denied) = self.denied_tools {
            if denied
                .iter()
                .any(|t| t == tool_name || tool_matches_pattern(tool_name, t))
            {
                return false;
            }
        }
        if let Some(ref allowed) = self.allowed_tools {
            if allowed.is_empty() {
                return true;
            }
            allowed
                .iter()
                .any(|t| t == tool_name || tool_matches_pattern(tool_name, t))
        } else {
            true
        }
    }

    pub fn is_provider_allowed(&self, provider_name: &str) -> bool {
        if let Some(ref denied) = self.denied_providers {
            if denied.iter().any(|p| p == provider_name) {
                return false;
            }
        }
        if let Some(ref allowed) = self.allowed_providers {
            if allowed.is_empty() {
                return true; // Empty allowlist means all allowed
            }
            allowed.iter().any(|p| p == provider_name)
        } else {
            true
        }
    }

    pub fn is_mcp_server_allowed(&self, server_name: &str) -> bool {
        if let Some(ref denied) = self.denied_mcp_servers {
            if denied.iter().any(|s| s == server_name) {
                return false;
            }
        }
        if let Some(ref allowed) = self.allowed_mcp_servers {
            if allowed.is_empty() {
                return true; // Empty allowlist means all allowed
            }
            allowed.iter().any(|s| s == server_name)
        } else {
            true
        }
    }

    pub fn get_locked_permission_profile(&self) -> Option<&str> {
        self.locked_settings.permission_profile.as_deref()
    }

    pub fn get_locked_approval_mode(&self) -> Option<&str> {
        self.locked_settings.approval_mode.as_deref()
    }

    pub fn is_sandbox_locked(&self) -> Option<bool> {
        self.locked_settings.sandbox_enabled
    }

    pub fn is_telemetry_allowed(&self) -> bool {
        self.telemetry_enabled
    }
}

fn tool_matches_pattern(tool_name: &str, pattern: &str) -> bool {
    if pattern.ends_with('*') {
        let prefix = &pattern[..pattern.len() - 1];
        tool_name.starts_with(prefix)
    } else {
        tool_name == pattern
    }
}
