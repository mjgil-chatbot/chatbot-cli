use std::fmt::Debug;

/// Provider configuration for initialization
#[derive(Debug, Clone)]
pub struct ProviderConfig {
    pub api_key: Option<String>,
    pub endpoint: Option<String>,
    pub model: Option<String>,
    pub timeout_secs: Option<u64>,
}

impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            api_key: None,
            endpoint: None,
            model: None,
            timeout_secs: Some(60),
        }
    }
}

/// Provider capabilities describing what a provider supports
#[derive(Debug, Clone)]
pub struct ProviderCapabilities {
    pub streaming: bool,
    pub tools: bool,
    pub vision: bool,
    pub json_mode: bool,
}

impl Default for ProviderCapabilities {
    fn default() -> Self {
        Self {
            streaming: true,
            tools: true,
            vision: false,
            json_mode: false,
        }
    }
}

/// Marker trait for plugins that provide model providers.
pub trait ProviderPlugin: super::lifecycle::Plugin {
    /// Get the list of provider families this plugin provides.
    fn provider_families(&self) -> Vec<String>;

    /// Check if this plugin provides a specific provider family.
    fn has_provider(&self, family: &str) -> bool {
        self.provider_families().contains(&family.to_string())
    }

    /// Get the provider capabilities for a specific family.
    fn get_capabilities(&self, family: &str) -> Option<ProviderCapabilities>;

    /// Create a provider instance with the given configuration.
    fn create_provider(
        &self,
        family: &str,
        config: ProviderConfig,
    ) -> super::error::PluginResult<Box<dyn ProviderInstance>>;
}

/// A provider instance created by a ProviderPlugin
///
/// This trait object represents an instantiated provider that can be used
/// to make API calls.
pub trait ProviderInstance: Send + Sync + Debug {
    /// Get the provider family name.
    fn family(&self) -> &str;

    /// Get the model name used by this provider.
    fn model(&self) -> &str;

    /// Check if streaming is supported.
    fn supports_streaming(&self) -> bool;
}
