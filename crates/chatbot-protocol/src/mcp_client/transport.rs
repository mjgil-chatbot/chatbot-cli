use crate::error::{Error, Result};
use crate::mcp_types::*;
use serde_json::Value;
use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Arc;
use tokio::sync::Mutex;

/// Trait for MCP transports
pub trait McpTransport: Send + Sync {
    fn send(
        &self,
        request: McpJsonrpcRequest,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<McpJsonrpcResponse>> + Send + '_>>;
    fn send_notification(
        &self,
        notification: McpJsonrpcNotification,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>>;
}

/// Stdio transport implementation
pub struct StdioTransport;

impl StdioTransport {
    pub fn new(_program: &str, _args: &[String]) -> Result<Self> {
        Ok(Self)
    }
}

impl McpTransport for StdioTransport {
    fn send(
        &self,
        request: McpJsonrpcRequest,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<McpJsonrpcResponse>> + Send>> {
        Box::pin(async move {
            Ok(McpJsonrpcResponse {
                jsonrpc: "2.0".to_string(),
                id: request.id,
                result: None,
                error: None,
            })
        })
    }

    fn send_notification(
        &self,
        _notification: McpJsonrpcNotification,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<()>> + Send>> {
        Box::pin(async move { Ok(()) })
    }
}

/// HTTP transport implementation
pub struct HttpTransport {
    url: String,
    client: reqwest::Client,
    headers: HashMap<String, String>,
    timeout_secs: Option<u64>,
}

impl HttpTransport {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.to_string(),
            client: reqwest::Client::new(),
            headers: HashMap::new(),
            timeout_secs: Some(30),
        }
    }

    pub fn with_headers(mut self, headers: HashMap<String, String>) -> Self {
        self.headers = headers;
        self
    }

    pub fn with_timeout(mut self, secs: u64) -> Self {
        self.timeout_secs = Some(secs);
        self
    }

    pub fn with_no_timeout(mut self) -> Self {
        self.timeout_secs = None;
        self
    }
}

impl McpTransport for HttpTransport {
    fn send(
        &self,
        request: McpJsonrpcRequest,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<McpJsonrpcResponse>> + Send>> {
        let url = self.url.clone();
        let client = self.client.clone();
        let headers = self.headers.clone();
        let timeout = self.timeout_secs;
        Box::pin(async move {
            let mut req_builder = client.post(&url);

            if let Some(timeout_secs) = timeout {
                req_builder = req_builder.timeout(std::time::Duration::from_secs(timeout_secs));
            }

            for (key, value) in headers {
                req_builder = req_builder.header(&key, &value);
            }

            let response = req_builder
                .json(&request)
                .send()
                .await
                .map_err(|e| Error::Protocol(format!("HTTP request failed: {}", e)))?;

            let mcp_response: McpJsonrpcResponse = response
                .json()
                .await
                .map_err(|e| Error::Protocol(format!("Failed to parse response: {}", e)))?;

            Ok(mcp_response)
        })
    }

    fn send_notification(
        &self,
        _notification: McpJsonrpcNotification,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<()>> + Send>> {
        Box::pin(async move { Ok(()) })
    }
}

/// SSE transport implementation
pub struct SseTransport {
    url: String,
    client: reqwest::Client,
    headers: HashMap<String, String>,
    max_retries: u32,
    retry_delay_ms: u64,
    backoff_multiplier: f64,
}

impl SseTransport {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.to_string(),
            client: reqwest::Client::new(),
            headers: HashMap::new(),
            max_retries: 3,
            retry_delay_ms: 1000,
            backoff_multiplier: 2.0,
        }
    }

    pub fn with_headers(mut self, headers: HashMap<String, String>) -> Self {
        self.headers = headers;
        self
    }

    pub fn with_retry(mut self, max_retries: u32, initial_delay_ms: u64) -> Self {
        self.max_retries = max_retries;
        self.retry_delay_ms = initial_delay_ms;
        self
    }

    pub fn with_backoff_multiplier(mut self, multiplier: f64) -> Self {
        self.backoff_multiplier = multiplier;
        self
    }

    fn calculate_retry_delay(&self, attempt: u32) -> u64 {
        (self.retry_delay_ms as f64 * self.backoff_multiplier.powi(attempt as i32)) as u64
    }
}

impl McpTransport for SseTransport {
    fn send(
        &self,
        request: McpJsonrpcRequest,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<McpJsonrpcResponse>> + Send + '_>> {
        let url = self.url.clone();
        let client = self.client.clone();
        let headers = self.headers.clone();
        let max_retries = self.max_retries;
        let retry_delay_ms = self.retry_delay_ms;
        let backoff_multiplier = self.backoff_multiplier;
        Box::pin(async move {
            let mut attempt = 0;
            let mut last_error = None;

            while attempt <= max_retries {
                let result = async {
                    let mut req_builder = client.post(&url);
                    for (key, value) in &headers {
                        req_builder = req_builder.header(key, value);
                    }
                    req_builder
                        .json(&request)
                        .send()
                        .await
                        .map_err(|e| Error::Protocol(format!("SSE request failed: {}", e)))
                }
                .await;

                match result {
                    Ok(response) => {
                        let mcp_response: McpJsonrpcResponse =
                            response.json().await.map_err(|e| {
                                Error::Protocol(format!("Failed to parse SSE response: {}", e))
                            })?;
                        return Ok(mcp_response);
                    }
                    Err(e) => {
                        last_error = Some(e);
                        if attempt < max_retries {
                            let delay = (retry_delay_ms as f64
                                * backoff_multiplier.powi(attempt as i32))
                                as u64;
                            tokio::time::sleep(tokio::time::Duration::from_millis(delay)).await;
                        }
                        attempt += 1;
                    }
                }
            }

            Err(last_error.unwrap_or(Error::Protocol(
                "SSE request failed after retries".to_string(),
            )))
        })
    }

    fn send_notification(
        &self,
        _notification: McpJsonrpcNotification,
    ) -> Pin<Box<dyn std::future::Future<Output = Result<()>> + Send>> {
        Box::pin(async move { Ok(()) })
    }
}

/// Streaming SSE transport for handling server-sent events
pub struct StreamingSseTransport {
    url: String,
    client: reqwest::Client,
    headers: HashMap<String, String>,
    timeout_secs: Option<u64>,
}

impl StreamingSseTransport {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.to_string(),
            client: reqwest::Client::new(),
            headers: HashMap::new(),
            timeout_secs: Some(30),
        }
    }

    pub fn with_headers(mut self, headers: HashMap<String, String>) -> Self {
        self.headers = headers;
        self
    }

    pub fn with_timeout(mut self, secs: u64) -> Self {
        self.timeout_secs = Some(secs);
        self
    }

    pub fn with_no_timeout(mut self) -> Self {
        self.timeout_secs = None;
        self
    }

    pub async fn stream_request(&self, request: McpJsonrpcRequest) -> Result<StreamingResponse> {
        let mut req_builder = self.client.post(&self.url);

        if let Some(timeout_secs) = self.timeout_secs {
            req_builder = req_builder.timeout(std::time::Duration::from_secs(timeout_secs));
        }

        for (key, value) in &self.headers {
            req_builder = req_builder.header(key, value);
        }

        let response = req_builder
            .json(&request)
            .send()
            .await
            .map_err(|e| Error::Protocol(format!("Streaming request failed: {}", e)))?;

        let status = response.status();
        if !status.is_success() {
            return Err(Error::Protocol(format!(
                "Streaming request failed with status: {}",
                status
            )));
        }

        Ok(StreamingResponse { inner: response })
    }
}