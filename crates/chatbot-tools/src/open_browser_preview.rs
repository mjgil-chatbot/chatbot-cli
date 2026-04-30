use crate::error::{Error, Result};
use chatbot_context::WorkspaceInfo;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenBrowserPreviewOptions {
    pub url: String,
    pub browser: Option<String>,
    pub background: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenBrowserPreviewResult {
    pub success: bool,
    pub url: String,
    pub browser: Option<String>,
    pub error: Option<String>,
}

pub struct OpenBrowserPreviewTool {
    workspace_root: Option<PathBuf>,
    default_browser: Option<String>,
    allowed_schemes: Vec<String>,
}

impl OpenBrowserPreviewTool {
    pub fn new() -> Self {
        Self {
            workspace_root: None,
            default_browser: None,
            allowed_schemes: vec!["http".to_string(), "https".to_string(), "file".to_string()],
        }
    }

    pub fn with_workspace(mut self, workspace_info: &WorkspaceInfo) -> Self {
        if let Some(root) = workspace_info.primary_root() {
            self.workspace_root = Some(root.path.clone());
        }
        self
    }

    pub fn with_default_browser(mut self, browser: String) -> Self {
        self.default_browser = Some(browser);
        self
    }

    pub fn with_allowed_schemes(mut self, schemes: Vec<String>) -> Self {
        self.allowed_schemes = schemes;
        self
    }

    pub fn open_browser_preview(
        &self,
        options: &OpenBrowserPreviewOptions,
    ) -> Result<OpenBrowserPreviewResult> {
        let parsed_url = url::Url::parse(&options.url)
            .map_err(|e| Error::IoError(format!("Invalid URL: {}", e)))?;

        let scheme = parsed_url.scheme();

        if !self.allowed_schemes.iter().any(|s| s == scheme) {
            return Ok(OpenBrowserPreviewResult {
                success: false,
                url: options.url.clone(),
                browser: None,
                error: Some(format!("URL scheme '{}' is not allowed", scheme)),
            });
        }

        if scheme == "file" {
            if let Some(ref root) = self.workspace_root {
                let path = parsed_url
                    .to_file_path()
                    .map_err(|_| Error::IoError("Invalid file URL".to_string()))?;
                if !path.starts_with(root) {
                    return Ok(OpenBrowserPreviewResult {
                        success: false,
                        url: options.url.clone(),
                        browser: None,
                        error: Some(
                            Error::OutsideWorkspace(path.to_string_lossy().to_string()).to_string(),
                        ),
                    });
                }
            }
        }

        if scheme == "http" || scheme == "https" {
            let host = parsed_url.host_str().unwrap_or("");
            if host == "localhost"
                || host.starts_with("127.")
                || host.starts_with("192.168.")
                || host.starts_with("10.")
                || host == "0.0.0.0"
            {
            } else {
                return Ok(OpenBrowserPreviewResult {
                    success: false,
                    url: options.url.clone(),
                    browser: None,
                    error: Some("Only localhost URLs are allowed for security".to_string()),
                });
            }
        }

        let browser = options
            .browser
            .as_ref()
            .or(self.default_browser.as_ref())
            .map(|s| s.as_str())
            .unwrap_or("");

        let open_result = opener::open(&options.url);

        match open_result {
            Ok(()) => Ok(OpenBrowserPreviewResult {
                success: true,
                url: options.url.clone(),
                browser: Some(browser.to_string()),
                error: None,
            }),
            Err(e) => Ok(OpenBrowserPreviewResult {
                success: false,
                url: options.url.clone(),
                browser: Some(browser.to_string()),
                error: Some(format!("Failed to open browser: {}", e)),
            }),
        }
    }
}

impl Default for OpenBrowserPreviewTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_open_browser_preview_tool_new() {
        let tool = OpenBrowserPreviewTool::new();
        assert!(tool.default_browser.is_none());
    }

    #[test]
    fn test_open_browser_preview_invalid_url() {
        let tool = OpenBrowserPreviewTool::new();
        let result = tool.open_browser_preview(&OpenBrowserPreviewOptions {
            url: "not-a-url".to_string(),
            browser: None,
            background: false,
        });
        assert!(result.is_err());
    }

    #[test]
    fn test_open_browser_preview_external_url_denied() {
        let tool = OpenBrowserPreviewTool::new();
        let result = tool
            .open_browser_preview(&OpenBrowserPreviewOptions {
                url: "https://example.com/page".to_string(),
                browser: None,
                background: false,
            })
            .unwrap();
        assert!(!result.success);
        assert!(result.error.is_some());
    }

    #[test]
    fn test_open_browser_preview_localhost_options_valid() {
        let options = OpenBrowserPreviewOptions {
            url: "http://localhost:8080".to_string(),
            browser: None,
            background: false,
        };
        assert!(!options.url.is_empty(), "URL should not be empty");
        assert!(options.url.starts_with("http"), "URL should be http/https");
    }

    #[test]
    fn test_open_browser_preview_file_scheme_options_valid() {
        let options = OpenBrowserPreviewOptions {
            url: "file:///tmp/test.txt".to_string(),
            browser: None,
            background: false,
        };
        assert!(
            options.url.starts_with("file://"),
            "URL should start with file://"
        );
        assert!(
            options.url.len() > "file://".len(),
            "file URL should have a path"
        );
    }
}
