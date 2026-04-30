use anyhow::Result;
use std::path::PathBuf;

pub struct McpManager {
    config_path: PathBuf,
}

impl McpManager {
    pub fn new(config_path: PathBuf) -> Self {
        Self { config_path }
    }

    pub fn list(&self) -> Result<Vec<McpServerInfo>> {
        let mut manager =
            chatbot_protocol::mcp_cli::McpConfigManager::new(self.config_path.clone());
        manager.load_config()?;
        Ok(manager
            .list_servers()
            .into_iter()
            .map(McpServerInfo::from)
            .collect())
    }

    pub fn add(
        &self,
        name: &str,
        transport: &str,
        _command: Option<&str>,
        _args: Option<Vec<String>>,
    ) -> Result<AddResult> {
        let transport_config = match transport {
            "stdio" => chatbot_protocol::mcp_cli::TransportConfig::Stdio,
            "http" => chatbot_protocol::mcp_cli::TransportConfig::Http {
                url: "http://localhost:8080".to_string(),
            },
            "sse" => chatbot_protocol::mcp_cli::TransportConfig::Sse {
                url: "http://localhost:8080".to_string(),
            },
            _ => chatbot_protocol::mcp_cli::TransportConfig::Stdio,
        };

        let options = chatbot_protocol::mcp_cli::McpAddOptions::new();
        let mut manager =
            chatbot_protocol::mcp_cli::McpConfigManager::new(self.config_path.clone());
        manager.load_config()?;
        manager.add_server(name.to_string(), transport_config, &options)?;

        Ok(AddResult {
            name: name.to_string(),
            transport: transport.to_string(),
            success: true,
        })
    }

    pub fn remove(&self, name: &str) -> Result<RemoveResult> {
        let mut manager =
            chatbot_protocol::mcp_cli::McpConfigManager::new(self.config_path.clone());
        manager.load_config()?;
        manager.remove_server(name)?;

        Ok(RemoveResult {
            name: name.to_string(),
            success: true,
        })
    }

    pub fn auth(&self, name: &str) -> Result<AuthResult> {
        let mut manager =
            chatbot_protocol::mcp_cli::McpConfigManager::new(self.config_path.clone());
        manager.load_config()?;

        // List servers and check if the named server exists
        let servers = manager.list_servers();
        if servers.iter().any(|s| s.name == name) {
            Ok(AuthResult {
                name: name.to_string(),
                success: true,
                message: format!("MCP server '{}' found in configuration", name),
            })
        } else {
            Ok(AuthResult {
                name: name.to_string(),
                success: false,
                message: format!("MCP server '{}' not found in configuration", name),
            })
        }
    }
}

#[derive(Debug, Clone)]
pub struct McpServerInfo {
    pub name: String,
    pub version: String,
    pub protocols: Option<Vec<String>>,
}

impl From<chatbot_protocol::mcp_cli::McpServerInfo> for McpServerInfo {
    fn from(info: chatbot_protocol::mcp_cli::McpServerInfo) -> Self {
        Self {
            name: info.name,
            version: info.version,
            protocols: info.protocols,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AddResult {
    pub name: String,
    pub transport: String,
    pub success: bool,
}

#[derive(Debug, Clone)]
pub struct RemoveResult {
    pub name: String,
    pub success: bool,
}

#[derive(Debug, Clone)]
pub struct AuthResult {
    pub name: String,
    pub success: bool,
    pub message: String,
}

pub fn execute_mcp_list() -> i32 {
    if let Ok(app_dirs) = crate::app_dirs::AppDirs::new() {
        let mcp_config_path = app_dirs.config.join("mcp_servers.json");
        let manager = McpManager::new(mcp_config_path);
        match manager.list() {
            Ok(servers) => {
                if servers.is_empty() {
                    println!("No MCP servers configured");
                    return 0;
                }
                println!("MCP Servers:");
                for server in servers {
                    println!("  Name: {}", server.name);
                    println!("    Version: {}", server.version);
                    if let Some(protocols) = &server.protocols {
                        println!("    Protocols: {:?}", protocols);
                    }
                    println!();
                }
                0
            }
            Err(e) => {
                eprintln!("Failed to list MCP servers: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

pub fn execute_mcp_add(
    name: &str,
    transport: Option<&str>,
    command: Option<&str>,
    args: Option<Vec<String>>,
) -> i32 {
    if let Ok(app_dirs) = crate::app_dirs::AppDirs::new() {
        let mcp_config_path = app_dirs.config.join("mcp_servers.json");
        let manager = McpManager::new(mcp_config_path);
        let transport = transport.unwrap_or("stdio");
        match manager.add(name, transport, command, args) {
            Ok(result) => {
                println!("Added MCP server: {}", result.name);
                println!("  Transport: {}", result.transport);
                0
            }
            Err(e) => {
                eprintln!("Failed to add MCP server: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

pub fn execute_mcp_remove(name: &str) -> i32 {
    if let Ok(app_dirs) = crate::app_dirs::AppDirs::new() {
        let mcp_config_path = app_dirs.config.join("mcp_servers.json");
        let manager = McpManager::new(mcp_config_path);
        match manager.remove(name) {
            Ok(result) => {
                println!("Removed MCP server: {}", result.name);
                0
            }
            Err(e) => {
                eprintln!("Failed to remove MCP server: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

pub fn execute_mcp_auth(name: &str) -> i32 {
    if let Ok(app_dirs) = crate::app_dirs::AppDirs::new() {
        let mcp_config_path = app_dirs.config.join("mcp_servers.json");
        let manager = McpManager::new(mcp_config_path);
        match manager.auth(name) {
            Ok(result) => {
                println!("Auth result for {}: {}", result.name, result.message);
                0
            }
            Err(e) => {
                eprintln!("Failed to authenticate MCP server: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mcp_server_info() {
        let info = McpServerInfo {
            name: "test-server".to_string(),
            version: "1.0.0".to_string(),
            protocols: Some(vec!["json-rpc".to_string()]),
        };
        assert_eq!(info.name, "test-server");
        assert_eq!(info.version, "1.0.0");
    }

    #[test]
    fn test_add_result() {
        let result = AddResult {
            name: "test".to_string(),
            transport: "stdio".to_string(),
            success: true,
        };
        assert!(result.success);
    }

    #[test]
    fn test_remove_result() {
        let result = RemoveResult {
            name: "test".to_string(),
            success: true,
        };
        assert!(result.success);
    }

    #[test]
    fn test_auth_result_not_found() {
        let result = AuthResult {
            name: "test".to_string(),
            success: false,
            message: "MCP server 'test' not found in configuration".to_string(),
        };
        assert!(!result.success);
    }
}
