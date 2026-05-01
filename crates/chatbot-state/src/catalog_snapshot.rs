//! Provider catalog snapshots for runs and sessions.
//!
//! Stores enough catalog metadata with runs or sessions to explain
//! which provider/model configuration was used when a run was recorded.

use serde::{Deserialize, Serialize};

/// Snapshot of provider catalog metadata at the time a run was recorded.
/// This allows reconstructing the provider configuration even if the
/// catalog has changed since the run was created.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogSnapshot {
    /// Provider identifier used for this run.
    pub provider_id: String,
    /// Provider family (e.g., "claude", "openai").
    pub family: String,
    /// Model that was used.
    pub model: String,
    /// Base URL if non-default (for custom providers).
    pub base_url: Option<String>,
    /// Auth type used (api_key, oauth, etc.).
    pub auth_type: String,
    /// Provider capabilities at time of run.
    pub capabilities: ProviderCapabilities,
    /// When this snapshot was taken.
    pub captured_at: chrono::DateTime<chrono::Utc>,
}

/// Provider capabilities snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderCapabilities {
    /// Whether streaming is supported.
    pub streaming: bool,
    /// Whether tool calls are supported.
    pub tool_calls: bool,
    /// Whether interactive mode is supported.
    pub interactive: bool,
    /// Whether headless mode is supported.
    pub headless: bool,
    /// Whether resume is supported.
    pub resume: bool,
    /// Whether OAuth authentication is supported.
    pub oauth: bool,
    /// Whether structured output is supported.
    pub structured_output: bool,
    /// Whether reasoning/thinking is supported.
    pub reasoning: bool,
    /// Whether image input is supported.
    pub image_input: bool,
    /// Whether web search is supported.
    pub web_search: bool,
}

impl Default for ProviderCapabilities {
    fn default() -> Self {
        Self {
            streaming: true,
            tool_calls: true,
            interactive: true,
            headless: true,
            resume: true,
            oauth: false,
            structured_output: false,
            reasoning: false,
            image_input: false,
            web_search: false,
        }
    }
}

/// Repository for catalog snapshots.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CatalogSnapshotStore {
    /// Snapshot keyed by session_id.
    snapshots: std::collections::HashMap<String, CatalogSnapshot>,
}

impl CatalogSnapshotStore {
    /// Create a new empty snapshot store.
    pub fn new() -> Self {
        Self {
            snapshots: std::collections::HashMap::new(),
        }
    }

    /// Store a snapshot for a session.
    pub fn store(&mut self, session_id: &str, snapshot: CatalogSnapshot) {
        self.snapshots.insert(session_id.to_string(), snapshot);
    }

    /// Get a snapshot for a session.
    pub fn get(&self, session_id: &str) -> Option<&CatalogSnapshot> {
        self.snapshots.get(session_id)
    }

    /// Remove a snapshot for a session.
    pub fn remove(&mut self, session_id: &str) -> Option<CatalogSnapshot> {
        self.snapshots.remove(session_id)
    }

    /// Get the number of stored snapshots.
    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    /// Check if store is empty.
    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }

    /// List all session IDs with snapshots.
    pub fn session_ids(&self) -> Vec<&str> {
        self.snapshots.keys().map(|s| s.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_snapshot(provider_id: &str) -> CatalogSnapshot {
        CatalogSnapshot {
            provider_id: provider_id.to_string(),
            family: "claude".to_string(),
            model: "claude-sonnet-4-20250501".to_string(),
            base_url: None,
            auth_type: "api_key".to_string(),
            capabilities: ProviderCapabilities::default(),
            captured_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn test_catalog_snapshot_store_new() {
        let store = CatalogSnapshotStore::new();
        assert!(store.is_empty());
        assert_eq!(store.len(), 0);
    }

    #[test]
    fn test_catalog_snapshot_store_store_get() {
        let mut store = CatalogSnapshotStore::new();
        store.store("session-1", make_snapshot("anthropic"));

        let snapshot = store.get("session-1").unwrap();
        assert_eq!(snapshot.provider_id, "anthropic");
        assert_eq!(snapshot.model, "claude-sonnet-4-20250501");
    }

    #[test]
    fn test_catalog_snapshot_store_remove() {
        let mut store = CatalogSnapshotStore::new();
        store.store("session-1", make_snapshot("anthropic"));

        let removed = store.remove("session-1").unwrap();
        assert_eq!(removed.provider_id, "anthropic");
        assert!(store.get("session-1").is_none());
    }

    #[test]
    fn test_catalog_snapshot_store_update() {
        let mut store = CatalogSnapshotStore::new();
        store.store("session-1", make_snapshot("anthropic"));
        store.store("session-1", make_snapshot("openai"));

        let snapshot = store.get("session-1").unwrap();
        assert_eq!(snapshot.provider_id, "openai");
    }

    #[test]
    fn test_catalog_snapshot_store_session_ids() {
        let mut store = CatalogSnapshotStore::new();
        store.store("session-1", make_snapshot("anthropic"));
        store.store("session-2", make_snapshot("openai"));

        let ids = store.session_ids();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&"session-1"));
        assert!(ids.contains(&"session-2"));
    }

    #[test]
    fn test_catalog_snapshot_serde() {
        let snapshot = make_snapshot("anthropic");
        let json = serde_json::to_string(&snapshot).unwrap();
        let loaded: CatalogSnapshot = serde_json::from_str(&json).unwrap();

        assert_eq!(loaded.provider_id, "anthropic");
        assert_eq!(loaded.family, "claude");
        assert!(loaded.capabilities.streaming);
    }

    #[test]
    fn test_provider_capabilities_default() {
        let caps = ProviderCapabilities::default();
        assert!(caps.streaming);
        assert!(caps.tool_calls);
        assert!(caps.interactive);
        assert!(caps.headless);
        assert!(caps.resume);
        assert!(!caps.oauth);
    }
}
