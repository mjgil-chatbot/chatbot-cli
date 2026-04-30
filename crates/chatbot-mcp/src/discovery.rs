//! MCP server discovery.
//!
//! Discovers available MCP servers from config and environment.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::config::{McpConfig, McpServerConfig};
use crate::Result;

/// Discovers MCP servers from various sources.
pub struct ServerDiscovery {
    /// Additional search paths to look for MCP configs.
    search_paths: Vec<PathBuf>,
}

impl ServerDiscovery {
    /// Create a new server discovery instance.
    pub fn new() -> Self {
        Self {
            search_paths: vec![],
        }
    }

    /// Add a search path for MCP configs.
    pub fn add_search_path(&mut self, path: PathBuf) {
        self.search_paths.push(path);
    }

    /// Discover servers from a single config file.
    pub fn discover_from_config(&self, path: &PathBuf) -> Result<Vec<DiscoveredServer>> {
        let config = McpConfig::load(path)?;
        let mut servers = vec![];

        for server in config.servers {
            match server {
                McpServerConfig::Stdio(stdio) => {
                    servers.push(DiscoveredServer {
                        name: stdio.name.clone(),
                        config_path: path.clone(),
                        config: McpServerConfig::Stdio(stdio),
                    });
                }
            }
        }

        Ok(servers)
    }

    /// Discover servers from multiple config files.
    pub fn discover_all(&self, paths: &[PathBuf]) -> Result<HashMap<String, DiscoveredServer>> {
        let mut servers = HashMap::new();

        for path in paths {
            match self.discover_from_config(path) {
                Ok(found) => {
                    for server in found {
                        servers.insert(server.name.clone(), server);
                    }
                }
                Err(e) => {
                    tracing::warn!("Failed to load config {:?}: {}", path, e);
                }
            }
        }

        Ok(servers)
    }
}

impl Default for ServerDiscovery {
    fn default() -> Self {
        Self::new()
    }
}

/// A discovered MCP server with its configuration.
#[derive(Debug, Clone)]
pub struct DiscoveredServer {
    /// Human-readable name.
    pub name: String,
    /// Path to the config file this server was discovered in.
    pub config_path: PathBuf,
    /// The server configuration.
    pub config: McpServerConfig,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_new_discovery() {
        let discovery = ServerDiscovery::new();
        assert!(discovery.search_paths.is_empty());
    }

    #[test]
    fn test_add_search_path() {
        let mut discovery = ServerDiscovery::new();
        let path = PathBuf::from("/some/path");
        discovery.add_search_path(path.clone());
        assert_eq!(discovery.search_paths.len(), 1);
    }

    #[test]
    fn test_discover_from_empty_config() {
        let discovery = ServerDiscovery::new();
        let temp = tempdir().unwrap();
        let config_path = temp.path().join("mcp_config.json");
        std::fs::write(&config_path, r#"{"servers": []}"#).unwrap();

        let servers = discovery.discover_from_config(&config_path).unwrap();
        assert!(servers.is_empty());
    }

    #[test]
    fn test_discover_from_config_with_server() {
        let discovery = ServerDiscovery::new();
        let temp = tempdir().unwrap();
        let config_path = temp.path().join("mcp_config.json");
        std::fs::write(
            &config_path,
            r#"{
                "servers": [
                    {
                        "type": "stdio",
                        "name": "test-server",
                        "command": "npx",
                        "args": ["-y"],
                        "env": {},
                        "cwd": null
                    }
                ]
            }"#,
        )
        .unwrap();

        let servers = discovery.discover_from_config(&config_path).unwrap();
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "test-server");
    }
}
