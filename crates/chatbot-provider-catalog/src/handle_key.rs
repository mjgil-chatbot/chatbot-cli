//! Session handle key mapping for provider resume handles.
//!
//! Defines stable key strings used to store each provider's resume handle
//! inside the session map, replacing legacy field-per-provider naming.

use std::collections::HashMap;

/// Stable key prefix for provider handle storage.
pub const HANDLE_KEY_PREFIX: &str = "provider_handle.";

/// Handle key manager for mapping provider IDs to stable storage keys.
pub struct HandleKeyMap {
    /// Map from provider ID to handle key.
    keys: HashMap<String, String>,
}

impl HandleKeyMap {
    /// Create a new handle key map with default provider keys.
    pub fn new() -> Self {
        Self {
            keys: default_handle_keys(),
        }
    }

    /// Get the stable key for a provider's resume handle.
    pub fn key_for(&self, provider_id: &str) -> Option<&str> {
        self.keys.get(provider_id).map(|s| s.as_str())
    }

    /// Check if a key belongs to a provider handle.
    pub fn is_provider_handle_key(&self, key: &str) -> bool {
        key.starts_with(HANDLE_KEY_PREFIX)
    }

    /// Parse a provider handle key back to provider ID.
    pub fn provider_from_key<'a>(&self, key: &'a str) -> Option<&'a str> {
        if key.starts_with(HANDLE_KEY_PREFIX) {
            Some(key.strip_prefix(HANDLE_KEY_PREFIX)?)
        } else {
            None
        }
    }

    /// List all registered provider handle keys.
    pub fn all_keys(&self) -> Vec<&str> {
        self.keys.values().map(|s| s.as_str()).collect()
    }

    /// Register a custom handle key for a provider.
    pub fn register(&mut self, provider_id: &str, key: &str) {
        self.keys.insert(provider_id.to_string(), key.to_string());
    }
}

impl Default for HandleKeyMap {
    fn default() -> Self {
        Self::new()
    }
}

/// Get the default handle key map.
fn default_handle_keys() -> HashMap<String, String> {
    let mut keys = HashMap::new();

    // Claude family
    keys.insert(
        "anthropic".to_string(),
        format!("{}anthropic", HANDLE_KEY_PREFIX),
    );
    keys.insert(
        "minimax".to_string(),
        format!("{}minimax", HANDLE_KEY_PREFIX),
    );
    keys.insert("zhipu".to_string(), format!("{}zhipu", HANDLE_KEY_PREFIX));

    // OpenAI family
    keys.insert("openai".to_string(), format!("{}openai", HANDLE_KEY_PREFIX));
    keys.insert(
        "openrouter".to_string(),
        format!("{}openrouter", HANDLE_KEY_PREFIX),
    );
    keys.insert(
        "pioneer".to_string(),
        format!("{}pioneer", HANDLE_KEY_PREFIX),
    );
    keys.insert("packet".to_string(), format!("{}packet", HANDLE_KEY_PREFIX));

    // Gemini family
    keys.insert("google".to_string(), format!("{}google", HANDLE_KEY_PREFIX));

    // Codex family
    keys.insert("codex".to_string(), format!("{}codex", HANDLE_KEY_PREFIX));

    // Nvidia family
    keys.insert("nvidia".to_string(), format!("{}nvidia", HANDLE_KEY_PREFIX));

    // Qwen (OpenAI-compatible)
    keys.insert("qwen".to_string(), format!("{}qwen", HANDLE_KEY_PREFIX));

    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_handle_key_map_new() {
        let map = HandleKeyMap::new();
        assert!(!map.all_keys().is_empty());
    }

    #[test]
    fn test_packet_handle_key() {
        let map = HandleKeyMap::new();
        assert_eq!(map.key_for("packet"), Some("provider_handle.packet"));
        assert_eq!(
            map.provider_from_key("provider_handle.packet"),
            Some("packet")
        );
    }

    #[test]
    fn test_pioneer_handle_key() {
        let map = HandleKeyMap::new();
        assert_eq!(map.key_for("pioneer"), Some("provider_handle.pioneer"));
        assert_eq!(
            map.provider_from_key("provider_handle.pioneer"),
            Some("pioneer")
        );
    }

    #[test]
    fn test_handle_key_map_key_for() {
        let map = HandleKeyMap::new();
        let key = map.key_for("anthropic");
        assert!(key.is_some());
        assert_eq!(key.unwrap(), "provider_handle.anthropic");
    }

    #[test]
    fn test_handle_key_map_key_for_unknown() {
        let map = HandleKeyMap::new();
        let key = map.key_for("unknown_provider_xyz");
        assert!(key.is_none());
    }

    #[test]
    fn test_handle_key_prefix() {
        assert_eq!(HANDLE_KEY_PREFIX, "provider_handle.");
    }

    #[test]
    fn test_is_provider_handle_key() {
        let map = HandleKeyMap::new();
        assert!(map.is_provider_handle_key("provider_handle.anthropic"));
        assert!(map.is_provider_handle_key("provider_handle.openai"));
        assert!(!map.is_provider_handle_key("session_data"));
        assert!(!map.is_provider_handle_key("other_key.anthropic"));
    }

    #[test]
    fn test_provider_from_key() {
        let map = HandleKeyMap::new();
        assert_eq!(
            map.provider_from_key("provider_handle.anthropic"),
            Some("anthropic")
        );
        assert_eq!(
            map.provider_from_key("provider_handle.openai"),
            Some("openai")
        );
        assert_eq!(map.provider_from_key("session_data"), None);
    }

    #[test]
    fn test_register_custom_key() {
        let mut map = HandleKeyMap::new();
        map.register("custom_provider", "provider_handle.custom");
        assert_eq!(
            map.key_for("custom_provider"),
            Some("provider_handle.custom")
        );
    }

    #[test]
    fn test_all_keys_coverage() {
        let map = HandleKeyMap::new();
        let providers = vec![
            "anthropic",
            "openai",
            "openrouter",
            "google",
            "minimax",
            "zhipu",
            "codex",
            "qwen",
            "nvidia",
        ];
        for provider in providers {
            let key = map.key_for(provider);
            assert!(
                key.is_some(),
                "provider {} should have a handle key",
                provider
            );
        }
    }

    #[test]
    fn test_key_uniqueness() {
        let map = HandleKeyMap::new();
        let keys = map.all_keys();
        let mut unique_keys: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for key in &keys {
            assert!(unique_keys.insert(key), "key {} should be unique", key);
        }
    }

    #[test]
    fn test_round_trip_key_provider() {
        let map = HandleKeyMap::new();
        for provider in ["anthropic", "openai", "google"] {
            let key = map.key_for(provider).unwrap();
            let recovered = map.provider_from_key(key);
            assert_eq!(
                recovered,
                Some(provider),
                "round-trip should preserve provider"
            );
        }
    }
}
