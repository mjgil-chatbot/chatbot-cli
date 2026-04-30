use crate::error::Result;
use crate::mcp_types::McpServerInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub trait McpTransport: Send + Sync {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum McpTransportType {
    Stdio,
    Http { url: String },
    SSE { url: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    pub name: String,
    pub transport: McpTransportType,
    pub env: Option<HashMap<String, String>>,
    pub headers: Option<HashMap<String, String>>,
    pub command: Option<Vec<String>>,
    pub args: Option<Vec<String>>,
    pub approval_mode: ApprovalMode,
}

impl Default for McpServerConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            transport: McpTransportType::Stdio,
            env: None,
            headers: None,
            command: None,
            args: None,
            approval_mode: ApprovalMode::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMode {
    Auto,
    Manual,
    DenyList,
}

#[derive(Debug, Clone)]
pub struct McpClient {
    server_config: McpServerConfig,
    server_info: Option<McpServerInfo>,
}

impl McpClient {
    pub fn new(server_config: McpServerConfig) -> Self {
        let server_info = Some(McpServerInfo {
            name: server_config.name.clone(),
            version: String::new(),
            protocols: None,
        });
        Self {
            server_config,
            server_info,
        }
    }

    pub fn get_server_info(&self) -> Option<&McpServerInfo> {
        self.server_info.as_ref()
    }

    pub fn server_config(&self) -> &McpServerConfig {
        &self.server_config
    }
}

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

    pub fn add_server(&mut self, name: String, config: McpServerConfig) -> Result<()> {
        self.clients.insert(name, McpClient::new(config));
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
        if let Some(include) = self.include_filters.get(server) {
            return include.iter().any(|entry| entry == tool || entry == "*");
        }

        if let Some(exclude) = self.exclude_filters.get(server) {
            return !exclude.iter().any(|entry| entry == tool || entry == "*");
        }

        true
    }
}

impl Default for McpClientManager {
    fn default() -> Self {
        Self::new()
    }
}
