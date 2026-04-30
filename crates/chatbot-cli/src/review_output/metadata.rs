use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewMetadata {
    pub request_id: Option<String>,
    pub session_id: Option<String>,
    pub timestamp: Option<String>,
    pub version: String,
    pub tool_versions: HashMap<String, String>,
    pub custom: HashMap<String, String>,
}

impl ReviewMetadata {
    pub fn new() -> Self {
        Self {
            request_id: None,
            session_id: None,
            timestamp: None,
            version: env!("CARGO_PKG_VERSION").to_string(),
            tool_versions: HashMap::new(),
            custom: HashMap::new(),
        }
    }

    pub fn with_request_id(mut self, id: impl Into<String>) -> Self {
        self.request_id = Some(id.into());
        self
    }

    pub fn with_session_id(mut self, id: impl Into<String>) -> Self {
        self.session_id = Some(id.into());
        self
    }

    pub fn with_timestamp(mut self, ts: impl Into<String>) -> Self {
        self.timestamp = Some(ts.into());
        self
    }

    pub fn with_tool_version(
        mut self,
        tool: impl Into<String>,
        version: impl Into<String>,
    ) -> Self {
        self.tool_versions.insert(tool.into(), version.into());
        self
    }

    pub fn with_custom(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.custom.insert(key.into(), value.into());
        self
    }
}

impl Default for ReviewMetadata {
    fn default() -> Self {
        Self::new()
    }
}
