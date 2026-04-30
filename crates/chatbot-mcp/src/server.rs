//! MCP Server with resource subscription support.
//!
//! Provides server-side resource registration, change notifications,
//! and subscription lifecycle management for MCP protocol.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A registered resource.
#[derive(Debug, Clone)]
pub struct McpResource {
    /// Resource URI.
    pub uri: String,
    /// Resource name.
    pub name: String,
    /// Resource description.
    pub description: Option<String>,
    /// MIME type.
    pub mime_type: Option<String>,
    /// Annotations.
    pub annotations: Option<ResourceAnnotations>,
}

/// Resource annotations for caching hints.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceAnnotations {
    /// Whether the resource is mutable.
    pub mutable: Option<bool>,
    /// Whether the resource is local.
    pub local: Option<bool>,
    /// Whether the resource supports bulk loading.
    pub bulk: Option<bool>,
}

/// Resource changed notification.
#[derive(Debug, Clone)]
pub struct ResourceChangeEvent {
    /// The URI that changed.
    pub uri: String,
    /// Change type.
    pub change_type: ResourceChangeType,
    /// Timestamp.
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Copy)]
pub enum ResourceChangeType {
    /// Resource was created.
    Created,
    /// Resource was updated.
    Updated,
    /// Resource was deleted.
    Deleted,
}

/// A subscription to resource changes.
#[derive(Debug, Clone)]
pub struct ResourceSubscription {
    /// Subscription ID.
    pub id: String,
    /// The URI pattern being subscribed to (supports wildcards).
    pub uri_pattern: String,
    /// When the subscription expires.
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Whether to include the resource content in notifications.
    pub include_content: bool,
}

impl ResourceSubscription {
    /// Create a new subscription.
    pub fn new(id: String, uri_pattern: String) -> Self {
        Self {
            id,
            uri_pattern,
            expires_at: None,
            include_content: false,
        }
    }

    /// Check if this subscription matches a URI.
    pub fn matches(&self, uri: &str) -> bool {
        if self.uri_pattern == "*" {
            return true;
        }
        if self.uri_pattern.ends_with("*") {
            let prefix = &self.uri_pattern[..self.uri_pattern.len() - 1];
            return uri.starts_with(prefix);
        }
        uri == self.uri_pattern
    }

    /// Check if subscription is expired.
    pub fn is_expired(&self) -> bool {
        if let Some(expires) = self.expires_at {
            return chrono::Utc::now() > expires;
        }
        false
    }

    /// Set expiration.
    pub fn with_expiration(mut self, expires_at: chrono::DateTime<chrono::Utc>) -> Self {
        self.expires_at = Some(expires_at);
        self
    }

    /// Enable content in notifications.
    pub fn with_content(mut self) -> Self {
        self.include_content = true;
        self
    }
}

/// MCP Server for resource subscription management.
pub struct McpServer {
    /// Server name.
    name: String,
    /// Registered resources.
    resources: HashMap<String, McpResource>,
    /// Active subscriptions.
    subscriptions: HashMap<String, ResourceSubscription>,
    /// Resource change listeners.
    #[allow(dead_code)]
    change_listeners: Vec<Box<dyn Fn(ResourceChangeEvent) + Send + Sync>>,
    /// Server capabilities.
    capabilities: ServerCapabilities,
}

impl std::fmt::Debug for McpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpServer")
            .field("name", &self.name)
            .field("resources", &self.resources)
            .field("subscriptions", &self.subscriptions)
            .field("capabilities", &self.capabilities)
            .finish()
    }
}

/// Server capabilities.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ServerCapabilities {
    /// Whether resources are supported.
    pub resources: bool,
    /// Whether resource subscriptions are supported.
    pub resource_subscriptions: bool,
    /// Whether prompts are supported.
    pub prompts: bool,
    /// Whether tools are supported.
    pub tools: bool,
}

impl McpServer {
    /// Create a new MCP server.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            resources: HashMap::new(),
            subscriptions: HashMap::new(),
            change_listeners: Vec::new(),
            capabilities: ServerCapabilities {
                resources: true,
                resource_subscriptions: true,
                prompts: false,
                tools: false,
            },
        }
    }

    /// Get the server name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Get server capabilities.
    pub fn capabilities(&self) -> &ServerCapabilities {
        &self.capabilities
    }

    /// Register a resource.
    pub fn register_resource(&mut self, resource: McpResource) {
        self.resources.insert(resource.uri.clone(), resource);
    }

    /// Unregister a resource.
    pub fn unregister_resource(&mut self, uri: &str) -> Option<McpResource> {
        self.resources.remove(uri)
    }

    /// Get a resource by URI.
    pub fn get_resource(&self, uri: &str) -> Option<&McpResource> {
        self.resources.get(uri)
    }

    /// List all registered resources.
    pub fn list_resources(&self) -> Vec<&McpResource> {
        self.resources.values().collect()
    }

    /// Register a subscription.
    pub fn subscribe(&mut self, subscription: ResourceSubscription) {
        self.subscriptions
            .insert(subscription.id.clone(), subscription);
    }

    /// Unregister a subscription.
    pub fn unsubscribe(&mut self, id: &str) -> Option<ResourceSubscription> {
        self.subscriptions.remove(id)
    }

    /// Get a subscription by ID.
    pub fn get_subscription(&self, id: &str) -> Option<&ResourceSubscription> {
        self.subscriptions.get(id)
    }

    /// List all active subscriptions.
    pub fn list_subscriptions(&self) -> Vec<&ResourceSubscription> {
        self.subscriptions
            .values()
            .filter(|s| !s.is_expired())
            .collect()
    }

    /// Clean up expired subscriptions.
    pub fn cleanup_expired(&mut self) -> Vec<ResourceSubscription> {
        let now = chrono::Utc::now();
        let mut removed = Vec::new();

        let expired: Vec<String> = self
            .subscriptions
            .iter()
            .filter(|(_, s)| {
                if let Some(expires) = s.expires_at {
                    now > expires
                } else {
                    false
                }
            })
            .map(|(id, _)| id.clone())
            .collect();

        for id in expired {
            if let Some(sub) = self.subscriptions.remove(&id) {
                removed.push(sub);
            }
        }

        removed
    }

    /// Add a change listener.
    pub fn on_change<F>(&mut self, listener: F)
    where
        F: Fn(ResourceChangeEvent) + Send + Sync + 'static,
    {
        self.change_listeners.push(Box::new(listener));
    }

    /// Notify listeners of a resource change.
    pub fn notify_change(&self, event: ResourceChangeEvent) {
        for listener in &self.change_listeners {
            listener(event.clone());
        }

        // Notify matching subscriptions
        for subscription in self.subscriptions.values() {
            if subscription.matches(&event.uri) {
                // In a real implementation, this would send a notification
                // via the transport layer
                tracing::debug!(
                    "Resource change notification for subscription {}: {}",
                    subscription.id,
                    event.uri
                );
            }
        }
    }

    /// Emit a resource change event.
    pub fn emit_change(&self, uri: String, change_type: ResourceChangeType) {
        let event = ResourceChangeEvent {
            uri,
            change_type,
            timestamp: chrono::Utc::now(),
        };
        self.notify_change(event);
    }
}

/// Resource subscription manager for handling subscription lifecycle.
#[derive(Debug, Default)]
pub struct SubscriptionManager {
    /// Active subscriptions by ID.
    subscriptions: HashMap<String, ResourceSubscription>,
    /// Subscription counts by URI pattern.
    pattern_counts: HashMap<String, usize>,
}

impl SubscriptionManager {
    /// Create a new subscription manager.
    pub fn new() -> Self {
        Self {
            subscriptions: HashMap::new(),
            pattern_counts: HashMap::new(),
        }
    }

    /// Add a subscription.
    pub fn add(&mut self, subscription: ResourceSubscription) {
        let count = self
            .pattern_counts
            .entry(subscription.uri_pattern.clone())
            .or_insert(0);
        *count += 1;
        self.subscriptions
            .insert(subscription.id.clone(), subscription);
    }

    /// Remove a subscription.
    pub fn remove(&mut self, id: &str) -> Option<ResourceSubscription> {
        if let Some(sub) = self.subscriptions.remove(id) {
            if let Some(count) = self.pattern_counts.get_mut(&sub.uri_pattern) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    self.pattern_counts.remove(&sub.uri_pattern);
                }
            }
            Some(sub)
        } else {
            None
        }
    }

    /// Get subscription count for a pattern.
    pub fn count_for_pattern(&self, pattern: &str) -> usize {
        self.pattern_counts.get(pattern).copied().unwrap_or(0)
    }

    /// Get total subscription count.
    pub fn total_count(&self) -> usize {
        self.subscriptions.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mcp_server_new() {
        let server = McpServer::new("test-server");
        assert_eq!(server.name(), "test-server");
        assert!(server.capabilities().resources);
    }

    #[test]
    fn test_mcp_server_register_resource() {
        let mut server = McpServer::new("test");
        server.register_resource(McpResource {
            uri: "file:///test.txt".to_string(),
            name: "Test File".to_string(),
            description: Some("A test file".to_string()),
            mime_type: Some("text/plain".to_string()),
            annotations: None,
        });

        assert_eq!(server.list_resources().len(), 1);
        assert!(server.get_resource("file:///test.txt").is_some());
    }

    #[test]
    fn test_mcp_server_unregister_resource() {
        let mut server = McpServer::new("test");
        server.register_resource(McpResource {
            uri: "file:///test.txt".to_string(),
            name: "Test".to_string(),
            description: None,
            mime_type: None,
            annotations: None,
        });

        let removed = server.unregister_resource("file:///test.txt");
        assert!(removed.is_some());
        assert!(server.get_resource("file:///test.txt").is_none());
    }

    #[test]
    fn test_resource_subscription_new() {
        let sub = ResourceSubscription::new("sub-1".to_string(), "file:///*".to_string());
        assert_eq!(sub.id, "sub-1");
        assert!(!sub.include_content);
    }

    #[test]
    fn test_resource_subscription_matches() {
        let sub = ResourceSubscription::new("sub-1".to_string(), "file:///projects/*".to_string());
        assert!(sub.matches("file:///projects/myproject/src/main.rs"));
        assert!(!sub.matches("file:///other/path"));
    }

    #[test]
    fn test_resource_subscription_wildcard() {
        let sub = ResourceSubscription::new("sub-1".to_string(), "*".to_string());
        assert!(sub.matches("any://uri/here"));
    }

    #[test]
    fn test_resource_subscription_expiration() {
        let sub = ResourceSubscription::new("sub-1".to_string(), "*".to_string())
            .with_expiration(chrono::Utc::now() - chrono::Duration::hours(1));
        assert!(sub.is_expired());

        let sub2 = ResourceSubscription::new("sub-2".to_string(), "*".to_string())
            .with_expiration(chrono::Utc::now() + chrono::Duration::hours(1));
        assert!(!sub2.is_expired());
    }

    #[test]
    fn test_mcp_server_subscribe() {
        let mut server = McpServer::new("test");
        server.subscribe(ResourceSubscription::new(
            "sub-1".to_string(),
            "file:///*".to_string(),
        ));

        assert_eq!(server.list_subscriptions().len(), 1);
        assert!(server.get_subscription("sub-1").is_some());
    }

    #[test]
    fn test_mcp_server_unsubscribe() {
        let mut server = McpServer::new("test");
        server.subscribe(ResourceSubscription::new(
            "sub-1".to_string(),
            "*".to_string(),
        ));

        let removed = server.unsubscribe("sub-1");
        assert!(removed.is_some());
        assert!(server.get_subscription("sub-1").is_none());
    }

    #[test]
    fn test_mcp_server_cleanup_expired() {
        let mut server = McpServer::new("test");
        server.subscribe(
            ResourceSubscription::new("sub-1".to_string(), "*".to_string())
                .with_expiration(chrono::Utc::now() - chrono::Duration::hours(1)),
        );
        server.subscribe(ResourceSubscription::new(
            "sub-2".to_string(),
            "*".to_string(),
        ));

        let removed = server.cleanup_expired();
        assert_eq!(removed.len(), 1);
        assert_eq!(server.list_subscriptions().len(), 1);
    }

    #[test]
    fn test_mcp_server_emit_change() {
        let server = McpServer::new("test");
        // Just verify it doesn't panic
        server.emit_change("file:///test.txt".to_string(), ResourceChangeType::Updated);
    }

    #[test]
    fn test_subscription_manager_new() {
        let manager = SubscriptionManager::new();
        assert_eq!(manager.total_count(), 0);
    }

    #[test]
    fn test_subscription_manager_add_remove() {
        let mut manager = SubscriptionManager::new();
        manager.add(ResourceSubscription::new(
            "sub-1".to_string(),
            "file:///*".to_string(),
        ));
        manager.add(ResourceSubscription::new(
            "sub-2".to_string(),
            "file:///*".to_string(),
        ));

        assert_eq!(manager.total_count(), 2);
        assert_eq!(manager.count_for_pattern("file:///*"), 2);

        manager.remove("sub-1");
        assert_eq!(manager.total_count(), 1);
        assert_eq!(manager.count_for_pattern("file:///*"), 1);
    }

    #[test]
    fn test_subscription_manager_pattern_counts() {
        let mut manager = SubscriptionManager::new();
        manager.add(ResourceSubscription::new(
            "sub-1".to_string(),
            "file:///*".to_string(),
        ));
        manager.add(ResourceSubscription::new(
            "sub-2".to_string(),
            "https://*".to_string(),
        ));

        assert_eq!(manager.count_for_pattern("file:///*"), 1);
        assert_eq!(manager.count_for_pattern("https://*"), 1);
        assert_eq!(manager.count_for_pattern("other://*"), 0);
    }

    #[test]
    fn test_resource_annotations() {
        let annotations = ResourceAnnotations {
            mutable: Some(true),
            local: Some(true),
            bulk: Some(false),
        };

        let json = serde_json::to_string(&annotations).unwrap();
        let parsed: ResourceAnnotations = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.mutable, Some(true));
    }
}
