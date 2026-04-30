use std::sync::Arc;
use tokio::sync::RwLock;

use crate::tui::web::websocket_manager::WebSocketManager;

pub struct WebUIManager {
    port: u16,
    host: String,
    ws_manager: Arc<WebSocketManager>,
    running: Arc<RwLock<bool>>,
}

impl WebUIManager {
    pub fn new(port: u16) -> Self {
        Self {
            port,
            host: "127.0.0.1".to_string(),
            ws_manager: Arc::new(WebSocketManager::new()),
            running: Arc::new(RwLock::new(false)),
        }
    }

    pub fn with_host(mut self, host: &str) -> Self {
        self.host = host.to_string();
        self
    }

    pub async fn start(&self) -> Result<(), String> {
        let mut running = self.running.write().await;
        if *running {
            return Err("Web UI server is already running".to_string());
        }
        *running = true;
        Ok(())
    }

    pub async fn stop(&self) {
        let mut running = self.running.write().await;
        *running = false;
    }

    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    pub fn get_ws_manager(&self) -> Arc<WebSocketManager> {
        Arc::clone(&self.ws_manager)
    }

    pub fn get_address(&self) -> String {
        format!("http://{}:{}", self.host, self.port)
    }
}

impl Default for WebUIManager {
    fn default() -> Self {
        Self::new(8080)
    }
}