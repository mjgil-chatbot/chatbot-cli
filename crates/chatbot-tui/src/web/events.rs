use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebEvent {
    pub event_type: WebEventType,
    pub session_id: Option<String>,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WebEventType {
    SessionCreated,
    MessageReceived,
    MessageSent,
    TranscriptUpdated,
    ToolExecuted,
    ApprovalRequested,
    ApprovalGranted,
    ApprovalDenied,
    Error,
    ConnectionEstablished,
    ConnectionClosed,
}

impl WebEvent {
    pub fn new(
        event_type: WebEventType,
        session_id: Option<&str>,
        data: impl Into<serde_json::Value>,
    ) -> Self {
        Self {
            event_type,
            session_id: session_id.map(|s| s.to_string()),
            data: data.into(),
        }
    }

    pub fn connection_established(session_id: &str) -> Self {
        Self::new(
            WebEventType::ConnectionEstablished,
            Some(session_id),
            serde_json::json!({}),
        )
    }

    pub fn connection_closed() -> Self {
        Self::new(WebEventType::ConnectionClosed, None, serde_json::json!({}))
    }

    pub fn session_created(session_id: &str, name: &str) -> Self {
        Self::new(
            WebEventType::SessionCreated,
            Some(session_id),
            serde_json::json!({ "name": name }),
        )
    }

    pub fn message_sent(session_id: &str, content: &str) -> Self {
        Self::new(
            WebEventType::MessageSent,
            Some(session_id),
            serde_json::json!({ "content": content }),
        )
    }

    pub fn message_received(session_id: &str, content: &str, role: &str) -> Self {
        Self::new(
            WebEventType::MessageReceived,
            Some(session_id),
            serde_json::json!({ "content": content, "role": role }),
        )
    }

    pub fn to_json_string(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}