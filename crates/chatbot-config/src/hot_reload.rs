//! Runtime configuration hot-reload for chatbot-cli.
//!
//! Provides config file watching, change notification,
//! and graceful reload mechanisms.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Hot reload configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotReloadConfig {
    /// Enable hot reload.
    pub enabled: bool,
    /// Config file path to watch.
    pub config_path: Option<PathBuf>,
    /// Polling interval in seconds.
    pub poll_interval_secs: u64,
    /// Whether to restart providers on config change.
    pub restart_providers: bool,
    /// Whether to reload tool registry on config change.
    pub reload_tools: bool,
}

impl Default for HotReloadConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            config_path: None,
            poll_interval_secs: 5,
            restart_providers: true,
            reload_tools: true,
        }
    }
}

impl HotReloadConfig {
    /// Create with config path.
    pub fn with_config_path(mut self, path: PathBuf) -> Self {
        self.config_path = Some(path);
        self
    }

    /// Set polling interval.
    pub fn with_poll_interval(mut self, secs: u64) -> Self {
        self.poll_interval_secs = secs;
        self
    }

    /// Disable provider restart.
    pub fn no_provider_restart(mut self) -> Self {
        self.restart_providers = false;
        self
    }

    /// Disable tool reload.
    pub fn no_tool_reload(mut self) -> Self {
        self.reload_tools = false;
        self
    }
}

/// Config change event types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConfigChangeType {
    /// Model configuration changed.
    Model,
    /// Provider configuration changed.
    Provider,
    /// Routing configuration changed.
    Routing,
    /// Profile changed.
    Profile,
    /// MCP server changed.
    McpServer,
    /// Safety configuration changed.
    Safety,
    /// Logging configuration changed.
    Logging,
    /// Unknown change.
    Unknown,
}

impl std::fmt::Display for ConfigChangeType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigChangeType::Model => write!(f, "model"),
            ConfigChangeType::Provider => write!(f, "provider"),
            ConfigChangeType::Routing => write!(f, "routing"),
            ConfigChangeType::Profile => write!(f, "profile"),
            ConfigChangeType::McpServer => write!(f, "mcp_server"),
            ConfigChangeType::Safety => write!(f, "safety"),
            ConfigChangeType::Logging => write!(f, "logging"),
            ConfigChangeType::Unknown => write!(f, "unknown"),
        }
    }
}

/// A config change event.
#[derive(Debug, Clone)]
pub struct ConfigChangeEvent {
    /// Type of change.
    pub change_type: ConfigChangeType,
    /// Changed keys (e.g., provider names).
    pub changed_keys: Vec<String>,
    /// Timestamp of change.
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

impl ConfigChangeEvent {
    /// Create a new change event.
    pub fn new(change_type: ConfigChangeType) -> Self {
        Self {
            change_type,
            changed_keys: Vec::new(),
            timestamp: chrono::Utc::now(),
        }
    }

    /// Add changed keys.
    pub fn with_keys(mut self, keys: Vec<String>) -> Self {
        self.changed_keys = keys;
        self
    }

    /// Add a single key.
    pub fn with_key(mut self, key: impl Into<String>) -> Self {
        self.changed_keys.push(key.into());
        self
    }
}

/// Config change listener trait.
pub trait ConfigChangeListener: Send + Sync {
    /// Called when config changes.
    fn on_config_change(&self, event: &ConfigChangeEvent);
}

/// Config watcher state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WatcherState {
    /// Idle (not watching).
    #[default]
    Idle,
    /// Active (watching for changes).
    Active,
    /// Paused.
    Paused,
    /// Stopped.
    Stopped,
}

/// Config file watcher.
pub struct ConfigWatcher {
    /// Config path being watched.
    config_path: PathBuf,
    /// Last known modification time.
    last_mtime: Option<std::time::SystemTime>,
    /// Polling interval.
    poll_interval: Duration,
    /// Watcher state.
    state: WatcherState,
    /// Whether a reload is pending.
    reload_pending: AtomicBool,
    /// Listeners for config changes.
    listeners: Vec<Box<dyn ConfigChangeListener>>,
}

impl std::fmt::Debug for ConfigWatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfigWatcher")
            .field("config_path", &self.config_path)
            .field("poll_interval", &self.poll_interval)
            .field("state", &self.state)
            .field("reload_pending", &self.reload_pending)
            .finish()
    }
}

impl ConfigWatcher {
    /// Create a new config watcher.
    pub fn new(config_path: PathBuf) -> Self {
        Self {
            config_path,
            last_mtime: None,
            poll_interval: Duration::from_secs(5),
            state: WatcherState::Idle,
            reload_pending: AtomicBool::new(false),
            listeners: Vec::new(),
        }
    }

    /// Create with poll interval.
    pub fn with_poll_interval(mut self, secs: u64) -> Self {
        self.poll_interval = Duration::from_secs(secs);
        self
    }

    /// Start watching.
    pub fn start(&mut self) -> Result<(), WatcherError> {
        if self.state == WatcherState::Active {
            return Err(WatcherError::AlreadyWatching);
        }

        // Get initial mtime
        let metadata = std::fs::metadata(&self.config_path)
            .map_err(|e| WatcherError::PathNotFound(self.config_path.clone(), e.to_string()))?;
        self.last_mtime = Some(
            metadata
                .modified()
                .map_err(|e| WatcherError::MetadataError(format!("Failed to get mtime: {}", e)))?,
        );

        self.state = WatcherState::Active;
        Ok(())
    }

    /// Stop watching.
    pub fn stop(&mut self) {
        self.state = WatcherState::Stopped;
    }

    /// Pause watching.
    pub fn pause(&mut self) {
        if self.state == WatcherState::Active {
            self.state = WatcherState::Paused;
        }
    }

    /// Resume watching.
    pub fn resume(&mut self) {
        if self.state == WatcherState::Paused {
            self.state = WatcherState::Active;
        }
    }

    /// Check for changes (poll).
    pub fn check_changes(&mut self) -> Result<Option<ConfigChangeEvent>, WatcherError> {
        if self.state != WatcherState::Active {
            return Ok(None);
        }

        let metadata = match std::fs::metadata(&self.config_path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(WatcherError::PathNotFound(
                    self.config_path.clone(),
                    e.to_string(),
                ));
            }
            Err(e) => return Err(WatcherError::MetadataError(e.to_string())),
        };

        let current_mtime = metadata
            .modified()
            .map_err(|e| WatcherError::MetadataError(format!("Failed to get mtime: {}", e)))?;

        if let Some(last) = self.last_mtime {
            if current_mtime > last {
                self.last_mtime = Some(current_mtime);
                self.reload_pending.store(true, Ordering::SeqCst);

                // Detect what changed
                let change_event = self.detect_changes()?;
                return Ok(Some(change_event));
            }
        }

        Ok(None)
    }

    /// Detect what configuration changed.
    fn detect_changes(&self) -> Result<ConfigChangeEvent, WatcherError> {
        // For simplicity, report a generic "unknown" change
        // In production, this would compare actual config values
        Ok(ConfigChangeEvent::new(ConfigChangeType::Unknown))
    }

    /// Check if reload is pending.
    pub fn is_reload_pending(&self) -> bool {
        self.reload_pending.load(Ordering::SeqCst)
    }

    /// Clear reload pending flag.
    pub fn clear_reload_pending(&mut self) {
        self.reload_pending.store(false, Ordering::SeqCst);
    }

    /// Add a change listener.
    pub fn add_listener(&mut self, listener: Box<dyn ConfigChangeListener>) {
        self.listeners.push(listener);
    }

    /// Notify all listeners.
    pub fn notify_listeners(&self, event: &ConfigChangeEvent) {
        for listener in &self.listeners {
            listener.on_config_change(event);
        }
    }

    /// Get current state.
    pub fn state(&self) -> WatcherState {
        self.state
    }

    /// Get poll interval.
    pub fn poll_interval(&self) -> Duration {
        self.poll_interval
    }
}

/// Watcher errors.
#[derive(Debug, Clone)]
pub enum WatcherError {
    /// Config path not found.
    PathNotFound(PathBuf, String),
    /// Failed to read metadata.
    MetadataError(String),
    /// Already watching.
    AlreadyWatching,
}

impl std::fmt::Display for WatcherError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WatcherError::PathNotFound(path, msg) => {
                write!(f, "Config path not found '{}': {}", path.display(), msg)
            }
            WatcherError::MetadataError(msg) => write!(f, "Metadata error: {}", msg),
            WatcherError::AlreadyWatching => write!(f, "Watcher is already active"),
        }
    }
}

impl std::error::Error for WatcherError {}

/// Provider restart request.
#[derive(Debug, Clone)]
pub struct ProviderRestartRequest {
    /// Provider name.
    pub provider_name: String,
    /// Reason for restart.
    pub reason: String,
    /// Whether to preserve state.
    pub preserve_state: bool,
}

impl ProviderRestartRequest {
    /// Create a new restart request.
    pub fn new(provider_name: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            provider_name: provider_name.into(),
            reason: reason.into(),
            preserve_state: true,
        }
    }

    /// Do not preserve state.
    pub fn no_preserve_state(mut self) -> Self {
        self.preserve_state = false;
        self
    }
}

/// Graceful reload state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ReloadState {
    /// Idle.
    #[default]
    Idle,
    /// Reloading.
    Reloading,
    /// Completed.
    Completed,
    /// Failed with error message.
    Failed(String),
}

/// Graceful reload manager.
#[derive(Debug)]
pub struct ReloadManager {
    /// Current reload state.
    state: ReloadState,
    /// Provider restart requests.
    pending_restarts: Vec<ProviderRestartRequest>,
    /// Tool registry reload needed.
    tool_reload_needed: bool,
}

impl ReloadManager {
    /// Create a new reload manager.
    pub fn new() -> Self {
        Self {
            state: ReloadState::Idle,
            pending_restarts: Vec::new(),
            tool_reload_needed: false,
        }
    }

    /// Begin reload sequence.
    pub fn begin_reload(&mut self) {
        self.state = ReloadState::Reloading;
    }

    /// Add provider restart request.
    pub fn add_provider_restart(&mut self, request: ProviderRestartRequest) {
        self.pending_restarts.push(request);
    }

    /// Mark tool reload as needed.
    pub fn set_tool_reload_needed(&mut self) {
        self.tool_reload_needed = true;
    }

    /// Complete reload successfully.
    pub fn complete(&mut self) {
        self.state = ReloadState::Completed;
        self.pending_restarts.clear();
        self.tool_reload_needed = false;
    }

    /// Mark reload as failed.
    pub fn fail(&mut self, error: String) {
        self.state = ReloadState::Failed(error);
    }

    /// Get current state.
    pub fn state(&self) -> &ReloadState {
        &self.state
    }

    /// Get pending restarts.
    pub fn pending_restarts(&self) -> &[ProviderRestartRequest] {
        &self.pending_restarts
    }

    /// Is tool reload needed.
    pub fn is_tool_reload_needed(&self) -> bool {
        self.tool_reload_needed
    }

    /// Check if reload is in progress.
    pub fn is_reloading(&self) -> bool {
        self.state == ReloadState::Reloading
    }
}

impl Default for ReloadManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hot_reload_config_default() {
        let config = HotReloadConfig::default();
        assert!(config.enabled);
        assert!(config.config_path.is_none());
        assert_eq!(config.poll_interval_secs, 5);
        assert!(config.restart_providers);
        assert!(config.reload_tools);
    }

    #[test]
    fn test_hot_reload_config_builder() {
        let config = HotReloadConfig::default()
            .with_config_path(PathBuf::from("/config.toml"))
            .with_poll_interval(10)
            .no_provider_restart()
            .no_tool_reload();

        assert!(config.config_path.is_some());
        assert_eq!(config.poll_interval_secs, 10);
        assert!(!config.restart_providers);
        assert!(!config.reload_tools);
    }

    #[test]
    fn test_config_change_type_display() {
        assert_eq!(format!("{}", ConfigChangeType::Model), "model");
        assert_eq!(format!("{}", ConfigChangeType::Provider), "provider");
        assert_eq!(format!("{}", ConfigChangeType::Unknown), "unknown");
    }

    #[test]
    fn test_config_change_event_new() {
        let event = ConfigChangeEvent::new(ConfigChangeType::Provider);
        assert_eq!(event.change_type, ConfigChangeType::Provider);
        assert!(event.changed_keys.is_empty());
    }

    #[test]
    fn test_config_change_event_with_keys() {
        let event = ConfigChangeEvent::new(ConfigChangeType::Model)
            .with_keys(vec!["gpt-5.5".to_string(), "claude-sonnet".to_string()]);

        assert_eq!(event.changed_keys.len(), 2);
    }

    #[test]
    fn test_config_change_event_with_key() {
        let event = ConfigChangeEvent::new(ConfigChangeType::McpServer).with_key("mcp-server-1");

        assert_eq!(event.changed_keys, vec!["mcp-server-1"]);
    }

    #[test]
    fn test_config_watcher_new() {
        let watcher = ConfigWatcher::new(PathBuf::from("/config.toml"));
        assert_eq!(watcher.state(), WatcherState::Idle);
    }

    #[test]
    fn test_config_watcher_poll_interval() {
        let watcher = ConfigWatcher::new(PathBuf::from("/config.toml")).with_poll_interval(10);
        assert_eq!(watcher.poll_interval(), Duration::from_secs(10));
    }

    #[test]
    fn test_watcher_error_display() {
        let err =
            WatcherError::PathNotFound(PathBuf::from("/nonexistent"), "not found".to_string());
        assert!(err.to_string().contains("not found"));

        let err2 = WatcherError::AlreadyWatching;
        assert!(err2.to_string().contains("already"));
    }

    #[test]
    fn test_provider_restart_request_new() {
        let request = ProviderRestartRequest::new("anthropic", "Config change");
        assert_eq!(request.provider_name, "anthropic");
        assert_eq!(request.reason, "Config change");
        assert!(request.preserve_state);
    }

    #[test]
    fn test_provider_restart_request_no_preserve() {
        let request = ProviderRestartRequest::new("openai", "Update").no_preserve_state();
        assert!(!request.preserve_state);
    }

    #[test]
    fn test_reload_manager_new() {
        let manager = ReloadManager::new();
        assert_eq!(*manager.state(), ReloadState::Idle);
        assert!(manager.pending_restarts().is_empty());
        assert!(!manager.is_tool_reload_needed());
    }

    #[test]
    fn test_reload_manager_begin_reload() {
        let mut manager = ReloadManager::new();
        manager.begin_reload();
        assert!(manager.is_reloading());
    }

    #[test]
    fn test_reload_manager_add_restart() {
        let mut manager = ReloadManager::new();
        manager.add_provider_restart(ProviderRestartRequest::new("openai", "test"));
        assert_eq!(manager.pending_restarts().len(), 1);
    }

    #[test]
    fn test_reload_manager_tool_reload() {
        let mut manager = ReloadManager::new();
        manager.set_tool_reload_needed();
        assert!(manager.is_tool_reload_needed());
    }

    #[test]
    fn test_reload_manager_complete() {
        let mut manager = ReloadManager::new();
        manager.begin_reload();
        manager.add_provider_restart(ProviderRestartRequest::new("openai", "test"));
        manager.set_tool_reload_needed();

        manager.complete();

        assert_eq!(*manager.state(), ReloadState::Completed);
        assert!(manager.pending_restarts().is_empty());
        assert!(!manager.is_tool_reload_needed());
    }

    #[test]
    fn test_reload_manager_fail() {
        let mut manager = ReloadManager::new();
        manager.begin_reload();
        manager.fail("Config parse error".to_string());

        assert!(matches!(manager.state(), ReloadState::Failed(_)));
    }

    #[test]
    fn test_reload_state_default() {
        assert_eq!(ReloadState::default(), ReloadState::Idle);
    }

    #[test]
    fn test_watcher_state_default() {
        assert_eq!(WatcherState::default(), WatcherState::Idle);
    }
}
