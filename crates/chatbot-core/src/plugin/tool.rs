use crate::tool_registry::ToolSchema;
use serde_json::Value;

/// Tool execution result
#[derive(Debug)]
pub struct ToolExecutionResult {
    pub success: bool,
    pub output: String,
    pub error: Option<String>,
}

/// Marker trait for plugins that provide tools.
pub trait ToolPlugin: super::lifecycle::Plugin {
    /// Get the list of tool names this plugin provides.
    fn tool_names(&self) -> Vec<String>;

    /// Check if this plugin provides a specific tool.
    fn has_tool(&self, name: &str) -> bool {
        self.tool_names().contains(&name.to_string())
    }

    /// Get tool schemas for all tools this plugin provides.
    fn tool_schemas(&self) -> Vec<ToolSchema>;

    /// Execute a tool by name with the given arguments.
    fn execute_tool(
        &self,
        tool_name: &str,
        arguments: Value,
    ) -> super::error::PluginResult<ToolExecutionResult>;

    /// Check if a tool execution is permitted given a permission profile.
    fn check_tool_permission(
        &self,
        tool_name: &str,
        permission_profile: &str,
    ) -> super::error::PluginResult<()>;
}
