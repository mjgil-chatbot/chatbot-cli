use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagedPolicy {
    pub version: String,
    pub policy_id: String,
    pub locked_settings: LockedSettings,
    pub allowed_overrides: Vec<String>,
    pub metadata: PolicyMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockedSettings {
    pub provider_allowlist: ProviderAllowlist,
    pub permission_defaults: PermissionDefaults,
    pub mcp_allowlist: McpAllowlist,
    pub telemetry_settings: TelemetrySettings,
    pub custom_rules: Vec<CustomRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderAllowlist {
    pub enabled: bool,
    pub providers: Vec<ProviderEntry>,
    pub denied_providers: Vec<ProviderEntry>,
    pub model_allowlist: Vec<String>,
    pub endpoint_restrictions: Vec<EndpointRestriction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderEntry {
    pub provider_type: String,
    pub provider_name: String,
    pub allowed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointRestriction {
    pub base_url_pattern: String,
    pub allowed: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionDefaults {
    pub default_profile: String,
    pub allowed_tools: Vec<String>,
    pub denied_tools: Vec<String>,
    pub max_file_size_bytes: Option<u64>,
    pub allowed_directories: Vec<String>,
    pub denied_directories: Vec<String>,
    pub require_approval_for: Vec<String>,
    pub auto_approve_unsafe: bool,
}

impl Default for PermissionDefaults {
    fn default() -> Self {
        Self {
            default_profile: "minimal".to_string(),
            allowed_tools: Vec::new(),
            denied_tools: Vec::new(),
            max_file_size_bytes: Some(1_000_000),
            allowed_directories: Vec::new(),
            denied_directories: vec!["/etc".to_string(), "/var".to_string(), "/root".to_string()],
            require_approval_for: vec![
                "Shell".to_string(),
                "WriteFile".to_string(),
                "ApplyPatch".to_string(),
            ],
            auto_approve_unsafe: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpAllowlist {
    pub enabled: bool,
    pub allowed_servers: Vec<McpServerEntry>,
    pub denied_servers: Vec<McpServerEntry>,
    pub allowed_transports: Vec<String>,
    pub allowed_commands: Vec<String>,
    pub allowed_url_patterns: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerEntry {
    pub name: String,
    pub transport: Option<String>,
    pub command: Option<String>,
    pub args: Option<Vec<String>>,
    pub url: Option<String>,
    pub allowed_tools: Vec<String>,
    pub denied_tools: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySettings {
    pub enabled: bool,
    pub collect_commands: bool,
    pub collect_failures: bool,
    pub collect_latency: bool,
    pub collect_provider_category: bool,
    pub redact_prompts: bool,
    pub redact_code: bool,
    pub redact_secrets: bool,
    pub opt_in_required: bool,
}

impl Default for TelemetrySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            collect_commands: false,
            collect_failures: false,
            collect_latency: false,
            collect_provider_category: true,
            redact_prompts: true,
            redact_code: true,
            redact_secrets: true,
            opt_in_required: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomRule {
    pub id: String,
    pub name: String,
    pub description: String,
    pub condition: RuleCondition,
    pub action: RuleAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleCondition {
    pub tool: Option<String>,
    pub path_pattern: Option<String>,
    pub provider: Option<String>,
    pub session_tag: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RuleAction {
    Allow,
    Deny,
    RequireApproval,
    LogOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyMetadata {
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub created_by: String,
    pub organization: Option<String>,
    pub description: Option<String>,
}

impl ManagedPolicy {
    pub fn new(policy_id: impl Into<String>, created_by: impl Into<String>) -> Self {
        let now = chrono::Utc::now();
        Self {
            version: "1.0".to_string(),
            policy_id: policy_id.into(),
            locked_settings: LockedSettings {
                provider_allowlist: ProviderAllowlist {
                    enabled: false,
                    providers: Vec::new(),
                    denied_providers: Vec::new(),
                    model_allowlist: Vec::new(),
                    endpoint_restrictions: Vec::new(),
                },
                permission_defaults: PermissionDefaults::default(),
                mcp_allowlist: McpAllowlist {
                    enabled: false,
                    allowed_servers: Vec::new(),
                    denied_servers: Vec::new(),
                    allowed_transports: vec!["stdio".to_string(), "sse".to_string()],
                    allowed_commands: Vec::new(),
                    allowed_url_patterns: Vec::new(),
                },
                telemetry_settings: TelemetrySettings::default(),
                custom_rules: Vec::new(),
            },
            allowed_overrides: vec!["profile".to_string(), "output_format".to_string()],
            metadata: PolicyMetadata {
                created_at: now,
                updated_at: now,
                created_by: created_by.into(),
                organization: None,
                description: None,
            },
        }
    }

    pub fn with_provider_lock(mut self, allowlist: ProviderAllowlist) -> Self {
        self.locked_settings.provider_allowlist = allowlist;
        self
    }

    pub fn with_permission_defaults(mut self, defaults: PermissionDefaults) -> Self {
        self.locked_settings.permission_defaults = defaults;
        self
    }

    pub fn with_mcp_lock(mut self, allowlist: McpAllowlist) -> Self {
        self.locked_settings.mcp_allowlist = allowlist;
        self
    }

    pub fn with_telemetry_settings(mut self, settings: TelemetrySettings) -> Self {
        self.locked_settings.telemetry_settings = settings;
        self
    }

    pub fn add_custom_rule(&mut self, rule: CustomRule) {
        self.locked_settings.custom_rules.push(rule);
    }

    pub fn can_override(&self, setting: &str) -> bool {
        self.allowed_overrides.iter().any(|s| s == setting)
    }

    pub fn load_from_path(path: &PathBuf) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read policy file: {}", e))?;
        serde_json::from_str(&content).map_err(|e| format!("Failed to parse policy file: {}", e))
    }

    pub fn save(&self, path: &PathBuf) -> Result<(), String> {
        let content = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize policy: {}", e))?;
        std::fs::write(path, content).map_err(|e| format!("Failed to write policy file: {}", e))
    }
}

pub struct PolicyManager {
    policies: HashMap<String, ManagedPolicy>,
    active_policy_id: Option<String>,
    config_dir: PathBuf,
}

impl PolicyManager {
    pub fn new(config_dir: PathBuf) -> Self {
        Self {
            policies: HashMap::new(),
            active_policy_id: None,
            config_dir,
        }
    }

    pub fn register_policy(&mut self, policy: ManagedPolicy) {
        self.policies.insert(policy.policy_id.clone(), policy);
    }

    pub fn set_active_policy(&mut self, policy_id: &str) -> Result<(), String> {
        if self.policies.contains_key(policy_id) {
            self.active_policy_id = Some(policy_id.to_string());
            Ok(())
        } else {
            Err(format!("Policy not found: {}", policy_id))
        }
    }

    pub fn get_active_policy(&self) -> Option<&ManagedPolicy> {
        self.active_policy_id
            .as_ref()
            .and_then(|id| self.policies.get(id))
    }

    pub fn get_policy(&self, policy_id: &str) -> Option<&ManagedPolicy> {
        self.policies.get(policy_id)
    }

    pub fn list_policies(&self) -> Vec<&ManagedPolicy> {
        self.policies.values().collect()
    }

    pub fn check_provider_allowed(
        &self,
        provider_type: &str,
        provider_name: &str,
    ) -> PolicyCheckResult {
        if let Some(policy) = self.get_active_policy() {
            let allowlist = &policy.locked_settings.provider_allowlist;
            if !allowlist.enabled {
                return PolicyCheckResult::Allowed;
            }

            for entry in &allowlist.providers {
                if entry.provider_type == provider_type
                    && entry.provider_name == provider_name
                    && entry.allowed
                {
                    return PolicyCheckResult::Allowed;
                }
            }

            for entry in &allowlist.denied_providers {
                if entry.provider_type == provider_type && entry.provider_name == provider_name {
                    return PolicyCheckResult::Denied {
                        reason: format!(
                            "Provider {}:{} is explicitly denied by policy",
                            provider_type, provider_name
                        ),
                    };
                }
            }

            if !allowlist.providers.is_empty() {
                return PolicyCheckResult::Denied {
                    reason: format!(
                        "Provider {}:{} is not in the allowed list",
                        provider_type, provider_name
                    ),
                };
            }
        }
        PolicyCheckResult::Allowed
    }

    pub fn check_tool_allowed(&self, tool_name: &str) -> PolicyCheckResult {
        if let Some(policy) = self.get_active_policy() {
            let defaults = &policy.locked_settings.permission_defaults;

            for denied in &defaults.denied_tools {
                if denied == tool_name {
                    return PolicyCheckResult::Denied {
                        reason: format!("Tool {} is denied by policy", tool_name),
                    };
                }
            }

            if !defaults.allowed_tools.is_empty()
                && !defaults.allowed_tools.iter().any(|t| t == tool_name)
            {
                return PolicyCheckResult::Denied {
                    reason: format!("Tool {} is not in the allowed list", tool_name),
                };
            }

            for _denied_dir in &defaults.denied_directories {
                if tool_name == "WriteFile" || tool_name == "ReadFile" {
                    // Path checking would be done at runtime
                }
            }
        }
        PolicyCheckResult::Allowed
    }

    pub fn check_telemetry_enabled(&self) -> bool {
        self.get_active_policy()
            .map(|p| p.locked_settings.telemetry_settings.enabled)
            .unwrap_or(false)
    }

    pub fn load_policies_from_dir(&mut self) -> Result<(), String> {
        let policies_dir = self.config_dir.join("policies");
        if !policies_dir.exists() {
            return Ok(());
        }

        for entry in std::fs::read_dir(&policies_dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(policy) = ManagedPolicy::load_from_path(&path) {
                    self.policies.insert(policy.policy_id.clone(), policy);
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PolicyCheckResult {
    Allowed,
    Denied { reason: String },
}

impl PolicyCheckResult {
    pub fn is_allowed(&self) -> bool {
        matches!(self, PolicyCheckResult::Allowed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_policy() -> ManagedPolicy {
        ManagedPolicy::new("test-policy", "test@example.com")
    }

    #[test]
    fn test_policy_new() {
        let policy = create_test_policy();
        assert_eq!(policy.policy_id, "test-policy");
        assert_eq!(policy.version, "1.0");
    }

    #[test]
    fn test_provider_allowlist_enabled() {
        let policy = ManagedPolicy::new("test", "user").with_provider_lock(ProviderAllowlist {
            enabled: true,
            providers: vec![ProviderEntry {
                provider_type: "openai".to_string(),
                provider_name: "gpt-5".to_string(),
                allowed: true,
            }],
            denied_providers: Vec::new(),
            model_allowlist: Vec::new(),
            endpoint_restrictions: Vec::new(),
        });

        let manager = PolicyManager::new(PathBuf::from("/tmp"));
        let mut mgr = manager;
        mgr.register_policy(policy);
        mgr.set_active_policy("test").unwrap();

        assert!(matches!(
            mgr.check_provider_allowed("openai", "gpt-5"),
            PolicyCheckResult::Allowed
        ));
        assert!(matches!(
            mgr.check_provider_allowed("anthropic", "claude"),
            PolicyCheckResult::Denied { .. }
        ));
    }

    #[test]
    fn test_provider_allowlist_disabled() {
        let manager = PolicyManager::new(PathBuf::from("/tmp"));
        assert!(matches!(
            manager.check_provider_allowed("any", "provider"),
            PolicyCheckResult::Allowed
        ));
    }

    #[test]
    fn test_tool_denial() {
        let policy =
            ManagedPolicy::new("test", "user").with_permission_defaults(PermissionDefaults {
                denied_tools: vec!["Shell".to_string()],
                ..Default::default()
            });

        let mut manager = PolicyManager::new(PathBuf::from("/tmp"));
        manager.register_policy(policy);
        manager.set_active_policy("test").unwrap();

        assert!(matches!(
            manager.check_tool_allowed("Shell"),
            PolicyCheckResult::Denied { .. }
        ));
        assert!(matches!(
            manager.check_tool_allowed("ReadFile"),
            PolicyCheckResult::Allowed
        ));
    }

    #[test]
    fn test_can_override() {
        let mut policy = create_test_policy();
        policy.allowed_overrides = vec!["profile".to_string(), "output_format".to_string()];

        assert!(policy.can_override("profile"));
        assert!(policy.can_override("output_format"));
        assert!(!policy.can_override("provider"));
        assert!(!policy.can_override("permission_defaults"));
    }

    #[test]
    fn test_policy_save_load() {
        let policy = create_test_policy();
        let path = PathBuf::from("/tmp/test-policy.json");

        policy.save(&path).unwrap();
        let loaded = ManagedPolicy::load_from_path(&path).unwrap();

        assert_eq!(loaded.policy_id, policy.policy_id);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn test_telemetry_defaults_disabled() {
        let policy = create_test_policy();
        let manager = PolicyManager::new(PathBuf::from("/tmp"));
        let mut mgr = manager;
        mgr.register_policy(policy);

        assert!(!mgr.check_telemetry_enabled());
    }

    #[test]
    fn test_policy_with_custom_rules() {
        let mut policy = create_test_policy();
        policy.add_custom_rule(CustomRule {
            id: "rule-1".to_string(),
            name: "Deny Write to /etc".to_string(),
            description: "Prevent writes to system directories".to_string(),
            condition: RuleCondition {
                tool: Some("WriteFile".to_string()),
                path_pattern: Some("/etc/.*".to_string()),
                provider: None,
                session_tag: None,
            },
            action: RuleAction::Deny,
        });

        assert_eq!(policy.locked_settings.custom_rules.len(), 1);
    }

    #[test]
    fn test_mcp_allowlist() {
        let policy = ManagedPolicy::new("test", "user").with_mcp_lock(McpAllowlist {
            enabled: true,
            allowed_servers: vec![McpServerEntry {
                name: "filesystem".to_string(),
                transport: Some("stdio".to_string()),
                command: Some("npx".to_string()),
                args: Some(vec![
                    "-y".to_string(),
                    "@modelcontextprotocol/server-filesystem".to_string(),
                ]),
                url: None,
                allowed_tools: vec!["read_file".to_string(), "list_directory".to_string()],
                denied_tools: vec![],
            }],
            denied_servers: Vec::new(),
            allowed_transports: vec!["stdio".to_string()],
            allowed_commands: vec![],
            allowed_url_patterns: vec![],
        });

        let mut manager = PolicyManager::new(PathBuf::from("/tmp"));
        manager.register_policy(policy);

        let retrieved = manager.get_policy("test").unwrap();
        assert!(retrieved.locked_settings.mcp_allowlist.enabled);
        assert_eq!(
            retrieved
                .locked_settings
                .mcp_allowlist
                .allowed_servers
                .len(),
            1
        );
    }

    #[test]
    fn test_permission_defaults() {
        let defaults = PermissionDefaults::default();
        assert_eq!(defaults.default_profile, "minimal");
        assert!(defaults.denied_directories.contains(&"/etc".to_string()));
        assert!(defaults.require_approval_for.contains(&"Shell".to_string()));
    }

    #[test]
    fn test_policy_check_result_is_allowed() {
        assert!(PolicyCheckResult::Allowed.is_allowed());
        assert!(!PolicyCheckResult::Denied {
            reason: "test".to_string()
        }
        .is_allowed());
    }
}
