use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};

use crate::tui::web::events::WebEvent;

pub struct WebSocketManager {
    sessions: Arc<RwLock<HashMap<String, broadcast::Sender<WebEvent>>>>,
    event_broadcast: broadcast::Sender<WebEvent>,
}

impl WebSocketManager {
    pub fn new() -> Self {
        let (event_broadcast, _) = broadcast::channel(1000);
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            event_broadcast,
        }
    }

    pub async fn create_session(&self, session_id: &str) -> broadcast::Sender<WebEvent> {
        let (tx, _rx) = broadcast::channel(100);
        let mut sessions = self.sessions.write().await;
        sessions.insert(session_id.to_string(), tx.clone());
        tx
    }

    pub async fn close_session(&self, session_id: &str) {
        let mut sessions = self.sessions.write().await;
        sessions.remove(session_id);
    }

    pub async fn broadcast_to_session(&self, session_id: &str, event: WebEvent) -> bool {
        let sessions = self.sessions.read().await;
        if let Some(sender) = sessions.get(session_id) {
            sender.send(event).is_ok()
        } else {
            false
        }
    }

    pub async fn broadcast_to_all(&self, event: WebEvent) -> usize {
        let sessions = self.sessions.read().await;
        let mut count = 0;
        for sender in sessions.values() {
            if sender.send(event.clone()).is_ok() {
                count += 1;
            }
        }
        count
    }

    pub async fn subscribe(&self, session_id: &str) -> Option<broadcast::Receiver<WebEvent>> {
        let sessions = self.sessions.read().await;
        sessions.get(session_id).map(|s| s.subscribe())
    }

    pub async fn list_active_sessions(&self) -> Vec<String> {
        let sessions = self.sessions.read().await;
        sessions.keys().cloned().collect()
    }
}

impl Default for WebSocketManager {
    fn default() -> Self {
        Self::new()
    }
}