use crate::error::{Error, Result};
use chatbot_context::WorkspaceInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebFetchOptions {
    pub url: String,
    pub method: Option<String>,
    pub headers: Option<HashMap<String, String>>,
    pub body: Option<String>,
    pub timeout_secs: Option<u64>,
    pub max_size_bytes: Option<usize>,
    pub allowed_domains: Option<Vec<String>>,
    pub blocked_domains: Option<Vec<String>>,
    pub content_type_filter: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebFetchResult {
    pub success: bool,
    pub status_code: Option<u32>,
    pub headers: HashMap<String, String>,
    pub content_type: Option<String>,
    pub content_length: Option<usize>,
    pub body: String,
    pub url: String,
    pub error: Option<String>,
}

pub struct WebFetchTool {
    workspace_root: Option<std::path::PathBuf>,
    default_timeout: u64,
    default_max_size: usize,
    allowed_domains: Vec<String>,
    blocked_domains: Vec<String>,
}

impl WebFetchTool {
    pub fn new() -> Self {
        Self {
            workspace_root: None,
            default_timeout: 30,
            default_max_size: 10 * 1024 * 1024,
            allowed_domains: vec![],
            blocked_domains: vec![],
        }
    }

    pub fn with_workspace(mut self, workspace_info: &WorkspaceInfo) -> Self {
        if let Some(root) = workspace_info.primary_root() {
            self.workspace_root = Some(root.path.clone());
        }
        self
    }

    pub fn with_timeout(mut self, seconds: u64) -> Self {
        self.default_timeout = seconds;
        self
    }

    pub fn with_max_size(mut self, bytes: usize) -> Self {
        self.default_max_size = bytes;
        self
    }

    pub fn with_allowed_domains(mut self, domains: Vec<String>) -> Self {
        self.allowed_domains = domains;
        self
    }

    pub fn with_blocked_domains(mut self, domains: Vec<String>) -> Self {
        self.blocked_domains = domains;
        self
    }

    pub fn web_fetch(&self, options: &WebFetchOptions) -> Result<WebFetchResult> {
        let parsed_url = url::Url::parse(&options.url)
            .map_err(|e| Error::IoError(format!("Invalid URL: {}", e)))?;

        let domain = parsed_url.domain().unwrap_or("");

        if !self.blocked_domains.is_empty()
            && self.blocked_domains.iter().any(|d| domain.contains(d))
        {
            return Ok(WebFetchResult {
                success: false,
                status_code: None,
                headers: HashMap::new(),
                content_type: None,
                content_length: None,
                body: String::new(),
                url: options.url.clone(),
                error: Some(format!("Domain '{}' is blocked", domain)),
            });
        }

        if !self.allowed_domains.is_empty()
            && !self.allowed_domains.iter().any(|d| domain.contains(d))
        {
            return Ok(WebFetchResult {
                success: false,
                status_code: None,
                headers: HashMap::new(),
                content_type: None,
                content_length: None,
                body: String::new(),
                url: options.url.clone(),
                error: Some(format!("Domain '{}' is not in allowlist", domain)),
            });
        }

        if domain.is_empty() {
            return Err(Error::IoError("Invalid URL: no domain found".to_string()));
        }

        let timeout =
            std::time::Duration::from_secs(options.timeout_secs.unwrap_or(self.default_timeout));
        let max_size = options.max_size_bytes.unwrap_or(self.default_max_size);

        let client = reqwest::blocking::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|e| Error::IoError(format!("Failed to create HTTP client: {}", e)))?;

        let method = options
            .method
            .as_ref()
            .map(|m| m.to_uppercase())
            .unwrap_or_else(|| "GET".to_string());

        let mut request_builder = match method.as_str() {
            "GET" => client.get(&options.url),
            "POST" => client.post(&options.url),
            "HEAD" => client.head(&options.url),
            _ => {
                return Err(Error::IoError(format!(
                    "Unsupported HTTP method: {}",
                    method
                )));
            }
        };

        if let Some(ref headers) = options.headers {
            for (key, value) in headers {
                request_builder = request_builder.header(key, value);
            }
        }

        if let Some(ref body) = options.body {
            request_builder = request_builder.body(body.clone());
        }

        let response = request_builder
            .send()
            .map_err(|e| Error::IoError(format!("Request failed: {}", e)))?;

        let status = response.status();
        let status_code = u32::from(status.as_u16());

        let response_headers: HashMap<String, String> = response
            .headers()
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
            .collect();

        let content_type = response_headers.get("content-type").cloned();
        let _content_length: Option<usize> = response_headers
            .get("content-length")
            .and_then(|v| v.parse().ok());

        let body = response
            .text()
            .map_err(|e| Error::IoError(format!("Failed to read response body: {}", e)))?;

        if body.len() > max_size {
            return Ok(WebFetchResult {
                success: false,
                status_code: Some(status_code),
                headers: response_headers,
                content_type: content_type.clone(),
                content_length: Some(body.len()),
                body: String::new(),
                url: options.url.clone(),
                error: Some(format!(
                    "Response body exceeds max size of {} bytes",
                    max_size
                )),
            });
        }

        if let Some(ref filter) = options.content_type_filter {
            if let Some(ref ct) = content_type {
                let ct_lower = ct.to_lowercase();
                if !filter.iter().any(|f| ct_lower.contains(&f.to_lowercase())) {
                    return Ok(WebFetchResult {
                        success: false,
                        status_code: Some(status_code),
                        headers: response_headers,
                        content_type: Some(ct.clone()),
                        content_length: Some(body.len()),
                        body: String::new(),
                        url: options.url.clone(),
                        error: Some(format!("Content type '{}' is not allowed", ct)),
                    });
                }
            }
        }

        Ok(WebFetchResult {
            success: status.is_success(),
            status_code: Some(status_code),
            headers: response_headers,
            content_type,
            content_length: Some(body.len()),
            body,
            url: options.url.clone(),
            error: (!status.is_success()).then(|| format!("HTTP {status}")),
        })
    }
}

impl Default for WebFetchTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn fetch_reports_http_status_and_keeps_the_response_body() {
        for (status, success) in [
            ("200 OK", true),
            ("403 Forbidden", false),
            ("404 Not Found", false),
        ] {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = std::thread::spawn(move || {
                let (mut connection, _) = listener.accept().unwrap();
                let mut request = [0; 4096];
                assert_ne!(connection.read(&mut request).unwrap(), 0);
                write!(
                    connection,
                    "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: 4\r\nConnection: close\r\n\r\ntest"
                )
                .unwrap();
            });
            let options = serde_json::from_value(serde_json::json!({
                "url": format!("http://localhost:{port}/"),
                "timeout_secs": 5
            }))
            .unwrap();
            let result = WebFetchTool::new().web_fetch(&options).unwrap();
            server.join().unwrap();
            assert_eq!(result.status_code, Some(status[..3].parse().unwrap()));
            assert_eq!(result.body, "test");
            assert_eq!(result.success, success, "{status}");
            assert_eq!(result.error.is_none(), success, "{status}");
        }
    }

    #[test]
    fn test_web_fetch_tool_new() {
        let tool = WebFetchTool::new();
        assert_eq!(tool.default_timeout, 30);
        assert_eq!(tool.default_max_size, 10 * 1024 * 1024);
    }

    #[test]
    fn test_web_fetch_invalid_url() {
        let tool = WebFetchTool::new();
        let result = tool.web_fetch(&WebFetchOptions {
            url: "not-a-url".to_string(),
            method: None,
            headers: None,
            body: None,
            timeout_secs: None,
            max_size_bytes: None,
            allowed_domains: None,
            blocked_domains: None,
            content_type_filter: None,
        });
        assert!(result.is_err());
    }

    #[test]
    fn test_web_fetch_blocked_domain() {
        let tool = WebFetchTool::new().with_blocked_domains(vec!["blocked.com".to_string()]);
        let result = tool
            .web_fetch(&WebFetchOptions {
                url: "https://blocked.com/page".to_string(),
                method: None,
                headers: None,
                body: None,
                timeout_secs: None,
                max_size_bytes: None,
                allowed_domains: None,
                blocked_domains: None,
                content_type_filter: None,
            })
            .unwrap();
        assert!(!result.success);
        assert!(result.error.is_some());
    }

    #[test]
    fn test_web_fetch_unauthorized_domain() {
        let tool = WebFetchTool::new().with_allowed_domains(vec!["allowed.com".to_string()]);
        let result = tool
            .web_fetch(&WebFetchOptions {
                url: "https://other.com/page".to_string(),
                method: None,
                headers: None,
                body: None,
                timeout_secs: None,
                max_size_bytes: None,
                allowed_domains: None,
                blocked_domains: None,
                content_type_filter: None,
            })
            .unwrap();
        assert!(!result.success);
        assert!(result.error.is_some());
    }

    #[test]
    fn test_web_fetch_with_allowed_domains() {
        let tool = WebFetchTool::new()
            .with_allowed_domains(vec!["example.com".to_string()])
            .with_blocked_domains(vec!["evil.com".to_string()]);

        // Verify tool can be configured
        assert_eq!(tool.allowed_domains.len(), 1);
        assert_eq!(tool.blocked_domains.len(), 1);
    }
}
