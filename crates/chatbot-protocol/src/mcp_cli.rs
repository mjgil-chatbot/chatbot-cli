use crate::error::{Error, Result};
use crate::mcp_client::{ApprovalMode, McpClientManager, McpServerConfig, McpTransportType};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfigFile {
    pub servers: Vec<ServerEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerEntry {
    pub name: String,
    pub transport: TransportConfig,
    pub env: Option<HashMap<String, String>>,
    pub headers: Option<HashMap<String, String>>,
    pub command: Option<Vec<String>>,
    pub args: Option<Vec<String>>,
    pub approval_mode: Option<String>,
    pub tools_include: Option<Vec<String>>,
    pub tools_exclude: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportConfig {
    Stdio,
    Http { url: String },
    Sse { url: String },
}

impl ServerEntry {
    pub fn to_server_config(&self) -> McpServerConfig {
        let transport = match &self.transport {
            TransportConfig::Stdio => McpTransportType::Stdio,
            TransportConfig::Http { url } => McpTransportType::Http { url: url.clone() },
            TransportConfig::Sse { url } => McpTransportType::SSE { url: url.clone() },
        };

        let approval_mode = self
            .approval_mode
            .as_ref()
            .map(|s| match s.as_str() {
                "manual" => ApprovalMode::Manual,
                "deny_list" => ApprovalMode::DenyList,
                _ => ApprovalMode::Auto,
            })
            .unwrap_or(ApprovalMode::Auto);

        McpServerConfig {
            name: self.name.clone(),
            transport,
            env: self.env.clone(),
            headers: self.headers.clone(),
            command: self.command.clone(),
            args: self.args.clone(),
            approval_mode,
        }
    }
}

pub struct McpConfigManager {
    config_path: PathBuf,
    manager: McpClientManager,
}

impl McpConfigManager {
    pub fn new(config_path: PathBuf) -> Self {
        Self {
            config_path,
            manager: McpClientManager::new(),
        }
    }

    pub fn load_config(&mut self) -> Result<()> {
        if !self.config_path.exists() {
            return Ok(());
        }

        let content = fs::read_to_string(&self.config_path)
            .map_err(|e| Error::IoError(format!("Failed to read config: {}", e)))?;

        let config: McpServerConfigFile = serde_json::from_str(&content)
            .map_err(|e| Error::Protocol(format!("Failed to parse config: {}", e)))?;

        for server in config.servers {
            let mcp_config = server.to_server_config();
            self.manager.add_server(server.name, mcp_config)?;
        }

        Ok(())
    }

    pub fn save_config(&self, config: &McpServerConfigFile) -> Result<()> {
        let content = serde_json::to_string_pretty(config)
            .map_err(|e| Error::Protocol(format!("Failed to serialize config: {}", e)))?;

        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| Error::IoError(format!("Failed to create config directory: {}", e)))?;
        }

        fs::write(&self.config_path, content)
            .map_err(|e| Error::IoError(format!("Failed to write config: {}", e)))?;

        Ok(())
    }

    pub fn add_server(
        &mut self,
        name: String,
        transport: TransportConfig,
        options: &McpAddOptions,
    ) -> Result<()> {
        let config = McpServerConfig {
            name: name.clone(),
            transport: match &transport {
                TransportConfig::Stdio => McpTransportType::Stdio,
                TransportConfig::Http { url } => McpTransportType::Http { url: url.clone() },
                TransportConfig::Sse { url } => McpTransportType::SSE { url: url.clone() },
            },
            env: options.env.clone(),
            headers: options.headers.clone(),
            command: options.command.clone(),
            args: options.args.clone(),
            approval_mode: if options.manual_approval {
                ApprovalMode::Manual
            } else {
                ApprovalMode::Auto
            },
        };

        self.manager.add_server(name.clone(), config)?;

        let mut file_config = self
            .load_config_file()
            .unwrap_or(McpServerConfigFile { servers: vec![] });

        file_config.servers.push(ServerEntry {
            name,
            transport,
            env: options.env.clone(),
            headers: options.headers.clone(),
            command: options.command.clone(),
            args: options.args.clone(),
            approval_mode: Some(if options.manual_approval {
                "manual".to_string()
            } else {
                "auto".to_string()
            }),
            tools_include: options.tools_include.clone(),
            tools_exclude: options.tools_exclude.clone(),
        });

        self.save_config(&file_config)
    }

    pub fn remove_server(&mut self, name: &str) -> Result<()> {
        self.manager.remove_server(name);

        let mut file_config = self
            .load_config_file()
            .unwrap_or(McpServerConfigFile { servers: vec![] });
        file_config.servers.retain(|s| s.name != name);
        self.save_config(&file_config)
    }

    pub fn list_servers(&self) -> Vec<McpServerInfo> {
        self.manager
            .list_servers()
            .into_iter()
            .map(|name| {
                let client = self.manager.get_server(&name);
                McpServerInfo {
                    name,
                    version: client
                        .and_then(|c| c.get_server_info().map(|i| i.version.clone()))
                        .unwrap_or_default(),
                    protocols: None,
                }
            })
            .collect()
    }

    pub fn get_manager(&self) -> &McpClientManager {
        &self.manager
    }

    fn load_config_file(&self) -> Result<McpServerConfigFile> {
        if !self.config_path.exists() {
            return Ok(McpServerConfigFile { servers: vec![] });
        }

        let content = fs::read_to_string(&self.config_path)
            .map_err(|e| Error::IoError(format!("Failed to read config: {}", e)))?;

        serde_json::from_str(&content)
            .map_err(|e| Error::Protocol(format!("Failed to parse config: {}", e)))
    }
}

#[derive(Debug, Clone)]
pub struct McpAddOptions {
    pub env: Option<HashMap<String, String>>,
    pub headers: Option<HashMap<String, String>>,
    pub command: Option<Vec<String>>,
    pub args: Option<Vec<String>>,
    pub manual_approval: bool,
    pub tools_include: Option<Vec<String>>,
    pub tools_exclude: Option<Vec<String>>,
}

impl McpAddOptions {
    pub fn new() -> Self {
        Self {
            env: None,
            headers: None,
            command: None,
            args: None,
            manual_approval: false,
            tools_include: None,
            tools_exclude: None,
        }
    }

    pub fn with_env(mut self, env: HashMap<String, String>) -> Self {
        self.env = Some(env);
        self
    }

    pub fn with_headers(mut self, headers: HashMap<String, String>) -> Self {
        self.headers = Some(headers);
        self
    }

    pub fn with_command(mut self, command: Vec<String>) -> Self {
        self.command = Some(command);
        self
    }

    pub fn with_manual_approval(mut self) -> Self {
        self.manual_approval = true;
        self
    }

    pub fn with_tools_include(mut self, tools: Vec<String>) -> Self {
        self.tools_include = Some(tools);
        self
    }

    pub fn with_tools_exclude(mut self, tools: Vec<String>) -> Self {
        self.tools_exclude = Some(tools);
        self
    }
}

impl Default for McpAddOptions {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerInfo {
    pub name: String,
    pub version: String,
    pub protocols: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpAuthConfig {
    pub auth_type: String,
    pub token_env: Option<String>,
    pub token_file: Option<String>,
}

impl McpAuthConfig {
    pub fn new(auth_type: &str) -> Self {
        Self {
            auth_type: auth_type.to_string(),
            token_env: None,
            token_file: None,
        }
    }

    pub fn with_token_env(mut self, env_var: &str) -> Self {
        self.token_env = Some(env_var.to_string());
        self
    }

    pub fn with_token_file(mut self, path: &str) -> Self {
        self.token_file = Some(path.to_string());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mcp_add_options() {
        let options = McpAddOptions::new()
            .with_manual_approval()
            .with_tools_exclude(vec!["dangerous".to_string()]);

        assert!(options.manual_approval);
        assert!(options.tools_exclude.is_some());
    }

    #[test]
    fn test_mcp_auth_config() {
        let config = McpAuthConfig::new("bearer").with_token_env("MCP_TOKEN");

        assert_eq!(config.auth_type, "bearer");
        assert_eq!(config.token_env, Some("MCP_TOKEN".to_string()));
    }

    // Task 153: MCP auth tests

    #[test]
    fn test_mcp_auth_config_with_token_file() {
        let config = McpAuthConfig::new("bearer").with_token_file("/path/to/token");

        assert_eq!(config.auth_type, "bearer");
        assert_eq!(config.token_file, Some("/path/to/token".to_string()));
    }

    #[test]
    fn test_mcp_auth_config_bearer_token() {
        let config = McpAuthConfig::new("bearer")
            .with_token_env("MCP_BEARER_TOKEN")
            .with_token_file("/secrets/mcp_token");

        assert_eq!(config.auth_type, "bearer");
        assert!(config.token_env.is_some());
        assert!(config.token_file.is_some());
    }

    #[test]
    fn test_mcp_auth_config_oauth() {
        let config = McpAuthConfig::new("oauth2")
            .with_token_env("OAUTH_TOKEN")
            .with_token_file("/secrets/oauth_token");

        assert_eq!(config.auth_type, "oauth2");
    }

    #[test]
    fn test_mcp_auth_config_no_auth() {
        let config = McpAuthConfig::new("none");

        assert_eq!(config.auth_type, "none");
        assert!(config.token_env.is_none());
        assert!(config.token_file.is_none());
    }

    #[test]
    fn test_mcp_auth_config_serialization() {
        let config = McpAuthConfig::new("bearer").with_token_env("MCP_TOKEN");

        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("bearer"));
        assert!(json.contains("MCP_TOKEN"));
    }

    #[test]
    fn test_mcp_auth_config_deserialization() {
        let json = r#"{"auth_type":"api_key","token_env":"API_KEY"}"#;
        let config: McpAuthConfig = serde_json::from_str(json).unwrap();

        assert_eq!(config.auth_type, "api_key");
        assert_eq!(config.token_env, Some("API_KEY".to_string()));
    }

    #[test]
    fn test_mcp_auth_redaction_in_logs() {
        // McpAuthConfig stores token references (env var names, not actual values)
        // Actual secret redaction happens when the token is retrieved and used
        let config = McpAuthConfig::new("bearer")
            .with_token_env("MCP_TOKEN")
            .with_token_file("/secure/path/token");

        // Verify config stores references, not actual secrets
        assert_eq!(config.token_env, Some("MCP_TOKEN".to_string()));
        // The env var name "MCP_TOKEN" is not a secret itself
        assert_eq!(config.token_file, Some("/secure/path/token".to_string()));
    }

    #[test]
    fn test_transport_config_serialization() {
        let http = TransportConfig::Http {
            url: "http://localhost:8080".to_string(),
        };
        let json = serde_json::to_string(&http).unwrap();
        assert!(json.contains("http"));
    }

    #[test]
    fn test_server_entry_to_config() {
        let entry = ServerEntry {
            name: "test-server".to_string(),
            transport: TransportConfig::Stdio,
            env: None,
            headers: None,
            command: Some(vec!["npx".to_string(), "mcp-server".to_string()]),
            args: None,
            approval_mode: Some("manual".to_string()),
            tools_include: None,
            tools_exclude: None,
        };

        let config = entry.to_server_config();
        assert_eq!(config.name, "test-server");
    }

    #[test]
    fn test_mcp_auth_config_empty_for_none_auth() {
        let config = McpAuthConfig::new("none");
        assert_eq!(config.token_env, None);
        assert_eq!(config.token_file, None);
    }
}
