//! Wire transport for JSON-RPC communication over stdin/stdout.
//!
//! Implements the Wire JSON-RPC protocol for SDK communication.

use std::io::{BufRead, BufReader, Stdin, Stdout, Write};
use tokio::sync::mpsc;
use tracing::{debug, error, info};

use crate::protocol_schemas::{JsonRpcRequest, JsonRpcResponse, WireError};

/// Wire transport for JSON-RPC over stdio.
pub struct WireTransport {
    stdin: Stdin,
    stdout: Stdout,
    request_sender: mpsc::UnboundedSender<JsonRpcRequest>,
}

impl WireTransport {
    /// Create a new WireTransport.
    pub fn new() -> Self {
        let (request_sender, _request_receiver) = mpsc::unbounded_channel();
        Self {
            stdin: std::io::stdin(),
            stdout: std::io::stdout(),
            request_sender,
        }
    }

    /// Create with explicit channels.
    pub fn with_channels(
        stdin: Stdin,
        stdout: Stdout,
        request_sender: mpsc::UnboundedSender<JsonRpcRequest>,
    ) -> Self {
        Self {
            stdin,
            stdout,
            request_sender,
        }
    }

    /// Send a JSON-RPC request and wait for response.
    pub fn send_request(&mut self, request: &JsonRpcRequest) -> Result<JsonRpcResponse, String> {
        let json = serde_json::to_string(request)
            .map_err(|e| format!("Failed to serialize request: {}", e))?;

        debug!("Sending JSON-RPC request: {}", json);

        writeln!(self.stdout, "{}", json)
            .map_err(|e| format!("Failed to write to stdout: {}", e))?;

        self.stdout
            .flush()
            .map_err(|e| format!("Failed to flush stdout: {}", e))?;

        // Read response
        let mut reader = BufReader::new(&self.stdin);
        let mut response_line = String::new();
        reader
            .read_line(&mut response_line)
            .map_err(|e| format!("Failed to read from stdin: {}", e))?;

        let response: JsonRpcResponse = serde_json::from_str(&response_line)
            .map_err(|e| format!("Failed to parse response: {}", e))?;

        Ok(response)
    }

    /// Send a JSON-RPC notification (no response expected).
    pub fn send_notification(
        &mut self,
        method: &str,
        params: Option<serde_json::Value>,
    ) -> Result<(), String> {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::Value::Null,
            method: method.to_string(),
            params,
        };

        let json = serde_json::to_string(&request)
            .map_err(|e| format!("Failed to serialize notification: {}", e))?;

        debug!("Sending JSON-RPC notification: {}", json);

        writeln!(self.stdout, "{}", json)
            .map_err(|e| format!("Failed to write to stdout: {}", e))?;

        self.stdout
            .flush()
            .map_err(|e| format!("Failed to flush stdout: {}", e))?;

        Ok(())
    }

    /// Start listening for requests in a loop.
    pub fn start_server<F>(&mut self, handler: F) -> Result<(), String>
    where
        F: Fn(JsonRpcRequest) -> JsonRpcResponse + Send + Sync + 'static,
    {
        info!("Wire transport server starting on stdin/stdout");

        let mut reader = BufReader::new(&self.stdin);

        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) => {
                    info!("Wire transport: stdin closed, shutting down");
                    break;
                }
                Ok(_) => {
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }

                    let request: JsonRpcRequest = match serde_json::from_str(line) {
                        Ok(req) => req,
                        Err(e) => {
                            error!("Failed to parse JSON-RPC request: {}", e);
                            let response = JsonRpcResponse {
                                jsonrpc: "2.0".to_string(),
                                id: serde_json::Value::Null,
                                result: None,
                                error: Some(WireError {
                                    code: -32700,
                                    message: format!("Parse error: {}", e),
                                    data: None,
                                }),
                            };
                            if let Err(e) = writeln!(
                                self.stdout,
                                "{}",
                                serde_json::to_string(&response).unwrap()
                            ) {
                                error!("Failed to write error response: {}", e);
                            }
                            continue;
                        }
                    };

                    debug!("Received JSON-RPC request: method={}", request.method);

                    let response = handler(request);

                    let response_json = serde_json::to_string(&response)
                        .map_err(|e| format!("Failed to serialize response: {}", e))?;

                    writeln!(self.stdout, "{}", response_json)
                        .map_err(|e| format!("Failed to write response: {}", e))?;

                    self.stdout
                        .flush()
                        .map_err(|e| format!("Failed to flush stdout: {}", e))?;
                }
                Err(e) => {
                    error!("Failed to read from stdin: {}", e);
                    break;
                }
            }
        }

        Ok(())
    }

    /// Get the request sender channel.
    pub fn request_sender(&self) -> mpsc::UnboundedSender<JsonRpcRequest> {
        self.request_sender.clone()
    }
}

impl Default for WireTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for WireTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WireTransport").finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol_schemas::{JsonRpcRequest, JsonRpcResponse, WireError};

    #[test]
    fn test_wire_transport_serialize_request() {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "test/method".to_string(),
            params: Some(serde_json::json!({"key": "value"})),
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("test/method"));
        assert!(json.contains("2.0"));
    }

    #[test]
    fn test_wire_transport_deserialize_request() {
        let json = r#"{"jsonrpc":"2.0","id":1,"method":"test","params":{"foo":"bar"}}"#;
        let request: JsonRpcRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.method, "test");
        assert_eq!(request.jsonrpc, "2.0");
        assert_eq!(request.id, serde_json::json!(1));
    }

    #[test]
    fn test_wire_transport_serialize_response_success() {
        let response = JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            result: Some(serde_json::json!({"key": "value"})),
            error: None,
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("2.0"));
        assert!(json.contains("result"));
        // Check that error field is null or absent, not an object
        if json.contains("\"error\":") {
            // If error key exists, value should be null
            assert!(json.contains("\"error\":null") || json.contains("\"error\": null"));
        }
    }

    #[test]
    fn test_wire_transport_serialize_response_error() {
        let response = JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            result: None,
            error: Some(WireError {
                code: -32600,
                message: "Invalid request".to_string(),
                data: None,
            }),
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("2.0"));
        assert!(json.contains("error"));
        assert!(json.contains("Invalid request"));
    }

    #[test]
    fn test_wire_transport_notification_serialize() {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::Value::Null,
            method: "notification".to_string(),
            params: None,
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("notification"));
        assert!(json.contains("null")); // id is null for notifications
    }

    #[test]
    fn test_wire_transport_batch_request_serialize() {
        let requests = vec![
            JsonRpcRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(1),
                method: "method1".to_string(),
                params: None,
            },
            JsonRpcRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(2),
                method: "method2".to_string(),
                params: Some(serde_json::json!({"foo": "bar"})),
            },
        ];

        let json = serde_json::to_string(&requests).unwrap();
        assert!(json.contains("method1"));
        assert!(json.contains("method2"));
        assert!(json.contains("foo"));
    }

    #[test]
    fn test_wire_transport_debug() {
        let transport = WireTransport::new();
        assert!(format!("{:?}", transport).contains("WireTransport"));
    }
}
