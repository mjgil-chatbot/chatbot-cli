use crate::plugin::basic::BasicPlugin;
use crate::plugin::error::{PluginError, PluginResult};
use crate::plugin::lifecycle::{Plugin, PluginPhase};
use crate::plugin::metadata::PluginMetadata;
use crate::plugin::provider::ProviderPlugin;
use crate::plugin::tool::ToolPlugin;
use std::collections::HashMap;
use std::sync::RwLock;

/// Plugin registry for managing loaded plugins.
///
/// The registry maintains a collection of plugins and provides
/// discovery, activation, and lookup operations.
pub struct PluginRegistry {
    plugins: RwLock<HashMap<String, Box<dyn Plugin>>>,
    tool_plugins: RwLock<HashMap<String, Vec<String>>>, // tool_name -> plugin_name
    provider_plugins: RwLock<HashMap<String, Vec<String>>>, // provider_family -> plugin_name
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginRegistry {
    /// Create a new empty plugin registry.
    pub fn new() -> Self {
        Self {
            plugins: RwLock::new(HashMap::new()),
            tool_plugins: RwLock::new(HashMap::new()),
            provider_plugins: RwLock::new(HashMap::new()),
        }
    }

    /// Register a plugin with the registry.
    ///
    /// The plugin's init method will be called with the provided config.
    pub fn register(&self, plugin: Box<dyn Plugin>, config: serde_json::Value) -> PluginResult<()> {
        let name = plugin.metadata().name.clone();

        // Check if already registered
        {
            let plugins = self.plugins.read().unwrap();
            if plugins.contains_key(&name) {
                return Err(PluginError::AlreadyRegistered(name));
            }
        }

        // Initialize the plugin
        let mut plugin = plugin;
        plugin.init(config)?;

        // Register it
        {
            let mut plugins = self.plugins.write().unwrap();
            plugins.insert(name.clone(), plugin);
        }

        Ok(())
    }

    /// Register a tool plugin and index its tools.
    pub fn register_tool_plugin(
        &self,
        plugin: Box<dyn ToolPlugin>,
        config: serde_json::Value,
    ) -> PluginResult<()> {
        let name = plugin.metadata().name.clone();
        let tool_names = plugin.tool_names();

        // First register as base plugin
        self.register(plugin, config)?;

        // Then index tools
        {
            let mut tool_plugins = self.tool_plugins.write().unwrap();
            for tool_name in tool_names {
                tool_plugins
                    .entry(tool_name)
                    .or_default()
                    .push(name.clone());
            }
        }

        Ok(())
    }

    /// Register a provider plugin and index its providers.
    pub fn register_provider_plugin(
        &self,
        plugin: Box<dyn ProviderPlugin>,
        config: serde_json::Value,
    ) -> PluginResult<()> {
        let name = plugin.metadata().name.clone();
        let families = plugin.provider_families();

        // First register as base plugin
        self.register(plugin, config)?;

        // Then index providers
        {
            let mut provider_plugins = self.provider_plugins.write().unwrap();
            for family in families {
                provider_plugins
                    .entry(family)
                    .or_default()
                    .push(name.clone());
            }
        }

        Ok(())
    }

    /// Get a plugin by name.
    pub fn get(&self, name: &str) -> Option<PluginMetadata> {
        let plugins = self.plugins.read().unwrap();
        plugins.get(name).map(|plugin| plugin.metadata().clone())
    }

    /// Get all registered plugin names.
    pub fn plugin_names(&self) -> Vec<String> {
        let plugins = self.plugins.read().unwrap();
        plugins.keys().cloned().collect()
    }

    /// Get plugins that provide a specific tool.
    pub fn get_tool_providers(&self, tool_name: &str) -> Vec<String> {
        let tool_plugins = self.tool_plugins.read().unwrap();
        tool_plugins.get(tool_name).cloned().unwrap_or_default()
    }

    /// Get plugins that provide a specific provider family.
    pub fn get_provider_plugins(&self, family: &str) -> Vec<String> {
        let provider_plugins = self.provider_plugins.read().unwrap();
        provider_plugins.get(family).cloned().unwrap_or_default()
    }

    /// Unregister a plugin by name.
    pub fn unregister(&self, name: &str) -> PluginResult<()> {
        let was_present = {
            let mut plugins = self.plugins.write().unwrap();
            plugins.remove(name).is_some()
        };

        if !was_present {
            return Err(PluginError::NotFound(name.to_string()));
        }

        // Remove from tool index
        {
            let mut tool_plugins = self.tool_plugins.write().unwrap();
            tool_plugins.retain(|_, names| !names.iter().any(|n| n == name));
        }

        // Remove from provider index
        {
            let mut provider_plugins = self.provider_plugins.write().unwrap();
            provider_plugins.retain(|_, names| !names.iter().any(|n| n == name));
        }

        Ok(())
    }

    /// Check if a plugin with the given name is registered.
    pub fn contains(&self, name: &str) -> bool {
        let plugins = self.plugins.read().unwrap();
        plugins.contains_key(name)
    }

    /// Get the count of registered plugins.
    pub fn len(&self) -> usize {
        let plugins = self.plugins.read().unwrap();
        plugins.len()
    }

    /// Check if the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Discover plugins from a directory.
    ///
    /// Looks for `.chatbot-plugin` files in the directory and attempts
    /// to load them as plugins. The config should contain plugin-specific
    /// configuration as JSON.
    pub fn discover_from_dir(&self, dir: &std::path::Path) -> PluginResult<Vec<String>> {
        let mut loaded = Vec::new();

        if !dir.exists() {
            return Ok(loaded);
        }

        let entries = std::fs::read_dir(dir)
            .map_err(|e| PluginError::Init(format!("Failed to read plugin directory: {}", e)))?;

        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .map(|e| e == "chatbot-plugin")
                .unwrap_or(false)
            {
                match self.load_plugin_file(&path) {
                    Ok(name) => loaded.push(name),
                    Err(e) => {
                        // Log but continue loading other plugins
                        eprintln!("Failed to load plugin {:?}: {}", path, e);
                    }
                }
            }
        }

        Ok(loaded)
    }

    /// Load a plugin from a file.
    fn load_plugin_file(&self, path: &std::path::Path) -> PluginResult<String> {
        let contents = std::fs::read_to_string(path)
            .map_err(|e| PluginError::Init(format!("Failed to read plugin file: {}", e)))?;

        let config: serde_json::Value = serde_json::from_str(&contents)
            .map_err(|e| PluginError::Init(format!("Invalid plugin config JSON: {}", e)))?;

        let name = config
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| PluginError::Init("Plugin config missing 'name' field".to_string()))?;

        let version = config
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("1.0.0");

        let plugin_type = config
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("generic");

        // Create a basic plugin based on type
        match plugin_type {
            "tool" => {
                let tools = config
                    .get("tools")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();

                let plugin = BasicPlugin {
                    metadata: PluginMetadata::new(name, version).with_description(
                        config
                            .get("description")
                            .and_then(|v| v.as_str())
                            .unwrap_or(""),
                    ),
                    phase: PluginPhase::Discovered,
                    tools,
                    providers: Vec::new(),
                    permission_profile: "Auto".to_string(),
                };
                let boxed: Box<dyn Plugin> = Box::new(plugin);
                self.register(
                    boxed,
                    config
                        .get("config")
                        .cloned()
                        .unwrap_or(serde_json::json!({})),
                )?;
            }
            "provider" => {
                let providers = config
                    .get("providers")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();

                let plugin = BasicPlugin {
                    metadata: PluginMetadata::new(name, version).with_description(
                        config
                            .get("description")
                            .and_then(|v| v.as_str())
                            .unwrap_or(""),
                    ),
                    phase: PluginPhase::Discovered,
                    tools: Vec::new(),
                    providers,
                    permission_profile: "Auto".to_string(),
                };
                let boxed: Box<dyn Plugin> = Box::new(plugin);
                self.register(
                    boxed,
                    config
                        .get("config")
                        .cloned()
                        .unwrap_or(serde_json::json!({})),
                )?;
            }
            _ => {
                let plugin = BasicPlugin {
                    metadata: PluginMetadata::new(name, version).with_description(
                        config
                            .get("description")
                            .and_then(|v| v.as_str())
                            .unwrap_or(""),
                    ),
                    phase: PluginPhase::Discovered,
                    tools: Vec::new(),
                    providers: Vec::new(),
                    permission_profile: "Auto".to_string(),
                };
                let boxed: Box<dyn Plugin> = Box::new(plugin);
                self.register(
                    boxed,
                    config
                        .get("config")
                        .cloned()
                        .unwrap_or(serde_json::json!({})),
                )?;
            }
        }

        Ok(name.to_string())
    }

    /// Activate a plugin by name.
    pub fn activate(&self, name: &str) -> PluginResult<()> {
        // Currently plugins are auto-activated on registration
        // This method exists for future plugin lifecycle control
        let _ = name;
        Ok(())
    }

    /// Deactivate a plugin by name.
    pub fn deactivate(&self, name: &str) -> PluginResult<()> {
        let mut plugins = self.plugins.write().unwrap();
        if let Some(_plugin) = plugins.get_mut(name) {
            // Mark as deactivated (would need phase mutation)
            let _ = name;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ToolExecutionResult;
    use serde_json::json;

    struct TestPlugin {
        metadata: PluginMetadata,
        phase: PluginPhase,
        config: Option<serde_json::Value>,
    }

    impl TestPlugin {
        fn new(name: &str, version: &str) -> Self {
            Self {
                metadata: PluginMetadata::new(name, version),
                phase: PluginPhase::Discovered,
                config: None,
            }
        }
    }

    impl Plugin for TestPlugin {
        fn metadata(&self) -> &PluginMetadata {
            &self.metadata
        }

        fn init(&mut self, config: serde_json::Value) -> PluginResult<()> {
            self.config = Some(config);
            self.phase = PluginPhase::Active;
            Ok(())
        }

        fn shutdown(&mut self) -> PluginResult<()> {
            self.phase = PluginPhase::ShuttingDown;
            Ok(())
        }

        fn phase(&self) -> PluginPhase {
            self.phase
        }
    }

    struct TestToolPlugin {
        metadata: PluginMetadata,
        tools: Vec<String>,
        phase: PluginPhase,
    }

    impl TestToolPlugin {
        fn new(name: &str, tools: Vec<&str>) -> Self {
            Self {
                metadata: PluginMetadata::new(name, "1.0.0"),
                tools: tools.iter().map(|s| s.to_string()).collect(),
                phase: PluginPhase::Discovered,
            }
        }
    }

    impl Plugin for TestToolPlugin {
        fn metadata(&self) -> &PluginMetadata {
            &self.metadata
        }

        fn init(&mut self, _config: serde_json::Value) -> PluginResult<()> {
            self.phase = PluginPhase::Active;
            Ok(())
        }

        fn shutdown(&mut self) -> PluginResult<()> {
            self.phase = PluginPhase::ShuttingDown;
            Ok(())
        }

        fn phase(&self) -> PluginPhase {
            self.phase
        }
    }

    impl ToolPlugin for TestToolPlugin {
        fn tool_names(&self) -> Vec<String> {
            self.tools.clone()
        }

        fn tool_schemas(&self) -> Vec<crate::tool_registry::ToolSchema> {
            self.tools
                .iter()
                .map(|name| crate::tool_registry::ToolSchema {
                    name: name.clone(),
                    description: format!("Test tool '{}'", name),
                    parameters: serde_json::json!({}),
                    privilege: crate::tool_registry::ToolPrivilege::Public,
                    source: crate::tool_registry::ToolSource::Plugin(
                        "test-tool-plugin".to_string(),
                    ),
                    enabled: true,
                })
                .collect()
        }

        fn execute_tool(
            &self,
            tool_name: &str,
            _arguments: serde_json::Value,
        ) -> PluginResult<ToolExecutionResult> {
            if !self.has_tool(tool_name) {
                return Err(PluginError::NotFound(format!(
                    "Tool '{}' not found",
                    tool_name
                )));
            }
            Ok(ToolExecutionResult {
                success: true,
                output: format!("Tool '{}' executed", tool_name),
                error: None,
            })
        }

        fn check_tool_permission(
            &self,
            tool_name: &str,
            permission_profile: &str,
        ) -> PluginResult<()> {
            let write_tools = ["write_file", "str_replace", "shell"];
            if write_tools.contains(&tool_name)
                && (permission_profile == "ReadOnly" || permission_profile == "Plan")
            {
                return Err(PluginError::Activation(format!(
                    "Tool '{}' requires write permissions",
                    tool_name
                )));
            }
            Ok(())
        }
    }

    #[test]
    fn test_plugin_registry_register() {
        let registry = PluginRegistry::new();
        let plugin = Box::new(TestPlugin::new("test", "1.0.0"));

        registry.register(plugin, json!({})).unwrap();

        assert!(registry.contains("test"));
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn test_plugin_registry_duplicate() {
        let registry = PluginRegistry::new();
        let plugin1 = Box::new(TestPlugin::new("test", "1.0.0"));
        let plugin2 = Box::new(TestPlugin::new("test", "1.0.0"));

        registry.register(plugin1, json!({})).unwrap();
        let result = registry.register(plugin2, json!({}));

        assert!(matches!(result, Err(PluginError::AlreadyRegistered(_))));
    }

    #[test]
    fn test_plugin_registry_unregister() {
        let registry = PluginRegistry::new();
        let plugin = Box::new(TestPlugin::new("test", "1.0.0"));

        registry.register(plugin, json!({})).unwrap();
        assert!(registry.contains("test"));

        registry.unregister("test").unwrap();
        assert!(!registry.contains("test"));
    }

    #[test]
    fn test_plugin_registry_not_found() {
        let registry = PluginRegistry::new();
        let result = registry.unregister("nonexistent");
        assert!(matches!(result, Err(PluginError::NotFound(_))));
    }

    #[test]
    fn test_plugin_registry_get() {
        let registry = PluginRegistry::new();
        let plugin = Box::new(TestPlugin::new("test", "1.0.0"));

        registry.register(plugin, json!({})).unwrap();

        let retrieved = registry.get("test");
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_tool_plugin_registration() {
        let registry = PluginRegistry::new();
        let plugin = Box::new(TestToolPlugin::new("tool-plugin", vec!["tool1", "tool2"]));

        registry.register_tool_plugin(plugin, json!({})).unwrap();

        let providers = registry.get_tool_providers("tool1");
        assert!(providers.contains(&"tool-plugin".to_string()));

        let providers2 = registry.get_tool_providers("tool2");
        assert!(providers2.contains(&"tool-plugin".to_string()));

        let providers3 = registry.get_tool_providers("nonexistent");
        assert!(providers3.is_empty());
    }

    #[test]
    fn test_plugin_names() {
        let registry = PluginRegistry::new();
        registry
            .register(Box::new(TestPlugin::new("plugin1", "1.0.0")), json!({}))
            .unwrap();
        registry
            .register(Box::new(TestPlugin::new("plugin2", "1.0.0")), json!({}))
            .unwrap();

        let names = registry.plugin_names();
        assert_eq!(names.len(), 2);
        assert!(names.contains(&"plugin1".to_string()));
        assert!(names.contains(&"plugin2".to_string()));
    }

    #[test]
    fn test_plugin_phase_transitions() {
        let mut plugin = TestPlugin::new("test", "1.0.0");

        assert_eq!(plugin.phase(), PluginPhase::Discovered);

        plugin.init(json!({})).unwrap();
        assert_eq!(plugin.phase(), PluginPhase::Active);

        plugin.shutdown().unwrap();
        assert_eq!(plugin.phase(), PluginPhase::ShuttingDown);
    }

    #[test]
    fn test_plugin_registry_activate_deactivate() {
        let registry = PluginRegistry::new();
        let plugin = Box::new(TestPlugin::new("test", "1.0.0"));

        registry.register(plugin, json!({})).unwrap();

        // Activate should succeed
        registry.activate("test").unwrap();

        // Deactivate should succeed
        registry.deactivate("test").unwrap();
    }

    #[test]
    fn test_plugin_registry_empty_dir() {
        let registry = PluginRegistry::new();
        let temp_dir = tempfile::tempdir().unwrap();

        let loaded = registry.discover_from_dir(temp_dir.path()).unwrap();
        assert!(loaded.is_empty());
    }

    #[test]
    fn test_plugin_registry_contains() {
        let registry = PluginRegistry::new();
        assert!(!registry.contains("test"));

        let plugin = Box::new(TestPlugin::new("test", "1.0.0"));
        registry.register(plugin, json!({})).unwrap();

        assert!(registry.contains("test"));
    }

    #[test]
    fn test_plugin_registry_len() {
        let registry = PluginRegistry::new();
        assert_eq!(registry.len(), 0);

        registry
            .register(Box::new(TestPlugin::new("p1", "1.0.0")), json!({}))
            .unwrap();
        assert_eq!(registry.len(), 1);

        registry
            .register(Box::new(TestPlugin::new("p2", "1.0.0")), json!({}))
            .unwrap();
        assert_eq!(registry.len(), 2);
    }

    #[test]
    fn test_plugin_registry_is_empty() {
        let registry = PluginRegistry::new();
        assert!(registry.is_empty());

        registry
            .register(Box::new(TestPlugin::new("test", "1.0.0")), json!({}))
            .unwrap();
        assert!(!registry.is_empty());
    }
}
