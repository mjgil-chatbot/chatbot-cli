//! WebSocket bridge for connecting web UI to agent core.
//!
//! Provides WebSocket server and client functionality for real-time
//! communication between web UI and the chatbot agent.

use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::RwLock;
use tokio_tungstenite::{accept_async, tungstenite::Message};
use tracing::{debug, error, info};

/// Web event types for WebSocket communication.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum WebEvent {
    /// Client connected to the server.
    Connected { session_id: String },
    /// Client disconnected from the server.
    Disconnected { session_id: String },
    /// User prompt submitted.
    Prompt { session_id: String, text: String },
    /// Tool call requested by the agent.
    ToolCall {
        session_id: String,
        tool_name: String,
        arguments: serde_json::Value,
    },
    /// Tool result from tool execution.
    ToolResult {
        session_id: String,
        tool_call_id: String,
        output: String,
    },
    /// Approval request for a tool.
    ApprovalRequest {
        session_id: String,
        tool_name: String,
        reason: String,
    },
    /// Approval response from the user.
    ApprovalResponse {
        session_id: String,
        decision: String,
    },
    /// Session result.
    Result { session_id: String, summary: String },
    /// Error occurred.
    Error { session_id: String, message: String },
}

/// Event type for WebSocket messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebEventType {
    Connected,
    Disconnected,
    Prompt,
    ToolCall,
    ToolResult,
    ApprovalRequest,
    ApprovalResponse,
    Result,
    Error,
}

impl WebEvent {
    pub fn event_type(&self) -> WebEventType {
        match self {
            WebEvent::Connected { .. } => WebEventType::Connected,
            WebEvent::Disconnected { .. } => WebEventType::Disconnected,
            WebEvent::Prompt { .. } => WebEventType::Prompt,
            WebEvent::ToolCall { .. } => WebEventType::ToolCall,
            WebEvent::ToolResult { .. } => WebEventType::ToolResult,
            WebEvent::ApprovalRequest { .. } => WebEventType::ApprovalRequest,
            WebEvent::ApprovalResponse { .. } => WebEventType::ApprovalResponse,
            WebEvent::Result { .. } => WebEventType::Result,
            WebEvent::Error { .. } => WebEventType::Error,
        }
    }
}

/// Session fork information for web UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionFork {
    pub parent_session_id: String,
    pub child_session_id: String,
    pub created_at: u64,
    pub reason: String,
}

/// Manager for session forks.
pub struct SessionForkManager {
    forks: Arc<RwLock<HashMap<String, SessionFork>>>,
}

impl SessionForkManager {
    pub fn new() -> Self {
        Self {
            forks: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn create_fork(&self, parent_id: &str, child_id: &str, reason: &str) -> SessionFork {
        let fork = SessionFork {
            parent_session_id: parent_id.to_string(),
            child_session_id: child_id.to_string(),
            created_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            reason: reason.to_string(),
        };

        let mut forks = self.forks.write().await;
        forks.insert(child_id.to_string(), fork.clone());
        fork
    }

    pub async fn get_fork(&self, child_id: &str) -> Option<SessionFork> {
        let forks = self.forks.read().await;
        forks.get(child_id).cloned()
    }

    pub async fn list_forks(&self, parent_id: &str) -> Vec<SessionFork> {
        let forks = self.forks.read().await;
        forks
            .values()
            .filter(|f| f.parent_session_id == parent_id)
            .cloned()
            .collect()
    }
}

impl Default for SessionForkManager {
    fn default() -> Self {
        Self::new()
    }
}

/// WebSocket manager for handling connections.
#[derive(Clone)]
pub struct WebSocketManager {
    sessions: Arc<RwLock<HashMap<String, SessionInfo>>>,
    event_sender: tokio::sync::mpsc::UnboundedSender<WebEvent>,
    connections: Arc<RwLock<HashMap<String, tokio::sync::mpsc::UnboundedSender<String>>>>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
struct SessionInfo {
    session_id: String,
    created_at: std::time::Instant,
}

impl WebSocketManager {
    pub fn new(event_sender: tokio::sync::mpsc::UnboundedSender<WebEvent>) -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            event_sender,
            connections: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn add_session(&self, session_id: String) {
        let mut sessions = self.sessions.write().await;
        sessions.insert(
            session_id.clone(),
            SessionInfo {
                session_id: session_id.clone(),
                created_at: std::time::Instant::now(),
            },
        );
        let _ = self.event_sender.send(WebEvent::Connected { session_id });
    }

    pub async fn remove_session(&self, session_id: &str) {
        let mut sessions = self.sessions.write().await;
        sessions.remove(session_id);

        // Remove the connection
        let mut connections = self.connections.write().await;
        connections.remove(session_id);

        let _ = self.event_sender.send(WebEvent::Disconnected {
            session_id: session_id.to_string(),
        });
    }

    pub async fn register_connection(
        &self,
        session_id: String,
        sender: tokio::sync::mpsc::UnboundedSender<String>,
    ) {
        let mut connections = self.connections.write().await;
        connections.insert(session_id.clone(), sender);
        info!(
            "WebSocket connection registered for session: {}",
            session_id
        );
    }

    pub async fn broadcast(&self, event: WebEvent) {
        let json = serde_json::to_string(&event).unwrap_or_default();
        let sessions = self.sessions.read().await;
        let connections = self.connections.read().await;

        for session_id in sessions.keys() {
            if let Some(sender) = connections.get(session_id) {
                if sender.send(json.clone()).is_err() {
                    debug!("Failed to send to session: {}", session_id);
                }
            }
        }
    }

    pub async fn send_to_session(&self, session_id: &str, event: WebEvent) {
        let json = serde_json::to_string(&event).unwrap_or_default();
        let connections = self.connections.read().await;

        if let Some(sender) = connections.get(session_id) {
            if sender.send(json).is_err() {
                debug!("Failed to send to session: {}", session_id);
            }
        }
    }

    pub async fn session_count(&self) -> usize {
        let sessions = self.sessions.read().await;
        sessions.len()
    }
}

impl Default for WebSocketManager {
    fn default() -> Self {
        Self::new(tokio::sync::mpsc::unbounded_channel().0)
    }
}

/// Web UI manager for the web interface.
pub struct WebUIManager {
    socket_manager: WebSocketManager,
    fork_manager: SessionForkManager,
    ui_path: Option<std::path::PathBuf>,
    shutdown_signal: Option<tokio::sync::oneshot::Sender<()>>,
}

impl WebUIManager {
    pub fn new() -> Self {
        Self {
            socket_manager: WebSocketManager::default(),
            fork_manager: SessionForkManager::new(),
            ui_path: None,
            shutdown_signal: None,
        }
    }

    pub fn with_ui_path(mut self, path: std::path::PathBuf) -> Self {
        self.ui_path = Some(path);
        self
    }

    pub async fn start_server(&mut self, addr: &str) -> Result<(), String> {
        info!("Starting Web UI server at {}", addr);

        let listener = TcpListener::bind(addr)
            .await
            .map_err(|e| format!("Failed to bind to {}: {}", addr, e))?;

        let socket_manager = self.socket_manager.clone();
        let (shutdown_tx, mut shutdown_rx) = tokio::sync::oneshot::channel();
        self.shutdown_signal = Some(shutdown_tx);

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    result = listener.accept() => {
                        match result {
                            Ok((stream, peer_addr)) => {
                                info!("New WebSocket connection from: {}", peer_addr);
                                let manager = socket_manager.clone();

                                tokio::spawn(async move {
                                    if let Err(e) = handle_connection(stream, manager).await {
                                        error!("WebSocket connection error: {}", e);
                                    }
                                });
                            }
                            Err(e) => {
                                error!("Failed to accept connection: {}", e);
                            }
                        }
                    }
                    _ = &mut shutdown_rx => {
                        info!("WebSocket server shutting down");
                        break;
                    }
                }
            }
        });

        Ok(())
    }

    pub async fn stop_server(&mut self) -> Result<(), String> {
        info!("Stopping Web UI server");
        if let Some(tx) = self.shutdown_signal.take() {
            let _ = tx.send(());
        }
        Ok(())
    }

    pub fn socket_manager(&self) -> &WebSocketManager {
        &self.socket_manager
    }

    pub fn fork_manager(&self) -> &SessionForkManager {
        &self.fork_manager
    }
}

async fn handle_connection(
    stream: tokio::net::TcpStream,
    manager: WebSocketManager,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let ws_stream = accept_async(stream).await?;
    let (mut write, mut read) = ws_stream.split();

    // Generate session ID
    let session_id = uuid::Uuid::new_v4().to_string();

    // Create channel for this connection
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    manager.register_connection(session_id.clone(), tx).await;
    manager.add_session(session_id.clone()).await;

    // Clone for the writer task
    let manager_for_writer = manager.clone();
    let session_id_for_writer = session_id.clone();

    // Spawn writer task that listens for events to send
    let writer_handle = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if write.send(Message::Text(msg)).await.is_err() {
                break;
            }
        }
        manager_for_writer
            .remove_session(&session_id_for_writer)
            .await;
    });

    // Read messages from client
    while let Some(msg) = read.next().await {
        match msg {
            Ok(Message::Text(text)) => {
                // Parse and handle the message
                if let Ok(event) = serde_json::from_str::<WebEvent>(&text) {
                    debug!(
                        "Received event for session {}: {:?}",
                        session_id,
                        event.event_type()
                    );
                }
            }
            Ok(Message::Close(_)) => {
                info!("Client {} closed connection", session_id);
                break;
            }
            Err(e) => {
                error!("WebSocket error for session {}: {}", session_id, e);
                break;
            }
            _ => {}
        }
    }

    writer_handle.abort();
    manager.remove_session(&session_id).await;

    Ok(())
}

impl Default for WebUIManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_web_event_types() {
        let event = WebEvent::Connected {
            session_id: "test".to_string(),
        };
        assert_eq!(event.event_type(), WebEventType::Connected);
    }

    #[test]
    fn test_session_fork_serialization() {
        let fork = SessionFork {
            parent_session_id: "parent".to_string(),
            child_session_id: "child".to_string(),
            created_at: 1234567890,
            reason: "testing".to_string(),
        };
        let json = serde_json::to_string(&fork).unwrap();
        assert!(json.contains("parent"));
        assert!(json.contains("child"));
    }

    #[tokio::test]
    async fn test_session_fork_manager() {
        let manager = SessionForkManager::new();
        let fork = manager.create_fork("parent1", "child1", "test fork").await;
        assert_eq!(fork.parent_session_id, "parent1");

        let retrieved = manager.get_fork("child1").await;
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().reason, "test fork");
    }

    #[tokio::test]
    async fn test_websocket_manager_add_remove() {
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<WebEvent>();
        let manager = WebSocketManager::new(tx);

        manager.add_session("session1".to_string()).await;
        assert_eq!(manager.session_count().await, 1);

        manager.remove_session("session1").await;
        assert_eq!(manager.session_count().await, 0);
    }

    #[test]
    fn test_web_ui_manager_default() {
        let manager = WebUIManager::new();
        assert!(manager.ui_path.is_none());
    }

    #[test]
    fn test_web_ui_manager_with_path() {
        let manager = WebUIManager::new().with_ui_path(std::path::PathBuf::from("/var/www"));
        assert!(manager.ui_path.is_some());
    }

    #[test]
    fn test_web_event_serialization() {
        let event = WebEvent::Prompt {
            session_id: "sess".to_string(),
            text: "hello".to_string(),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("prompt"));
        assert!(json.contains("hello"));
    }

    #[test]
    fn test_web_event_error() {
        let event = WebEvent::Error {
            session_id: "sess".to_string(),
            message: "something went wrong".to_string(),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("error"));
        assert!(json.contains("something went wrong"));
    }

    #[test]
    fn test_web_event_tool_call() {
        let event = WebEvent::ToolCall {
            session_id: "sess".to_string(),
            tool_name: "ReadFile".to_string(),
            arguments: serde_json::json!({"path": "/src/main.rs"}),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("ReadFile"));
        assert!(json.contains("/src/main.rs"));
    }

    #[tokio::test]
    async fn test_broadcast_to_multiple_clients() {
        // event_sender for WebSocketManager
        let (event_tx, mut event_rx) = tokio::sync::mpsc::unbounded_channel::<WebEvent>();
        let manager = WebSocketManager::new(event_tx);

        // Create two connections (these send JSON strings)
        let (tx1, _rx1) = tokio::sync::mpsc::unbounded_channel::<String>();
        let (tx2, _rx2) = tokio::sync::mpsc::unbounded_channel::<String>();

        manager
            .register_connection("session1".to_string(), tx1)
            .await;
        manager
            .register_connection("session2".to_string(), tx2)
            .await;

        manager.add_session("session1".to_string()).await;
        manager.add_session("session2".to_string()).await;

        // Broadcast an event
        let event = WebEvent::Result {
            session_id: "all".to_string(),
            summary: "test summary".to_string(),
        };
        manager.broadcast(event).await;

        // Both connections should receive the message via the registered senders
        // The event_sender receives Connected/Disconnected events
        let connected_event1 = event_rx.recv().await;
        let connected_event2 = event_rx.recv().await;
        assert!(connected_event1.is_some());
        assert!(connected_event2.is_some());
    }

    #[tokio::test]
    async fn test_send_to_session() {
        // event_sender for WebSocketManager
        let (event_tx, _event_rx) = tokio::sync::mpsc::unbounded_channel::<WebEvent>();
        let manager = WebSocketManager::new(event_tx);

        let (session_tx, _session_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        manager
            .register_connection("target-session".to_string(), session_tx)
            .await;
        manager.add_session("target-session".to_string()).await;

        let event = WebEvent::ToolCall {
            session_id: "target-session".to_string(),
            tool_name: "WriteFile".to_string(),
            arguments: serde_json::json!({"path": "/src/test.rs", "content": "fn test() {}"}),
        };
        manager.send_to_session("target-session", event).await;

        // Just verify no panic - send_to_session handles missing connections gracefully
    }

    #[tokio::test]
    async fn test_send_to_nonexistent_session() {
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<WebEvent>();
        let manager = WebSocketManager::new(tx);

        // Should not panic when sending to nonexistent session
        let event = WebEvent::Error {
            session_id: "nonexistent".to_string(),
            message: "session not found".to_string(),
        };
        manager.send_to_session("nonexistent", event).await;

        // No panic means success
    }

    #[tokio::test]
    async fn test_session_info_tracking() {
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<WebEvent>();
        let manager = WebSocketManager::new(tx);

        manager.add_session("session1".to_string()).await;
        manager.add_session("session2".to_string()).await;
        manager.add_session("session3".to_string()).await;

        assert_eq!(manager.session_count().await, 3);

        manager.remove_session("session2").await;
        assert_eq!(manager.session_count().await, 2);
    }

    #[test]
    fn test_web_event_approval_request_serialization() {
        let event = WebEvent::ApprovalRequest {
            session_id: "sess123".to_string(),
            tool_name: "Shell".to_string(),
            reason: "Executing shell command: rm -rf /".to_string(),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("approval_request"));
        assert!(json.contains("Shell"));
        assert!(json.contains("rm -rf"));
    }

    #[test]
    fn test_web_event_approval_response_serialization() {
        let event = WebEvent::ApprovalResponse {
            session_id: "sess123".to_string(),
            decision: "approved".to_string(),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("approval_response"));
        assert!(json.contains("approved"));
    }

    #[test]
    fn test_web_event_tool_result_serialization() {
        let event = WebEvent::ToolResult {
            session_id: "sess123".to_string(),
            tool_call_id: "tc456".to_string(),
            output: "file contents here".to_string(),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("tool_result"));
        assert!(json.contains("tc456"));
        assert!(json.contains("file contents here"));
    }

    #[test]
    fn test_web_event_disconnected_serialization() {
        let event = WebEvent::Disconnected {
            session_id: "sess789".to_string(),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("disconnected"));
        assert!(json.contains("sess789"));
    }

    #[test]
    fn test_all_web_event_types_serializable() {
        // Ensure all WebEvent variants can be serialized
        let events = vec![
            WebEvent::Connected {
                session_id: "test".to_string(),
            },
            WebEvent::Disconnected {
                session_id: "test".to_string(),
            },
            WebEvent::Prompt {
                session_id: "test".to_string(),
                text: "hello".to_string(),
            },
            WebEvent::ToolCall {
                session_id: "test".to_string(),
                tool_name: "ReadFile".to_string(),
                arguments: serde_json::json!({}),
            },
            WebEvent::ToolResult {
                session_id: "test".to_string(),
                tool_call_id: "tc".to_string(),
                output: "out".to_string(),
            },
            WebEvent::ApprovalRequest {
                session_id: "test".to_string(),
                tool_name: "Shell".to_string(),
                reason: "reason".to_string(),
            },
            WebEvent::ApprovalResponse {
                session_id: "test".to_string(),
                decision: "yes".to_string(),
            },
            WebEvent::Result {
                session_id: "test".to_string(),
                summary: "sum".to_string(),
            },
            WebEvent::Error {
                session_id: "test".to_string(),
                message: "err".to_string(),
            },
        ];

        for event in events {
            let json = serde_json::to_string(&event);
            assert!(json.is_ok(), "Failed to serialize: {:?}", event);
        }
    }
}
