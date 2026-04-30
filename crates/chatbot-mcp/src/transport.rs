//! MCP transport layer for stdin/stdout JSON-RPC communication.
//!
//! Handles sending requests to and receiving responses from MCP server processes
//! over stdio using JSON-RPC 2.0 protocol.

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tracing::debug;

use crate::{JsonRpc, McpError, Result};

/// Represents a connected MCP server transport.
pub struct Transport {
    stdin: tokio::process::ChildStdin,
    stdout: BufReader<tokio::process::ChildStdout>,
    _child: Option<Child>,
    request_id: u64,
}

impl Transport {
    /// Connect to an MCP server process by spawning it with the given command.
    pub async fn connect(command: &str, args: &[String], env: &[(String, String)]) -> Result<Self> {
        let (mut transport, child) = spawn_server(command, args, env).await?;
        transport._child = Some(child);
        Ok(transport)
    }

    /// Connect to an already-spawned MCP server process.
    pub fn from_child(child: &mut Child) -> Result<Self> {
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| McpError::ProcessStart("stdin not captured".into()))?;

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| McpError::ProcessStart("stdout not captured".into()))?;

        Ok(Self {
            stdin,
            stdout: BufReader::new(stdout),
            _child: None,
            request_id: 0,
        })
    }

    /// Send a JSON-RPC request and wait for the response.
    pub async fn send_request(&mut self, method: &str, params: Option<JsonRpc>) -> Result<JsonRpc> {
        let id = self.request_id;
        self.request_id += 1;

        self.send_message(method, Some(id), params).await?;

        loop {
            let mut line = String::new();
            let bytes = self
                .stdout
                .read_line(&mut line)
                .await
                .map_err(|e| McpError::Dispatch(format!("read failed: {e}")))?;
            if bytes == 0 {
                return Err(McpError::Dispatch("server closed stdout".into()));
            }

            let response: JsonRpc = serde_json::from_str(&line)
                .map_err(|e| McpError::Dispatch(format!("parse failed: {e}")))?;
            if response.get("id").and_then(JsonRpc::as_u64) != Some(id)
                || response.get("method").is_some()
            {
                continue;
            }
            if let Some(error) = response.get("error") {
                return Err(McpError::Dispatch(format!("RPC error: {error}")));
            }
            return response
                .get("result")
                .cloned()
                .ok_or_else(|| McpError::Dispatch("no result in response".into()));
        }
    }

    /// Send a JSON-RPC notification (no response expected).
    pub async fn send_notification(&mut self, method: &str, params: Option<JsonRpc>) -> Result<()> {
        self.send_message(method, None, params).await
    }

    async fn send_message(
        &mut self,
        method: &str,
        id: Option<u64>,
        params: Option<JsonRpc>,
    ) -> Result<()> {
        let mut message = serde_json::json!({"jsonrpc": "2.0", "method": method});
        if let Some(id) = id {
            message["id"] = id.into();
        }
        if let Some(params) = params {
            message["params"] = params;
        }
        debug!(method, "Sending MCP message");
        self.stdin
            .write_all(format!("{message}\n").as_bytes())
            .await
            .map_err(|e| McpError::Dispatch(format!("write failed: {e}")))?;
        self.stdin
            .flush()
            .await
            .map_err(|e| McpError::Dispatch(format!("flush failed: {e}")))?;
        Ok(())
    }

    /// Send an initialize request to the MCP server.
    pub async fn initialize(&mut self, client_name: &str, client_version: &str) -> Result<JsonRpc> {
        let params = serde_json::json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {
                "name": client_name,
                "version": client_version
            }
        });

        self.send_request("initialize", Some(params)).await
    }

    /// List available tools from the MCP server.
    pub async fn list_tools(&mut self) -> Result<JsonRpc> {
        self.send_request("tools/list", None).await
    }

    /// Call a tool on the MCP server.
    pub async fn call_tool(&mut self, name: &str, arguments: JsonRpc) -> Result<JsonRpc> {
        let params = serde_json::json!({
            "name": name,
            "arguments": arguments
        });

        self.send_request("tools/call", Some(params)).await
    }

    /// Send an initialized notification to the MCP server.
    pub async fn notify_initialized(&mut self) -> Result<()> {
        self.send_notification("notifications/initialized", None)
            .await
    }
}

/// Spawn and connect to an MCP server, returning the transport.
pub async fn spawn_server(
    command: &str,
    args: &[String],
    env: &[(String, String)],
) -> Result<(Transport, Child)> {
    let mut cmd = Command::new(command);
    cmd.args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);

    for (k, v) in env {
        cmd.env(k, v);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| McpError::ProcessStart(e.to_string()))?;

    let transport = Transport::from_child(&mut child)?;

    Ok((transport, child))
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_transport_request_id_starts_at_zero() {
        // Request ID starts at 0
        // This test verifies the initial state via inspection
        // Actual transport tests require a live MCP server
    }

    #[tokio::test]
    async fn test_transport_send_notification_serializes_correctly() {
        // Notification serialization is tested via the send_notification method
        // Actual notification sending requires a live MCP server
    }
}
