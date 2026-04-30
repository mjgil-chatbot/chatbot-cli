//! Event bus for runtime events.
//!
//! Provides event fanout for runtime events including provider responses,
//! tool invocations, and policy decisions. Supports closure-based listeners
//! and interior mutability for shared Arc access.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

/// Event types.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EventType {
    ProviderRequest,
    ProviderResponse,
    ToolInvocation,
    ToolResult,
    PolicyDecision,
    SessionStart,
    SessionEnd,
    Error,
}

/// Runtime event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    /// Event type.
    pub event_type: EventType,
    /// Provider ID (if applicable).
    pub provider_id: Option<String>,
    /// Session ID (if applicable).
    pub session_id: Option<String>,
    /// Event data (JSON).
    pub data: serde_json::Value,
    /// Timestamp.
    pub timestamp: DateTime<Utc>,
}

/// Event listener trait.
pub trait EventListener: Send + Sync {
    /// Handle an event.
    fn on_event(&self, event: &Event);
}

/// A closure-based event listener.
pub struct ClosureListener {
    handler: Arc<dyn Fn(&Event) + Send + Sync>,
}

impl ClosureListener {
    /// Create a new closure listener from an Fn closure.
    pub fn new<F>(handler: F) -> Self
    where
        F: Fn(&Event) + Send + Sync + 'static,
    {
        Self {
            handler: Arc::new(handler),
        }
    }
}

impl EventListener for ClosureListener {
    fn on_event(&self, event: &Event) {
        (self.handler)(event)
    }
}

/// Event bus for publishing and subscribing to events.
///
/// Uses interior mutability so it can be shared via `Arc` without requiring
/// exclusive access.
pub struct EventBus {
    listeners: Mutex<Vec<Box<dyn EventListener>>>,
}

impl EventBus {
    /// Create a new event bus.
    pub fn new() -> Self {
        Self {
            listeners: Mutex::new(Vec::new()),
        }
    }

    /// Subscribe a listener.
    pub fn subscribe(&self, listener: Box<dyn EventListener>) {
        self.listeners.lock().unwrap().push(listener);
    }

    /// Subscribe a closure-based listener.
    pub fn on_event<F>(&self, handler: F)
    where
        F: Fn(&Event) + Send + Sync + 'static,
    {
        self.subscribe(Box::new(ClosureListener::new(handler)));
    }

    /// Publish an event to all listeners.
    pub fn publish(&self, event: Event) {
        for listener in self.listeners.lock().unwrap().iter() {
            listener.on_event(&event);
        }
    }

    /// Create a builder for an event.
    pub fn event(&self, event_type: EventType) -> EventBuilder {
        EventBuilder::new(event_type)
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

unsafe impl Send for EventBus {}
unsafe impl Sync for EventBus {}

/// Builder for events.
pub struct EventBuilder {
    event_type: EventType,
    provider_id: Option<String>,
    session_id: Option<String>,
    data: serde_json::Value,
}

impl EventBuilder {
    /// Create a new event builder.
    pub fn new(event_type: EventType) -> Self {
        Self {
            event_type,
            provider_id: None,
            session_id: None,
            data: serde_json::json!({}),
        }
    }

    /// Set the provider ID.
    pub fn with_provider(mut self, provider_id: &str) -> Self {
        self.provider_id = Some(provider_id.to_string());
        self
    }

    /// Set the session ID.
    pub fn with_session(mut self, session_id: &str) -> Self {
        self.session_id = Some(session_id.to_string());
        self
    }

    /// Set the event data.
    pub fn with_data(mut self, data: serde_json::Value) -> Self {
        self.data = data;
        self
    }

    /// Build the event.
    pub fn build(self) -> Event {
        Event {
            event_type: self.event_type,
            provider_id: self.provider_id,
            session_id: self.session_id,
            data: self.data,
            timestamp: Utc::now(),
        }
    }
}

/// Null listener for testing.
pub struct NullListener;

impl EventListener for NullListener {
    fn on_event(&self, _event: &Event) {
        // Do nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_event_bus_new() {
        let bus = EventBus::new();
        assert!(bus.listeners.lock().unwrap().is_empty());
    }

    #[test]
    fn test_event_bus_subscribe() {
        let bus = EventBus::new();
        bus.subscribe(Box::new(NullListener));
        assert_eq!(bus.listeners.lock().unwrap().len(), 1);
    }

    #[test]
    fn test_event_bus_closure_listener() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let counter = Arc::new(AtomicUsize::new(0));
        let bus = EventBus::new();
        let c = counter.clone();
        bus.on_event(move |_event| {
            c.fetch_add(1, Ordering::SeqCst);
        });
        let event = Event {
            event_type: EventType::SessionStart,
            provider_id: None,
            session_id: Some("test".to_string()),
            data: serde_json::json!({}),
            timestamp: Utc::now(),
        };
        bus.publish(event);
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_event_builder_new() {
        let bus = EventBus::new();
        let builder = bus.event(EventType::SessionStart);
        assert!(matches!(builder.event_type, EventType::SessionStart));
    }

    #[test]
    fn test_event_builder_with_provider() {
        let bus = EventBus::new();
        let event = bus
            .event(EventType::ProviderRequest)
            .with_provider("anthropic")
            .with_data(serde_json::json!({"model": "claude-3"}))
            .build();

        assert_eq!(event.provider_id, Some("anthropic".to_string()));
        assert_eq!(event.data["model"], "claude-3");
    }

    #[test]
    fn test_event_builder_with_session() {
        let bus = EventBus::new();
        let event = bus
            .event(EventType::SessionStart)
            .with_session("session-123")
            .build();

        assert_eq!(event.session_id, Some("session-123".to_string()));
    }

    #[test]
    fn test_event_timestamp() {
        let bus = EventBus::new();
        let event = bus.event(EventType::SessionEnd).build();
        assert!(event.timestamp <= Utc::now());
    }
}
