//! Normalized tool contracts shared by runtime, TUI, and automation.
//!
//! Provides shared request/result structs for tool definitions, tool input schemas,
//! tool call previews, and tool outputs consumed across the system.

use serde::{Deserialize, Serialize};

/// A normalized tool definition exposed to providers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    /// Unique name of the tool.
    pub name: String,
    /// Human-readable description.
    pub description: String,
    /// JSON Schema for the input arguments.
    pub input_schema: ToolInputSchema,
}

impl ToolDefinition {
    /// Create a new tool definition.
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            input_schema: ToolInputSchema::default(),
        }
    }

    /// Set the input schema.
    pub fn with_schema(mut self, schema: ToolInputSchema) -> Self {
        self.input_schema = schema;
        self
    }
}

/// Input schema for a tool.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ToolInputSchema {
    /// JSON Schema type (usually "object").
    #[serde(default)]
    pub type_name: String,
    /// Required properties.
    #[serde(default)]
    pub required: Vec<String>,
    /// Properties with their schemas.
    #[serde(default)]
    pub properties: Vec<ToolProperty>,
}

/// A property in a tool's input schema.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolProperty {
    /// Property name.
    pub name: String,
    /// JSON type (string, number, boolean, object, array).
    #[serde(rename = "type")]
    pub property_type: String,
    /// Human-readable description.
    #[serde(default)]
    pub description: String,
    /// Whether the property is required.
    #[serde(default)]
    pub required: bool,
}

/// A tool call requested by the model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallRequest {
    /// Unique ID for this tool call.
    pub id: String,
    /// Name of the tool to call.
    pub name: String,
    /// Arguments as JSON.
    pub arguments: serde_json::Value,
}

impl ToolCallRequest {
    /// Create a new tool call request.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        arguments: serde_json::Value,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            arguments,
        }
    }

    /// Get an argument by name.
    pub fn get_arg<T: for<'de> Deserialize<'de>>(&self, name: &str) -> Option<T> {
        self.arguments
            .get(name)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
    }
}

/// A preview of a tool call for approval UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallPreview {
    /// Tool call ID.
    pub id: String,
    /// Tool name.
    pub name: String,
    /// Human-readable summary of the arguments.
    pub summary: String,
    /// Risk assessment.
    pub risk: RiskAssessment,
    /// Whether approval is required.
    pub requires_approval: bool,
}

/// Assessment of a tool call's risk level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

impl RiskLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            RiskLevel::Low => "low",
            RiskLevel::Medium => "medium",
            RiskLevel::High => "high",
            RiskLevel::Critical => "critical",
        }
    }
}

impl std::fmt::Display for RiskLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Risk assessment for a tool call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskAssessment {
    /// Overall risk level.
    pub level: RiskLevel,
    /// Specific risk categories triggered.
    #[serde(default)]
    pub categories: Vec<RiskCategory>,
    /// Human-readable explanation.
    #[serde(default)]
    pub explanation: String,
}

impl RiskAssessment {
    /// Create a low-risk assessment.
    pub fn low() -> Self {
        Self {
            level: RiskLevel::Low,
            categories: vec![],
            explanation: String::new(),
        }
    }

    /// Create a high-risk assessment with explanation.
    pub fn high(explanation: impl Into<String>) -> Self {
        Self {
            level: RiskLevel::High,
            categories: vec![RiskCategory::Destructive],
            explanation: explanation.into(),
        }
    }
}

/// Categories of risk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskCategory {
    Destructive,
    NetworkAccess,
    FileWrite,
    ShellExecution,
    EnvironmentModification,
    CredentialAccess,
}

impl RiskCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            RiskCategory::Destructive => "destructive",
            RiskCategory::NetworkAccess => "network_access",
            RiskCategory::FileWrite => "file_write",
            RiskCategory::ShellExecution => "shell_execution",
            RiskCategory::EnvironmentModification => "environment_modification",
            RiskCategory::CredentialAccess => "credential_access",
        }
    }
}

/// Result of a tool execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    /// ID of the tool call this result is for.
    pub tool_call_id: String,
    /// Whether execution succeeded.
    pub success: bool,
    /// Output content (error message if failed).
    pub output: String,
    /// Execution duration in milliseconds.
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

impl ToolResult {
    /// Create a successful result.
    pub fn success(tool_call_id: impl Into<String>, output: impl Into<String>) -> Self {
        Self {
            tool_call_id: tool_call_id.into(),
            success: true,
            output: output.into(),
            duration_ms: None,
        }
    }

    /// Create a failed result.
    pub fn failure(tool_call_id: impl Into<String>, error: impl Into<String>) -> Self {
        Self {
            tool_call_id: tool_call_id.into(),
            success: false,
            output: error.into(),
            duration_ms: None,
        }
    }

    /// Set the duration.
    pub fn with_duration(mut self, ms: u64) -> Self {
        self.duration_ms = Some(ms);
        self
    }
}

/// Normalized tool output consumed by runtime and TUI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolOutput {
    /// Successful execution.
    Success {
        tool_call_id: String,
        content: String,
        duration_ms: Option<u64>,
    },
    /// Failed execution.
    Error {
        tool_call_id: String,
        message: String,
    },
    /// Tool not found.
    NotFound { tool_name: String },
}

impl ToolOutput {
    /// Create a success output.
    pub fn success(tool_call_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self::Success {
            tool_call_id: tool_call_id.into(),
            content: content.into(),
            duration_ms: None,
        }
    }

    /// Create an error output.
    pub fn error(tool_call_id: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Error {
            tool_call_id: tool_call_id.into(),
            message: message.into(),
        }
    }

    /// Check if this is a success.
    pub fn is_success(&self) -> bool {
        matches!(self, Self::Success { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tool_definition_new() {
        let tool = ToolDefinition::new("shell", "Execute a shell command");
        assert_eq!(tool.name, "shell");
        assert_eq!(tool.description, "Execute a shell command");
    }

    #[test]
    fn test_tool_call_request() {
        let args = serde_json::json!({"command": "ls", "cwd": "/tmp"});
        let call = ToolCallRequest::new("tc123", "shell", args);

        assert_eq!(call.id, "tc123");
        assert_eq!(call.name, "shell");
        assert_eq!(call.get_arg::<String>("command"), Some("ls".to_string()));
        assert_eq!(call.get_arg::<String>("cwd"), Some("/tmp".to_string()));
    }

    #[test]
    fn test_tool_call_request_missing_arg() {
        let args = serde_json::json!({"command": "ls"});
        let call = ToolCallRequest::new("tc123", "shell", args);

        assert_eq!(call.get_arg::<String>("missing"), None);
    }

    #[test]
    fn test_risk_level_display() {
        assert_eq!(format!("{}", RiskLevel::Low), "low");
        assert_eq!(format!("{}", RiskLevel::Critical), "critical");
    }

    #[test]
    fn test_risk_assessment_low() {
        let assessment = RiskAssessment::low();
        assert_eq!(assessment.level, RiskLevel::Low);
        assert!(assessment.categories.is_empty());
    }

    #[test]
    fn test_risk_assessment_high() {
        let assessment = RiskAssessment::high("Deletes files");
        assert_eq!(assessment.level, RiskLevel::High);
        assert!(assessment.categories.contains(&RiskCategory::Destructive));
    }

    #[test]
    fn test_tool_result_success() {
        let result = ToolResult::success("tc123", "file.txt created");
        assert!(result.success);
        assert_eq!(result.output, "file.txt created");
    }

    #[test]
    fn test_tool_result_failure() {
        let result = ToolResult::failure("tc123", "Permission denied");
        assert!(!result.success);
        assert_eq!(result.output, "Permission denied");
    }

    #[test]
    fn test_tool_output_success() {
        let output = ToolOutput::success("tc123", "Hello, world!");
        assert!(output.is_success());
    }

    #[test]
    fn test_tool_output_serde() {
        let output = ToolOutput::success("tc123", "data");
        let json = serde_json::to_string(&output).unwrap();
        assert!(json.contains("\"type\":\"success\""));
        assert!(json.contains("tc123"));

        let parsed: ToolOutput = serde_json::from_str(&json).unwrap();
        assert!(parsed.is_success());
    }

    #[test]
    fn test_tool_property_serde() {
        let prop = ToolProperty {
            name: "command".to_string(),
            property_type: "string".to_string(),
            description: "Command to execute".to_string(),
            required: true,
        };

        let json = serde_json::to_string(&prop).unwrap();
        assert!(json.contains("command"));
        assert!(json.contains("string"));
    }

    #[test]
    fn test_risk_category_as_str() {
        assert_eq!(RiskCategory::Destructive.as_str(), "destructive");
        assert_eq!(RiskCategory::NetworkAccess.as_str(), "network_access");
    }
}
