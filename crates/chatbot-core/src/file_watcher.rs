//! File watcher tool for filesystem event subscription.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Filesystem event types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FsEventType {
    /// File was created.
    Created,
    /// File was modified.
    Modified,
    /// File was deleted.
    Deleted,
    /// File was renamed.
    Renamed,
}

/// A filesystem event.
#[derive(Debug, Clone)]
pub struct FsEvent {
    /// Event type.
    pub event_type: FsEventType,
    /// File path.
    pub path: PathBuf,
    /// Timestamp.
    pub timestamp: chrono::DateTime<chrono::Utc>,
    /// Additional metadata.
    pub metadata: HashMap<String, String>,
}

impl FsEvent {
    /// Create a new filesystem event.
    pub fn new(event_type: FsEventType, path: PathBuf) -> Self {
        Self {
            event_type,
            path,
            timestamp: chrono::Utc::now(),
            metadata: HashMap::new(),
        }
    }

    /// Add metadata to the event.
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }
}

/// Watch filter configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchFilter {
    /// Paths to watch (glob patterns).
    pub paths: Vec<PathBuf>,
    /// File extensions to watch.
    pub extensions: Vec<String>,
    /// Whether to watch recursively.
    pub recursive: bool,
    /// Whether to include hidden files.
    pub include_hidden: bool,
}

impl Default for WatchFilter {
    fn default() -> Self {
        Self {
            paths: Vec::new(),
            extensions: Vec::new(),
            recursive: true,
            include_hidden: false,
        }
    }
}

impl WatchFilter {
    /// Create a new watch filter.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a path to watch.
    pub fn add_path(mut self, path: PathBuf) -> Self {
        self.paths.push(path);
        self
    }

    /// Add an extension filter.
    pub fn add_extension(mut self, ext: impl Into<String>) -> Self {
        self.extensions.push(ext.into());
        self
    }

    /// Enable recursive watching.
    pub fn recursive(mut self, recursive: bool) -> Self {
        self.recursive = recursive;
        self
    }

    /// Include hidden files.
    pub fn include_hidden(mut self, include: bool) -> Self {
        self.include_hidden = include;
        self
    }

    /// Check if a path matches the filter.
    pub fn matches(&self, path: &std::path::Path) -> bool {
        // Check hidden files
        if !self.include_hidden {
            if let Some(name) = path.file_name() {
                if name.to_string_lossy().starts_with('.') {
                    return false;
                }
            }
        }

        // Check extension
        if !self.extensions.is_empty() {
            if let Some(ext) = path.extension() {
                let ext_str = ext.to_string_lossy().to_string();
                if !self.extensions.contains(&ext_str) {
                    return false;
                }
            } else {
                return false;
            }
        }

        true
    }
}

/// Watcher status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatcherStatus {
    /// Watcher is active.
    Active,
    /// Watcher is paused.
    Paused,
    /// Watcher is stopped.
    Stopped,
}

/// File watcher for monitoring filesystem changes.
pub struct FileWatcher {
    /// Watch identifier.
    pub id: String,
    /// Watch filter.
    pub filter: WatchFilter,
    /// Watched paths.
    pub watched_paths: Vec<PathBuf>,
    /// Status.
    pub status: WatcherStatus,
    /// Callback for events.
    event_callback: Option<Box<dyn Fn(Vec<FsEvent>) + Send + Sync>>,
}

impl FileWatcher {
    /// Create a new file watcher.
    pub fn new(id: String, filter: WatchFilter) -> Self {
        Self {
            id,
            filter,
            watched_paths: Vec::new(),
            status: WatcherStatus::Active,
            event_callback: None,
        }
    }

    /// Add a watched path.
    pub fn add_watched_path(&mut self, path: PathBuf) {
        self.watched_paths.push(path);
    }

    /// Set the event callback.
    pub fn on_events<F>(&mut self, callback: F)
    where
        F: Fn(Vec<FsEvent>) + Send + Sync + 'static,
    {
        self.event_callback = Some(Box::new(callback));
    }

    /// Emit events to the callback.
    pub fn emit_events(&self, events: Vec<FsEvent>) {
        if let Some(ref callback) = self.event_callback {
            callback(events);
        }
    }

    /// Pause the watcher.
    pub fn pause(&mut self) {
        self.status = WatcherStatus::Paused;
    }

    /// Resume the watcher.
    pub fn resume(&mut self) {
        self.status = WatcherStatus::Active;
    }

    /// Stop the watcher.
    pub fn stop(&mut self) {
        self.status = WatcherStatus::Stopped;
        self.watched_paths.clear();
    }

    /// Check if watcher is active.
    pub fn is_active(&self) -> bool {
        self.status == WatcherStatus::Active
    }
}

/// Watch manager for handling multiple file watchers.
pub struct WatchManager {
    /// Active watchers.
    watchers: HashMap<String, FileWatcher>,
    /// Global filter.
    global_filter: WatchFilter,
}

impl WatchManager {
    /// Create a new watch manager.
    pub fn new() -> Self {
        Self {
            watchers: HashMap::new(),
            global_filter: WatchFilter::default(),
        }
    }

    /// Create a new watcher with the given filter.
    pub fn create_watcher(&mut self, id: String, filter: WatchFilter) -> &mut FileWatcher {
        let id_for_insert = id.clone();
        let watcher = FileWatcher::new(id.clone(), filter);
        self.watchers.insert(id_for_insert, watcher);
        let id_for_return = id.clone();
        self.watchers.get_mut(&id_for_return).unwrap()
    }

    /// Get a watcher by ID.
    pub fn get_watcher(&self, id: &str) -> Option<&FileWatcher> {
        self.watchers.get(id)
    }

    /// Remove a watcher.
    pub fn remove_watcher(&mut self, id: &str) -> Option<FileWatcher> {
        self.watchers.remove(id)
    }

    /// Pause a watcher.
    pub fn pause_watcher(&mut self, id: &str) -> bool {
        if let Some(watcher) = self.watchers.get_mut(id) {
            watcher.pause();
            true
        } else {
            false
        }
    }

    /// Resume a watcher.
    pub fn resume_watcher(&mut self, id: &str) -> bool {
        if let Some(watcher) = self.watchers.get_mut(id) {
            watcher.resume();
            true
        } else {
            false
        }
    }

    /// Stop a watcher.
    pub fn stop_watcher(&mut self, id: &str) -> bool {
        if let Some(watcher) = self.watchers.get_mut(id) {
            watcher.stop();
            true
        } else {
            false
        }
    }

    /// List all active watcher IDs.
    pub fn active_watchers(&self) -> Vec<String> {
        self.watchers
            .iter()
            .filter(|(_, w)| w.is_active())
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Set the global filter.
    pub fn set_global_filter(&mut self, filter: WatchFilter) {
        self.global_filter = filter;
    }

    /// Get event count across all watchers.
    pub fn total_events(&self) -> usize {
        self.watchers.values().map(|w| w.watched_paths.len()).sum()
    }
}

impl Default for WatchManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fs_event_new() {
        let event = FsEvent::new(FsEventType::Created, PathBuf::from("/tmp/test.txt"));
        assert_eq!(event.event_type, FsEventType::Created);
        assert!(event.path.ends_with("test.txt"));
    }

    #[test]
    fn test_fs_event_with_metadata() {
        let event = FsEvent::new(FsEventType::Modified, PathBuf::from("test.rs"))
            .with_metadata("size", "1024")
            .with_metadata("user", "developer");
        assert_eq!(event.metadata.get("size"), Some(&"1024".to_string()));
        assert_eq!(event.metadata.get("user"), Some(&"developer".to_string()));
    }

    #[test]
    fn test_watch_filter_default() {
        let filter = WatchFilter::default();
        assert!(filter.paths.is_empty());
        assert!(filter.extensions.is_empty());
        assert!(filter.recursive);
        assert!(!filter.include_hidden);
    }

    #[test]
    fn test_watch_filter_builder() {
        let filter = WatchFilter::new()
            .add_path(PathBuf::from("/src"))
            .add_extension("rs")
            .add_extension("toml")
            .recursive(true)
            .include_hidden(false);

        assert_eq!(filter.paths.len(), 1);
        assert_eq!(filter.extensions.len(), 2);
        assert!(filter.recursive);
    }

    #[test]
    fn test_watch_filter_matches() {
        let filter = WatchFilter::new().add_extension("rs").include_hidden(false);

        assert!(filter.matches(&PathBuf::from("test.rs")));
        assert!(!filter.matches(&PathBuf::from("test.txt")));
    }

    #[test]
    fn test_watch_filter_hidden() {
        let filter = WatchFilter::new().include_hidden(false);

        assert!(!filter.matches(&PathBuf::from(".hidden")));
        assert!(filter.matches(&PathBuf::from("visible.rs")));
    }

    #[test]
    fn test_file_watcher_new() {
        let filter = WatchFilter::new().add_extension("rs");
        let watcher = FileWatcher::new("watch-1".to_string(), filter);
        assert_eq!(watcher.id, "watch-1");
        assert!(watcher.is_active());
    }

    #[test]
    fn test_file_watcher_pause_resume() {
        let filter = WatchFilter::default();
        let mut watcher = FileWatcher::new("watch-1".to_string(), filter);

        watcher.pause();
        assert_eq!(watcher.status, WatcherStatus::Paused);
        assert!(!watcher.is_active());

        watcher.resume();
        assert_eq!(watcher.status, WatcherStatus::Active);
        assert!(watcher.is_active());
    }

    #[test]
    fn test_file_watcher_stop() {
        let filter = WatchFilter::default();
        let mut watcher = FileWatcher::new("watch-1".to_string(), filter);
        watcher.add_watched_path(PathBuf::from("/tmp"));

        watcher.stop();
        assert_eq!(watcher.status, WatcherStatus::Stopped);
        assert!(watcher.watched_paths.is_empty());
    }

    #[test]
    fn test_watch_manager_new() {
        let manager = WatchManager::new();
        assert!(manager.active_watchers().is_empty());
    }

    #[test]
    fn test_watch_manager_create_watcher() {
        let mut manager = WatchManager::new();
        let filter = WatchFilter::new().add_extension("rs");
        manager.create_watcher("w1".to_string(), filter);

        assert!(manager.get_watcher("w1").is_some());
        assert_eq!(manager.active_watchers(), vec!["w1"]);
    }

    #[test]
    fn test_watch_manager_remove_watcher() {
        let mut manager = WatchManager::new();
        let filter = WatchFilter::default();
        manager.create_watcher("w1".to_string(), filter);

        let removed = manager.remove_watcher("w1");
        assert!(removed.is_some());
        assert!(manager.get_watcher("w1").is_none());
    }

    #[test]
    fn test_watch_manager_pause_resume() {
        let mut manager = WatchManager::new();
        let filter = WatchFilter::default();
        manager.create_watcher("w1".to_string(), filter);

        assert!(manager.pause_watcher("w1"));
        assert!(!manager.get_watcher("w1").unwrap().is_active());

        assert!(manager.resume_watcher("w1"));
        assert!(manager.get_watcher("w1").unwrap().is_active());

        assert!(!manager.pause_watcher("nonexistent"));
    }

    #[test]
    fn test_watch_manager_stop_watcher() {
        let mut manager = WatchManager::new();
        let filter = WatchFilter::default();
        let watcher = manager.create_watcher("w1".to_string(), filter);
        watcher.add_watched_path(PathBuf::from("/tmp"));

        manager.stop_watcher("w1");
        assert_eq!(manager.active_watchers().len(), 0);
    }
}
