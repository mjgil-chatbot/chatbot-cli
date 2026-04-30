//! Provider handle map persistence.
//!
//! Stores provider-native resume handles in a keyed map so sessions can
//! store handles for multiple providers without field-per-provider growth.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

use crate::error::{Error, Result};

/// A persisted provider handle containing provider-native resume data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderHandle {
    /// The provider identifier (e.g., "anthropic", "openai").
    pub provider: String,
    /// The session/resume handle from the provider.
    pub handle: String,
    /// When this handle was created/first stored.
    pub created_at: chrono::DateTime<chrono::Utc>,
    /// Optional metadata about this handle (provider-specific).
    pub metadata: HashMap<String, String>,
}

/// A map of provider handles keyed by provider identifier.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderHandleMap {
    /// Handles keyed by provider identifier.
    handles: HashMap<String, ProviderHandle>,
}

impl ProviderHandleMap {
    /// Create a new empty handle map.
    pub fn new() -> Self {
        Self {
            handles: HashMap::new(),
        }
    }

    /// Add or update a handle for a provider.
    pub fn set(&mut self, provider: String, handle: String) {
        let entry = ProviderHandle {
            provider: provider.clone(),
            handle,
            created_at: chrono::Utc::now(),
            metadata: HashMap::new(),
        };
        self.handles.insert(provider, entry);
    }

    /// Get a handle for a specific provider.
    pub fn get(&self, provider: &str) -> Option<&ProviderHandle> {
        self.handles.get(provider)
    }

    /// Remove a handle for a specific provider.
    pub fn remove(&mut self, provider: &str) -> Option<ProviderHandle> {
        self.handles.remove(provider)
    }

    /// Check if a handle exists for a provider.
    pub fn has(&self, provider: &str) -> bool {
        self.handles.contains_key(provider)
    }

    /// Get all providers that have handles stored.
    pub fn providers(&self) -> Vec<&str> {
        self.handles.keys().map(|s| s.as_str()).collect()
    }

    /// Number of handles stored.
    pub fn len(&self) -> usize {
        self.handles.len()
    }

    /// Check if the map is empty.
    pub fn is_empty(&self) -> bool {
        self.handles.is_empty()
    }

    /// Iterate over all handles.
    pub fn iter(&self) -> impl Iterator<Item = &ProviderHandle> {
        self.handles.values()
    }
}

/// Repository for provider handle maps.
pub struct ProviderHandleRepository {
    handles_dir: PathBuf,
}

impl ProviderHandleRepository {
    /// Create a new handle repository.
    pub fn new(handles_dir: PathBuf) -> Self {
        Self { handles_dir }
    }

    /// Save a handle map for a session.
    pub fn save(&self, session_id: &str, map: &ProviderHandleMap) -> Result<()> {
        let path = self.handle_path(session_id);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| Error::State(format!("Failed to create handles dir: {}", e)))?;
        }
        let json = serde_json::to_string_pretty(map)
            .map_err(|e| Error::State(format!("Failed to serialize handle map: {}", e)))?;
        std::fs::write(&path, json)
            .map_err(|e| Error::State(format!("Failed to write handle map: {}", e)))?;
        Ok(())
    }

    /// Load a handle map for a session.
    pub fn load(&self, session_id: &str) -> Result<ProviderHandleMap> {
        let path = self.handle_path(session_id);
        if !path.exists() {
            return Ok(ProviderHandleMap::new());
        }
        let content = std::fs::read_to_string(&path)
            .map_err(|e| Error::State(format!("Failed to read handle map: {}", e)))?;
        serde_json::from_str(&content)
            .map_err(|e| Error::State(format!("Failed to parse handle map: {}", e)))
    }

    /// Delete a handle map for a session.
    pub fn delete(&self, session_id: &str) -> Result<()> {
        let path = self.handle_path(session_id);
        if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|e| Error::State(format!("Failed to delete handle map: {}", e)))?;
        }
        Ok(())
    }

    /// Check if a handle map exists for a session.
    pub fn exists(&self, session_id: &str) -> bool {
        self.handle_path(session_id).exists()
    }

    fn handle_path(&self, session_id: &str) -> PathBuf {
        self.handles_dir
            .join("handles")
            .join(format!("{}.json", session_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provider_handle_map_new() {
        let map = ProviderHandleMap::new();
        assert!(map.is_empty());
        assert_eq!(map.len(), 0);
    }

    #[test]
    fn test_provider_handle_map_set_get() {
        let mut map = ProviderHandleMap::new();
        map.set("anthropic".to_string(), "sess_abc123".to_string());

        assert!(map.has("anthropic"));
        assert_eq!(map.get("anthropic").unwrap().handle, "sess_abc123");
        assert_eq!(map.len(), 1);
    }

    #[test]
    fn test_provider_handle_map_remove() {
        let mut map = ProviderHandleMap::new();
        map.set("anthropic".to_string(), "sess_abc123".to_string());

        let removed = map.remove("anthropic").unwrap();
        assert_eq!(removed.handle, "sess_abc123");
        assert!(!map.has("anthropic"));
        assert!(map.is_empty());
    }

    #[test]
    fn test_provider_handle_map_multiple_providers() {
        let mut map = ProviderHandleMap::new();
        map.set("anthropic".to_string(), "sess_anthropic".to_string());
        map.set("openai".to_string(), "sess_openai".to_string());

        assert_eq!(map.len(), 2);
        assert!(map.has("anthropic"));
        assert!(map.has("openai"));

        let providers = map.providers();
        assert!(providers.contains(&"anthropic"));
        assert!(providers.contains(&"openai"));
    }

    #[test]
    fn test_provider_handle_map_update() {
        let mut map = ProviderHandleMap::new();
        map.set("anthropic".to_string(), "sess_v1".to_string());
        map.set("anthropic".to_string(), "sess_v2".to_string());

        assert_eq!(map.len(), 1);
        assert_eq!(map.get("anthropic").unwrap().handle, "sess_v2");
    }

    #[test]
    fn test_provider_handle_map_iter() {
        let mut map = ProviderHandleMap::new();
        map.set("anthropic".to_string(), "sess_1".to_string());
        map.set("openai".to_string(), "sess_2".to_string());

        let handles: Vec<_> = map.iter().collect();
        assert_eq!(handles.len(), 2);
    }

    #[test]
    fn test_provider_handle_repository_save_load() {
        let temp_dir = tempfile::tempdir().unwrap();
        let repo = ProviderHandleRepository::new(temp_dir.path().to_path_buf());

        let mut map = ProviderHandleMap::new();
        map.set("anthropic".to_string(), "sess_abc".to_string());
        map.set("openai".to_string(), "sess_xyz".to_string());

        repo.save("session-1", &map).unwrap();

        let loaded = repo.load("session-1").unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded.get("anthropic").unwrap().handle, "sess_abc");
        assert_eq!(loaded.get("openai").unwrap().handle, "sess_xyz");
    }

    #[test]
    fn test_provider_handle_repository_load_nonexistent() {
        let temp_dir = tempfile::tempdir().unwrap();
        let repo = ProviderHandleRepository::new(temp_dir.path().to_path_buf());

        let map = repo.load("nonexistent").unwrap();
        assert!(map.is_empty());
    }

    #[test]
    fn test_provider_handle_repository_delete() {
        let temp_dir = tempfile::tempdir().unwrap();
        let repo = ProviderHandleRepository::new(temp_dir.path().to_path_buf());

        let mut map = ProviderHandleMap::new();
        map.set("anthropic".to_string(), "sess_abc".to_string());
        repo.save("session-1", &map).unwrap();

        assert!(repo.exists("session-1"));
        repo.delete("session-1").unwrap();
        assert!(!repo.exists("session-1"));
    }

    #[test]
    fn test_provider_handle_repository_delete_nonexistent() {
        let temp_dir = tempfile::tempdir().unwrap();
        let repo = ProviderHandleRepository::new(temp_dir.path().to_path_buf());

        // Deleting non-existent should not error
        repo.delete("nonexistent").unwrap();
    }

    #[test]
    fn test_provider_handle_map_serde() {
        let mut map = ProviderHandleMap::new();
        map.set("anthropic".to_string(), "sess_123".to_string());

        let json = serde_json::to_string(&map).unwrap();
        let loaded: ProviderHandleMap = serde_json::from_str(&json).unwrap();

        assert_eq!(loaded.get("anthropic").unwrap().handle, "sess_123");
    }
}
