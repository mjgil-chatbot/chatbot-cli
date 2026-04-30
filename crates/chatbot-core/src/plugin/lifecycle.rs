use std::fmt::Debug;

/// Lifecycle phase of a plugin
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginPhase {
    /// Plugin is discovered but not initialized
    Discovered,
    /// Plugin is initializing
    Initializing,
    /// Plugin is active and ready
    Active,
    /// Plugin is paused/deactivated
    Deactivated,
    /// Plugin is shutting down
    ShuttingDown,
}

/// Core plugin trait that all plugins must implement.
///
/// Plugins provide a lifecycle with init/shutdown methods and
/// metadata for discovery and management.
pub trait Plugin: Send + Sync {
    /// Get the plugin metadata.
    fn metadata(&self) -> &super::metadata::PluginMetadata;

    /// Initialize the plugin with configuration.
    /// Called once when the plugin is first loaded.
    fn init(&mut self, config: serde_json::Value) -> super::error::PluginResult<()>;

    /// Shutdown the plugin gracefully.
    /// Called when the chatbot is shutting down or the plugin is being unloaded.
    fn shutdown(&mut self) -> super::error::PluginResult<()>;

    /// Get the current lifecycle phase.
    fn phase(&self) -> PluginPhase;
}
