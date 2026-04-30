use crate::error::{Error, Result};
use crate::mcp_types::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

use super::transport::McpTransport;

/// MCP client for connecting to and interacting with an MCP server
#[derive(Debug)]
pub struct McpClient {
    server_config: McpServerConfig,
    capabilities: Option<McpCapabilities>,
    server_info: Option<McpServerInfo>,
    transport: Option<Arc<dyn McpTransport>>,
    tools: Arc<Mutex<Vec<McpTool>>>,
    resources: Arc<Mutex<Vec<McpResource>>>,
    prompts: Arc<Mutex<Vec<McpPrompt>>>,
}

impl McpClient {
    pub fn new(server_config: McpServerConfig) -> Self {
        Self {
            server_config,
            capabilities: None,
            server_info: None,
            transport: None,
            tools: Arc::new(Mutex::new(Vec::new())),
            resources: Arc::new(Mutex::new(Vec::new())),
            prompts: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub async fn connect(&mut self) -> Result<()> {
        let transport: Box<dyn McpTransport> = match &self.server_config.transport {
            McpTransportType::Stdio => {
                if let Some(ref cmd) = self.server_config.command {
                    let mut cmd_parts = cmd.clone();
                    let program = cmd_parts.remove(0);
                    let args = cmd_parts;
                    Box::new(StdioTransport::new(&program, &args)?)
                } else {
                    return Err(Error::Protocol(
                        "Stdio transport requires command".to_string(),
                    ));
                }
            }
            McpTransportType::Http { url } => Box::new(HttpTransport::new(url)),
            McpTransportType::SSE { url } => Box::new(SseTransport::new(url)),
        };

        self.transport = Some(Arc::from(transport));

        self.initialize().await?;
        self.discover_tools().await?;
        self.discover_resources().await?;
        self.discover_prompts().await?;

        Ok(())
    }

    async fn initialize(&mut self) -> Result<()> {
        let request = McpJsonrpcRequest {
            jsonrpc: "2.0".to_string(),
            id: 1,
            method: "initialize".to_string(),
            params: Some(serde_json::json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {
                    "name": "chatbot-cli",
                    "version": "0.1.0"
                }
            })),
        };

        let response = self.send_request(request).await?;
        let result: McpInitializeResult = serde_json::from_value(
            response.result.unwrap_or(serde_json::Value::Null),
        )
        .map_err(|e| Error::Protocol(format!("Failed to parse initialize result: {}", e)))?;

        self.capabilities = Some(result.capabilities);
        self.server_info = Some(result.server_info);

        let notification = McpJsonrpcNotification {
            jsonrpc: "2.0".to_string(),
            method: "notifications/initialized".to_string(),
            params: None,
        };
        self.send_notification(notification).await?;

        Ok(())
    }

    async fn discover_tools(&mut self) -> Result<()> {
        let request = McpJsonrpcRequest {
            jsonrpc: "2.0".to_string(),
            id: 2,
            method: "tools/list".to_string(),
            params: None,
        };

        let response = self.send_request(request).await?;
        let result: McpToolListResult =
            serde_json::from_value(response.result.unwrap_or(serde_json::Value::Null))
                .map_err(|e| Error::Protocol(format!("Failed to parse tools list: {}", e)))?;

        let mut tools = self.tools.lock().await;
        *tools = result.tools;

        Ok(())
    }

    async fn discover_resources(&mut self) -> Result<()> {
        let request = McpJsonrpcRequest {
            jsonrpc: "2.0".to_string(),
            id: 3,
            method: "resources/list".to_string(),
            params: None,
        };

        let response = self.send_request(request).await?;
        let result: McpResourceListResult =
            serde_json::from_value(response.result.unwrap_or(serde_json::Value::Null))
                .map_err(|e| Error::Protocol(format!("Failed to parse resources list: {}", e)))?;

        let mut resources = self.resources.lock().await;
        *resources = result.resources;

        Ok(())
    }

    async fn discover_prompts(&mut self) -> Result<()> {
        let request = McpJsonrpcRequest {
            jsonrpc: "2.0".to_string(),
            id: 4,
            method: "prompts/list".to_string(),
            params: None,
        };

        let response = self.send_request(request).await?;
        let result: McpPromptListResult =
            serde_json::from_value(response.result.unwrap_or(serde_json::Value::Null))
                .map_err(|e| Error::Protocol(format!("Failed to parse prompts list: {}", e)))?;

        let mut prompts = self.prompts.lock().await;
        *prompts = result.prompts;

        Ok(())
    }

    pub async fn call_tool(
        &self,
        name: &str,
        arguments: HashMap<String, serde_json::Value>,
    ) -> Result<McpToolCallResult> {
        let request = McpJsonrpcRequest {
            jsonrpc: "2.0".to_string(),
            id: 5,
            method: "tools/call".to_string(),
            params: Some(serde_json::json!({
                "name": name,
                "arguments": arguments
            })),
        };

        let response = self.send_request(request).await?;
        let result: McpToolCallResult =
            serde_json::from_value(response.result.unwrap_or(serde_json::Value::Null))
                .map_err(|e| Error::Protocol(format!("Failed to parse tool call result: {}", e)))?;

        Ok(result)
    }

    pub async fn read_resource(&self, uri: &str) -> Result<McpResourceContent> {
        let request = McpJsonrpcRequest {
            jsonrpc: "2.0".to_string(),
            id: 6,
            method: "resources/read".to_string(),
            params: Some(serde_json::json!({
                "uri": uri
            })),
        };

        let response = self.send_request(request).await?;
        let result: McpResourceContent =
            serde_json::from_value(response.result.unwrap_or(serde_json::Value::Null))
                .map_err(|e| Error::Protocol(format!("Failed to parse resource read: {}", e)))?;

        Ok(result)
    }

    pub async fn get_prompt(
        &self,
        name: &str,
        arguments: HashMap<String, String>,
    ) -> Result<String> {
        let request = McpJsonrpcRequest {
            jsonrpc: "2.0".to_string(),
            id: 7,
            method: "prompts/get".to_string(),
            params: Some(serde_json::json!({
                "name": name,
                "arguments": arguments
            })),
        };

        let response = self.send_request(request).await?;
        #[derive(Deserialize)]
        struct PromptResult {
            messages: Vec<PromptMessage>,
        }
        #[derive(Deserialize)]
        struct PromptMessage {
            role: String,
            content: PromptContent,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum PromptContent {
            Text(String),
            Image { data: String, mime_type: String },
        }

        let result: PromptResult =
            serde_json::from_value(response.result.unwrap_or(serde_json::Value::Null))
                .map_err(|e| Error::Protocol(format!("Failed to parse prompt result: {}", e)))?;

        let mut output = String::new();
        for msg in result.messages {
            match msg.content {
                PromptContent::Text(text) => output.push_str(&text),
                PromptContent::Image { .. } => {}
            }
        }

        Ok(output)
    }

    pub fn get_tools(&self) -> Arc<Mutex<Vec<McpTool>>> {
        Arc::clone(&self.tools)
    }

    pub fn get_resources(&self) -> Arc<Mutex<Vec<McpResource>>> {
        Arc::clone(&self.resources)
    }

    pub fn get_prompts(&self) -> Arc<Mutex<Vec<McpPrompt>>> {
        Arc::clone(&self.prompts)
    }

    pub fn get_capabilities(&self) -> Option<&McpCapabilities> {
        self.capabilities.as_ref()
    }

    pub fn get_server_info(&self) -> Option<&McpServerInfo> {
        self.server_info.as_ref()
    }

    async fn send_request(&self, request: McpJsonrpcRequest) -> Result<McpJsonrpcResponse> {
        if let Some(ref transport) = self.transport {
            let response = transport.send(request).await?;
            Ok(response)
        } else {
            Err(Error::Protocol("Transport not connected".to_string()))
        }
    }

    async fn send_notification(&self, notification: McpJsonrpcNotification) -> Result<()> {
        if let Some(ref transport) = self.transport {
            transport.send_notification(notification).await?;
            Ok(())
        } else {
            Err(Error::Protocol("Transport not connected".to_string()))
        }
    }
}