use crate::error::{Error, Result};
use crate::mcp_types::*;
use serde_json::Value;
use std::collections::HashMap;

/// Manager for multiple MCP clients
pub struct McpClientManager {
    clients: HashMap<String, McpClient>,
    include_filters: HashMap<String, Vec<String>>,
    exclude_filters: HashMap<String, Vec<String>>,
}

impl McpClientManager {
    pub fn new() -> Self {
        Self {
            clients: HashMap::new(),
            include_filters: HashMap::new(),
            exclude_filters: HashMap::new(),
        }
    }

    #[allow(dead_code)]
    pub fn add_server(&mut self, name: String, config: McpServerConfig) -> Result<()> {
        let client = McpClient::new(config);
        // Connection would be async in real usage
        // For now, just store the client without connecting
        self.clients.insert(name, client);
        Ok(())
    }

    pub fn remove_server(&mut self, name: &str) -> Option<McpClient> {
        self.clients.remove(name)
    }

    pub fn get_server(&self, name: &str) -> Option<&McpClient> {
        self.clients.get(name)
    }

    pub fn list_servers(&self) -> Vec<String> {
        self.clients.keys().cloned().collect()
    }

    pub fn set_include_filter(&mut self, server: &str, tools: Vec<String>) {
        self.include_filters.insert(server.to_string(), tools);
    }

    pub fn set_exclude_filter(&mut self, server: &str, tools: Vec<String>) {
        self.exclude_filters.insert(server.to_string(), tools);
    }

    pub fn is_tool_allowed(&self, server: &str, tool: &str) -> bool {
        // Check include filter first (takes precedence)
        if let Some(include) = self.include_filters.get(server) {
            if include.iter().any(|t| t == tool || t == "*") {
                return true;
            }
            return false;
        }

        if let Some(exclude) = self.exclude_filters.get(server) {
            if exclude.iter().any(|t| t == tool || t == "*") {
                return false;
            }
        }

        true
    }
}

impl Default for McpClientManager {
    fn default() -> Self {
        Self::new()
    }
}