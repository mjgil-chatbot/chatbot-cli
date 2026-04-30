use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub plugin_type: PluginType,
    pub author: PluginAuthor,
    pub signing_key_fingerprint: Option<String>,
    pub trust_level: TrustLevel,
    pub permissions: PluginPermissions,
    pub dependencies: Vec<PluginDependency>,
    pub hooks: Vec<PluginHook>,
    pub metadata: PluginMetadata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PluginType {
    Skill,
    Subagent,
    McpBundle,
    Theme,
    Provider,
}

impl PluginType {
    pub fn as_str(&self) -> &'static str {
        match self {
            PluginType::Skill => "skill",
            PluginType::Subagent => "subagent",
            PluginType::McpBundle => "mcp_bundle",
            PluginType::Theme => "theme",
            PluginType::Provider => "provider",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginAuthor {
    pub name: String,
    pub email: Option<String>,
    pub organization: Option<String>,
    pub repository: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrustLevel {
    Untrusted,
    Community,
    Verified,
    Official,
}

impl TrustLevel {
    pub fn can_install(&self) -> bool {
        matches!(
            self,
            TrustLevel::Community | TrustLevel::Verified | TrustLevel::Official
        )
    }

    pub fn requires_approval(&self) -> bool {
        matches!(self, TrustLevel::Untrusted | TrustLevel::Community)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginPermissions {
    pub file_access: FileAccessLevel,
    pub network_access: bool,
    pub shell_access: bool,
    pub credential_access: bool,
    pub allowed_tools: Vec<String>,
    pub denied_tools: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileAccessLevel {
    None,
    ReadOnly,
    ReadWrite,
    Full,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginDependency {
    pub plugin_id: String,
    pub version_constraint: String,
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginHook {
    pub hook_type: String,
    pub handler: String,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginMetadata {
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub downloads: u64,
    pub rating: f64,
    pub tags: Vec<String>,
    pub compatibility: HashMap<String, String>,
}

pub struct PluginRegistry {
    registry_url: Option<String>,
    local_plugins: HashMap<String, PluginManifest>,
    installed_plugins: HashMap<String, InstalledPlugin>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledPlugin {
    pub manifest: PluginManifest,
    pub install_path: PathBuf,
    pub enabled: bool,
    pub auto_update: bool,
    pub last_update: chrono::DateTime<chrono::Utc>,
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self {
            registry_url: None,
            local_plugins: HashMap::new(),
            installed_plugins: HashMap::new(),
        }
    }

    pub fn with_registry_url(mut self, url: &str) -> Self {
        self.registry_url = Some(url.to_string());
        self
    }

    pub fn register_local(&mut self, manifest: PluginManifest) -> Result<(), String> {
        // All trust levels can be registered locally
        // Installation will be blocked for Untrusted via can_install()
        self.local_plugins.insert(manifest.id.clone(), manifest);
        Ok(())
    }

    pub fn install_plugin(&mut self, plugin_id: &str) -> Result<InstalledPlugin, String> {
        let manifest = self
            .local_plugins
            .get(plugin_id)
            .ok_or_else(|| format!("Plugin {} not found in registry", plugin_id))?;

        if !manifest.trust_level.can_install() {
            return Err(format!(
                "Plugin {} cannot be installed (trust level: {:?})",
                manifest.name, manifest.trust_level
            ));
        }

        let installed = InstalledPlugin {
            manifest: manifest.clone(),
            install_path: PathBuf::from(format!("~/.chatbot/plugins/{}", plugin_id)),
            enabled: true,
            auto_update: false,
            last_update: chrono::Utc::now(),
        };

        self.installed_plugins
            .insert(plugin_id.to_string(), installed.clone());
        Ok(installed)
    }

    pub fn uninstall_plugin(&mut self, plugin_id: &str) -> Result<(), String> {
        if self.installed_plugins.remove(plugin_id).is_some() {
            Ok(())
        } else {
            Err(format!("Plugin {} not installed", plugin_id))
        }
    }

    pub fn enable_plugin(&mut self, plugin_id: &str) -> Result<(), String> {
        if let Some(installed) = self.installed_plugins.get_mut(plugin_id) {
            installed.enabled = true;
            Ok(())
        } else {
            Err(format!("Plugin {} not installed", plugin_id))
        }
    }

    pub fn disable_plugin(&mut self, plugin_id: &str) -> Result<(), String> {
        if let Some(installed) = self.installed_plugins.get_mut(plugin_id) {
            installed.enabled = false;
            Ok(())
        } else {
            Err(format!("Plugin {} not installed", plugin_id))
        }
    }

    pub fn list_installed(&self) -> Vec<&InstalledPlugin> {
        self.installed_plugins.values().collect()
    }

    pub fn list_local(&self) -> Vec<&PluginManifest> {
        self.local_plugins.values().collect()
    }

    pub fn get_plugin(&self, plugin_id: &str) -> Option<&InstalledPlugin> {
        self.installed_plugins.get(plugin_id)
    }

    pub fn verify_signature(&self, plugin_id: &str, signature: &str) -> Result<bool, String> {
        let manifest = self
            .local_plugins
            .get(plugin_id)
            .ok_or_else(|| format!("Plugin {} not found", plugin_id))?;

        if manifest.signing_key_fingerprint.is_none() {
            return Err(format!("Plugin {} has no signing key", manifest.name));
        }

        // In a real implementation, this would verify the cryptographic signature
        // For now, we just check that a signature was provided
        Ok(!signature.is_empty())
    }
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}

pub struct PluginValidator;

impl PluginValidator {
    pub fn validate_manifest(manifest: &PluginManifest) -> Result<(), String> {
        if manifest.id.is_empty() {
            return Err("Plugin ID cannot be empty".to_string());
        }

        if manifest.name.is_empty() {
            return Err("Plugin name cannot be empty".to_string());
        }

        if manifest.version.is_empty() {
            return Err("Plugin version cannot be empty".to_string());
        }

        for dep in &manifest.dependencies {
            if dep.plugin_id.is_empty() {
                return Err("Dependency plugin ID cannot be empty".to_string());
            }
        }

        for hook in &manifest.hooks {
            if hook.handler.is_empty() {
                return Err("Hook handler cannot be empty".to_string());
            }
        }

        Ok(())
    }

    pub fn check_unsigned_install(&self, manifest: &PluginManifest) -> bool {
        manifest.signing_key_fingerprint.is_none()
    }

    pub fn check_untrusted_install(&self, manifest: &PluginManifest) -> bool {
        manifest.trust_level == TrustLevel::Untrusted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_manifest(trust_level: TrustLevel) -> PluginManifest {
        PluginManifest {
            id: "test-plugin".to_string(),
            name: "Test Plugin".to_string(),
            version: "1.0.0".to_string(),
            description: "A test plugin".to_string(),
            plugin_type: PluginType::Skill,
            author: PluginAuthor {
                name: "Test Author".to_string(),
                email: Some("test@example.com".to_string()),
                organization: None,
                repository: None,
            },
            signing_key_fingerprint: Some("abc123".to_string()),
            trust_level,
            permissions: PluginPermissions {
                file_access: FileAccessLevel::ReadOnly,
                network_access: false,
                shell_access: false,
                credential_access: false,
                allowed_tools: vec![],
                denied_tools: vec![],
            },
            dependencies: vec![],
            hooks: vec![],
            metadata: PluginMetadata {
                created_at: chrono::Utc::now(),
                updated_at: chrono::Utc::now(),
                downloads: 100,
                rating: 4.5,
                tags: vec!["test".to_string()],
                compatibility: HashMap::new(),
            },
        }
    }

    #[test]
    fn test_plugin_registry_new() {
        let registry = PluginRegistry::new();
        assert!(registry.list_installed().is_empty());
    }

    #[test]
    fn test_plugin_registry_with_url() {
        let registry = PluginRegistry::new().with_registry_url("https://plugins.chatbot-cli.dev");
        assert!(registry.registry_url.is_some());
    }

    #[test]
    fn test_register_local_community_trust() {
        let manifest = create_test_manifest(TrustLevel::Community);
        let mut registry = PluginRegistry::new();
        assert!(registry.register_local(manifest).is_ok());
    }

    #[test]
    fn test_register_local_untrusted_succeeds() {
        let manifest = create_test_manifest(TrustLevel::Untrusted);
        let mut registry = PluginRegistry::new();
        // Registration succeeds but installation will fail
        assert!(registry.register_local(manifest).is_ok());
        // Verify the plugin is registered
        assert!(registry.list_local().len() == 1);
    }

    #[test]
    fn test_install_plugin() {
        let manifest = create_test_manifest(TrustLevel::Verified);
        let mut registry = PluginRegistry::new();
        registry.register_local(manifest).unwrap();

        let installed = registry.install_plugin("test-plugin");
        assert!(installed.is_ok());
        assert_eq!(registry.list_installed().len(), 1);
    }

    #[test]
    fn test_install_untrusted_plugin_fails() {
        let manifest = create_test_manifest(TrustLevel::Untrusted);
        let mut registry = PluginRegistry::new();
        registry.register_local(manifest).unwrap();

        let result = registry.install_plugin("test-plugin");
        assert!(result.is_err());
    }

    #[test]
    fn test_uninstall_plugin() {
        let manifest = create_test_manifest(TrustLevel::Community);
        let mut registry = PluginRegistry::new();
        registry.register_local(manifest).unwrap();
        registry.install_plugin("test-plugin").unwrap();

        assert!(registry.uninstall_plugin("test-plugin").is_ok());
        assert!(registry.list_installed().is_empty());
    }

    #[test]
    fn test_enable_disable_plugin() {
        let manifest = create_test_manifest(TrustLevel::Community);
        let mut registry = PluginRegistry::new();
        registry.register_local(manifest).unwrap();
        registry.install_plugin("test-plugin").unwrap();

        registry.disable_plugin("test-plugin").unwrap();
        assert!(!registry.get_plugin("test-plugin").unwrap().enabled);

        registry.enable_plugin("test-plugin").unwrap();
        assert!(registry.get_plugin("test-plugin").unwrap().enabled);
    }

    #[test]
    fn test_trust_level_can_install() {
        assert!(TrustLevel::Community.can_install());
        assert!(TrustLevel::Verified.can_install());
        assert!(TrustLevel::Official.can_install());
        assert!(!TrustLevel::Untrusted.can_install());
    }

    #[test]
    fn test_trust_level_requires_approval() {
        assert!(TrustLevel::Untrusted.requires_approval());
        assert!(TrustLevel::Community.requires_approval());
        assert!(!TrustLevel::Verified.requires_approval());
        assert!(!TrustLevel::Official.requires_approval());
    }

    #[test]
    fn test_plugin_validator_valid_manifest() {
        let manifest = create_test_manifest(TrustLevel::Community);
        assert!(PluginValidator::validate_manifest(&manifest).is_ok());
    }

    #[test]
    fn test_plugin_validator_empty_id() {
        let mut manifest = create_test_manifest(TrustLevel::Community);
        manifest.id = String::new();
        assert!(PluginValidator::validate_manifest(&manifest).is_err());
    }

    #[test]
    fn test_plugin_validator_empty_name() {
        let mut manifest = create_test_manifest(TrustLevel::Community);
        manifest.name = String::new();
        assert!(PluginValidator::validate_manifest(&manifest).is_err());
    }

    #[test]
    fn test_plugin_type_as_str() {
        assert_eq!(PluginType::Skill.as_str(), "skill");
        assert_eq!(PluginType::Subagent.as_str(), "subagent");
        assert_eq!(PluginType::McpBundle.as_str(), "mcp_bundle");
    }

    #[test]
    fn test_verify_signature() {
        let manifest = create_test_manifest(TrustLevel::Community);
        let mut registry = PluginRegistry::new();
        registry.register_local(manifest).unwrap();

        let result = registry.verify_signature("test-plugin", "valid_signature");
        assert!(result.is_ok());
        assert!(result.unwrap());
    }

    #[test]
    fn test_verify_signature_no_key_fails() {
        let mut manifest = create_test_manifest(TrustLevel::Community);
        manifest.signing_key_fingerprint = None;
        let mut registry = PluginRegistry::new();
        registry.register_local(manifest).unwrap();

        let result = registry.verify_signature("test-plugin", "signature");
        assert!(result.is_err());
    }

    #[test]
    fn test_plugin_validator_unsigned_install() {
        let mut manifest = create_test_manifest(TrustLevel::Community);
        manifest.signing_key_fingerprint = None;
        let validator = PluginValidator;
        assert!(validator.check_unsigned_install(&manifest));
    }

    #[test]
    fn test_plugin_validator_untrusted_install() {
        let manifest = create_test_manifest(TrustLevel::Untrusted);
        let validator = PluginValidator;
        assert!(validator.check_untrusted_install(&manifest));
    }

    #[test]
    fn test_file_access_level() {
        assert_eq!(FileAccessLevel::None as u8, 0);
        assert_eq!(FileAccessLevel::ReadOnly as u8, 1);
        assert_eq!(FileAccessLevel::ReadWrite as u8, 2);
        assert_eq!(FileAccessLevel::Full as u8, 3);
    }

    #[test]
    fn test_installed_plugin_fields() {
        let manifest = create_test_manifest(TrustLevel::Community);
        let installed = InstalledPlugin {
            manifest: manifest.clone(),
            install_path: PathBuf::from("/tmp/test"),
            enabled: true,
            auto_update: true,
            last_update: chrono::Utc::now(),
        };

        assert_eq!(installed.manifest.name, "Test Plugin");
        assert!(installed.enabled);
        assert!(installed.auto_update);
    }
}
