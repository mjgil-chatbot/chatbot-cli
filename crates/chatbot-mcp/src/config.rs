//! MCP configuration loading.
//!
//! Handles parsing of MCP server configurations from config files.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::McpError;

/// MCP configuration root containing server definitions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpConfig {
    /// List of configured MCP servers.
    #[serde(default)]
    pub servers: Vec<McpServerConfig>,
}

impl McpConfig {
    /// Load MCP config from a JSON file.
    pub fn load(path: &PathBuf) -> crate::Result<Self> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| McpError::ConfigParse(format!("read error: {}", e)))?;
        serde_json::from_str(&content)
            .map_err(|e| McpError::ConfigParse(format!("parse error: {}", e)))
    }

    /// Load MCP config from a string.
    pub fn from_json(json: &str) -> crate::Result<Self> {
        serde_json::from_str(json).map_err(|e| McpError::ConfigParse(format!("parse error: {}", e)))
    }

    /// Create an empty config.
    pub fn empty() -> Self {
        Self { servers: vec![] }
    }
}

/// Base trait for MCP server configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum McpServerConfig {
    /// Stdio-based MCP server.
    Stdio(StdioServerConfig),
}

/// Configuration for a stdio-based MCP server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StdioServerConfig {
    /// Human-readable name for the server.
    pub name: String,
    /// Command to execute (e.g., "npx", "/usr/local/bin/mcp-server").
    pub command: String,
    /// Arguments to pass to the command.
    #[serde(default)]
    pub args: Vec<String>,
    /// Environment variables to set for the process.
    #[serde(default)]
    pub env: std::collections::HashMap<String, String>,
    /// Working directory for the process.
    #[serde(default)]
    pub cwd: Option<String>,
}

impl StdioServerConfig {
    /// Create a new stdio server config.
    pub fn new(name: &str, command: &str) -> Self {
        Self {
            name: name.to_string(),
            command: command.to_string(),
            args: vec![],
            env: std::collections::HashMap::new(),
            cwd: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_config() {
        let config = McpConfig::empty();
        assert!(config.servers.is_empty());
    }

    #[test]
    fn test_stdio_server_config() {
        let config = StdioServerConfig::new("my-server", "npx");
        assert_eq!(config.name, "my-server");
        assert_eq!(config.command, "npx");
        assert!(config.args.is_empty());
        assert!(config.env.is_empty());
    }

    #[test]
    fn test_load_empty_config() {
        let json = r#"{"servers": []}"#;
        let config = McpConfig::from_json(json).unwrap();
        assert!(config.servers.is_empty());
    }

    #[test]
    fn test_load_config_with_server() {
        let json = r#"{
            "servers": [
                {
                    "type": "stdio",
                    "name": "test-server",
                    "command": "npx",
                    "args": ["-y", "@anthropic/mcp-server"],
                    "env": {},
                    "cwd": null
                }
            ]
        }"#;
        let config = McpConfig::from_json(json).unwrap();
        assert_eq!(config.servers.len(), 1);
        match &config.servers[0] {
            McpServerConfig::Stdio(stdio) => {
                assert_eq!(stdio.name, "test-server");
                assert_eq!(stdio.command, "npx");
            }
        }
    }

    #[test]
    fn test_invalid_json_returns_error() {
        let json = "not valid json {{{";
        let result = McpConfig::from_json(json);
        assert!(result.is_err());
    }
}
