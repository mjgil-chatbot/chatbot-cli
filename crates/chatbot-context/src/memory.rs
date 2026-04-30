use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub key: String,
    pub value: String,
    pub created_at: u64,
    pub approved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryStore {
    pub entries: HashMap<String, MemoryEntry>,
    #[serde(skip)]
    storage_path: Option<PathBuf>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            storage_path: None,
        }
    }

    pub fn load_from_path(path: &PathBuf) -> Result<Self, MemoryError> {
        if !path.exists() {
            return Ok(Self::new());
        }
        let content =
            std::fs::read_to_string(path).map_err(|e| MemoryError::IoError(e.to_string()))?;
        let mut store: MemoryStore =
            serde_json::from_str(&content).map_err(|e| MemoryError::ParseError(e.to_string()))?;
        store.storage_path = Some(path.clone());
        Ok(store)
    }

    pub fn save(&self) -> Result<(), MemoryError> {
        if let Some(path) = &self.storage_path {
            self.save_to_path(path)
        } else {
            Err(MemoryError::NoStoragePath)
        }
    }

    pub fn save_to_path(&self, path: &PathBuf) -> Result<(), MemoryError> {
        let content = serde_json::to_string_pretty(self)
            .map_err(|e| MemoryError::SerializeError(e.to_string()))?;

        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| MemoryError::IoError(e.to_string()))?;
        }

        std::fs::write(path, content).map_err(|e| MemoryError::IoError(e.to_string()))?;
        Ok(())
    }

    pub fn export(&self) -> String {
        let approved_entries: Vec<&MemoryEntry> =
            self.entries.values().filter(|e| e.approved).collect();

        let export_data: Vec<_> = approved_entries
            .iter()
            .map(|e| {
                serde_json::json!({
                    "key": e.key,
                    "value": e.value,
                    "created_at": e.created_at,
                })
            })
            .collect();

        serde_json::to_string_pretty(&export_data).unwrap_or_else(|_| "[]".to_string())
    }

    pub fn insert(&mut self, key: String, value: String, approved: bool) {
        let entry = MemoryEntry {
            key: key.clone(),
            value,
            created_at: current_time(),
            approved,
        };
        self.entries.insert(key, entry);
    }

    pub fn get(&self, key: &str) -> Option<&MemoryEntry> {
        self.entries.get(key)
    }

    pub fn delete(&mut self, key: &str) -> bool {
        self.entries.remove(key).is_some()
    }

    pub fn list(&self) -> Vec<&MemoryEntry> {
        self.entries.values().collect()
    }

    pub fn approve(&mut self, key: &str) -> bool {
        if let Some(entry) = self.entries.get_mut(key) {
            if !entry.approved {
                entry.approved = true;
                return true;
            }
        }
        false
    }

    pub fn is_secret(&self, value: &str) -> bool {
        let secret_patterns = [
            "password",
            "secret",
            "token",
            "api_key",
            "apikey",
            "aws_access",
            "github_token",
            "private_key",
            "auth",
        ];
        let value_lower = value.to_lowercase();
        secret_patterns.iter().any(|p| value_lower.contains(p))
    }

    pub fn try_insert(&mut self, key: String, value: String) -> Result<(), MemoryError> {
        // Reject secrets
        if self.is_secret(&value) {
            return Err(MemoryError::SecretRejected(key));
        }

        // Check if already exists and not approved
        if let Some(existing) = self.entries.get(&key) {
            if !existing.approved {
                return Err(MemoryError::NotApproved(key));
            }
        }

        // Require approval for new entries
        self.insert(key.clone(), value, false);
        Err(MemoryError::RequiresApproval(key))
    }
}

impl Default for MemoryStore {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("Secret rejected for key: {0}")]
    SecretRejected(String),

    #[error("Memory entry requires approval: {0}")]
    RequiresApproval(String),

    #[error("Memory entry is not approved: {0}")]
    NotApproved(String),

    #[error("IO error: {0}")]
    IoError(String),

    #[error("Parse error: {0}")]
    ParseError(String),

    #[error("Serialization error: {0}")]
    SerializeError(String),

    #[error("No storage path configured")]
    NoStoragePath,
}

// Thread-safe wrapper for runtime use
pub struct SharedMemoryStore {
    store: RwLock<MemoryStore>,
}

impl SharedMemoryStore {
    pub fn new() -> Self {
        Self {
            store: RwLock::new(MemoryStore::new()),
        }
    }

    pub fn get(&self, key: &str) -> Option<MemoryEntry> {
        self.store.read().unwrap().get(key).cloned()
    }

    pub fn insert(&self, key: String, value: String, approved: bool) {
        self.store.write().unwrap().insert(key, value, approved);
    }

    pub fn approve(&self, key: &str) -> bool {
        self.store.write().unwrap().approve(key)
    }

    pub fn list(&self) -> Vec<MemoryEntry> {
        self.store
            .read()
            .unwrap()
            .list()
            .into_iter()
            .cloned()
            .collect()
    }

    pub fn delete(&self, key: &str) -> bool {
        self.store.write().unwrap().delete(key)
    }
}

impl Default for SharedMemoryStore {
    fn default() -> Self {
        Self::new()
    }
}

fn current_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_memory_store_new() {
        let store = MemoryStore::new();
        assert!(store.entries.is_empty());
    }

    #[test]
    fn test_insert_and_get() {
        let mut store = MemoryStore::new();
        store.insert("key1".to_string(), "value1".to_string(), true);

        let entry = store.get("key1").unwrap();
        assert_eq!(entry.value, "value1");
        assert!(entry.approved);
    }

    #[test]
    fn test_delete() {
        let mut store = MemoryStore::new();
        store.insert("key1".to_string(), "value1".to_string(), true);

        assert!(store.delete("key1"));
        assert!(store.get("key1").is_none());
    }

    #[test]
    fn test_delete_nonexistent() {
        let mut store = MemoryStore::new();
        assert!(!store.delete("nonexistent"));
    }

    #[test]
    fn test_list() {
        let mut store = MemoryStore::new();
        store.insert("key1".to_string(), "value1".to_string(), true);
        store.insert("key2".to_string(), "value2".to_string(), true);

        let entries = store.list();
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn test_approve() {
        let mut store = MemoryStore::new();
        store.insert("key1".to_string(), "value1".to_string(), false);

        assert!(!store.get("key1").unwrap().approved);
        store.approve("key1");
        assert!(store.get("key1").unwrap().approved);
    }

    #[test]
    fn test_is_secret() {
        let store = MemoryStore::new();
        assert!(store.is_secret("my_api_key123"));
        assert!(store.is_secret("password=secret"));
        assert!(store.is_secret("GITHUB_TOKEN=abc"));
        assert!(!store.is_secret("regular text"));
        assert!(!store.is_secret("filename"));
    }

    #[test]
    fn test_try_insert_rejects_secret() {
        let mut store = MemoryStore::new();
        let result = store.try_insert("key".to_string(), "api_key=secret".to_string());
        assert!(matches!(result, Err(MemoryError::SecretRejected(_))));
    }

    #[test]
    fn test_try_insert_requires_approval() {
        let mut store = MemoryStore::new();
        let result = store.try_insert("key".to_string(), "regular value".to_string());
        assert!(matches!(result, Err(MemoryError::RequiresApproval(_))));
    }

    #[test]
    fn test_shared_memory_store() {
        let store = SharedMemoryStore::new();
        store.insert("key".to_string(), "value".to_string(), true);

        let entry = store.get("key").unwrap();
        assert_eq!(entry.value, "value");
    }

    #[test]
    fn test_shared_memory_store_approve() {
        let store = SharedMemoryStore::new();
        store.insert("key".to_string(), "value".to_string(), false);
        store.approve("key");

        let entry = store.get("key").unwrap();
        assert!(entry.approved);
    }

    #[test]
    fn test_save_and_load() {
        let temp = tempfile::TempDir::new().unwrap();
        let path = temp.path().join("memory.json");

        let mut store = MemoryStore::new();
        store.insert("key1".to_string(), "value1".to_string(), true);
        store.insert("key2".to_string(), "value2".to_string(), false);

        store.save_to_path(&path).unwrap();

        let loaded = MemoryStore::load_from_path(&path).unwrap();
        assert_eq!(loaded.entries.len(), 2);
        assert_eq!(loaded.get("key1").unwrap().value, "value1");
        assert!(!loaded.get("key2").unwrap().approved);
    }

    #[test]
    fn test_load_nonexistent() {
        let temp = tempfile::TempDir::new().unwrap();
        let path = temp.path().join("nonexistent.json");
        let store = MemoryStore::load_from_path(&path).unwrap();
        assert!(store.entries.is_empty());
    }

    #[test]
    fn test_export() {
        let mut store = MemoryStore::new();
        store.insert("key1".to_string(), "value1".to_string(), true);
        store.insert("key2".to_string(), "value2".to_string(), false); // not approved

        let exported = store.export();
        let parsed: Vec<serde_json::Value> = serde_json::from_str(&exported).unwrap();
        assert_eq!(parsed.len(), 1); // only approved entry
        assert_eq!(parsed[0]["key"], "key1");
    }

    #[test]
    fn test_save_no_path_error() {
        let store = MemoryStore::new();
        let result = store.save();
        assert!(matches!(result, Err(MemoryError::NoStoragePath)));
    }

    #[test]
    fn test_export_format() {
        let mut store = MemoryStore::new();
        store.insert(
            "project_name".to_string(),
            "my-awesome-project".to_string(),
            true,
        );
        store.insert("task_id".to_string(), "12345".to_string(), true);

        let exported = store.export();
        assert!(exported.contains("project_name"));
        assert!(exported.contains("my-awesome-project"));
    }
}
