//! MCP schema translation.
//!
//! Translates between MCP schema formats and internal tool representations.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Result;

/// Input schema definition from MCP.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputSchema {
    /// Schema type.
    #[serde(rename = "type")]
    pub type_: String,
    /// Schema properties.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<Value>,
    /// Required fields.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<Vec<String>>,
}

/// Tool definition from MCP server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolDefinition {
    /// Tool name.
    pub name: String,
    /// Tool description.
    pub description: String,
    /// Input schema.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_schema: Option<InputSchema>,
}

/// Translates MCP schemas to internal tool representations.
pub struct SchemaTranslator;

impl SchemaTranslator {
    /// Translate an MCP tool definition to internal format.
    pub fn translate_tool(tool: &McpToolDefinition) -> Result<InternalToolDefinition> {
        Ok(InternalToolDefinition {
            name: tool.name.clone(),
            description: tool.description.clone(),
            input_schema: tool.input_schema.clone(),
        })
    }

    /// Translate a list of MCP tools.
    pub fn translate_tools(tools: &[McpToolDefinition]) -> Vec<InternalToolDefinition> {
        tools
            .iter()
            .filter_map(|t| Self::translate_tool(t).ok())
            .collect()
    }

    /// Validate that a schema is well-formed.
    pub fn validate_schema(schema: &InputSchema) -> bool {
        schema.type_ == "object"
    }
}

/// Internal tool definition (simplified representation).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InternalToolDefinition {
    /// Tool name.
    pub name: String,
    /// Tool description.
    pub description: String,
    /// Input schema.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_schema: Option<InputSchema>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_translate_tool() {
        let mcp_tool = McpToolDefinition {
            name: "ReadFile".to_string(),
            description: "Read contents of a file".to_string(),
            input_schema: Some(InputSchema {
                type_: "object".to_string(),
                properties: Some(serde_json::json!({
                    "path": {
                        "type": "string"
                    }
                })),
                required: Some(vec!["path".to_string()]),
            }),
        };

        let internal = SchemaTranslator::translate_tool(&mcp_tool).unwrap();
        assert_eq!(internal.name, "ReadFile");
        assert_eq!(internal.description, "Read contents of a file");
    }

    #[test]
    fn test_translate_multiple_tools() {
        let tools = vec![
            McpToolDefinition {
                name: "Tool1".to_string(),
                description: "First tool".to_string(),
                input_schema: None,
            },
            McpToolDefinition {
                name: "Tool2".to_string(),
                description: "Second tool".to_string(),
                input_schema: None,
            },
        ];

        let translated = SchemaTranslator::translate_tools(&tools);
        assert_eq!(translated.len(), 2);
        assert_eq!(translated[0].name, "Tool1");
        assert_eq!(translated[1].name, "Tool2");
    }

    #[test]
    fn test_validate_schema_valid() {
        let schema = InputSchema {
            type_: "object".to_string(),
            properties: None,
            required: None,
        };
        assert!(SchemaTranslator::validate_schema(&schema));
    }

    #[test]
    fn test_validate_schema_invalid() {
        let schema = InputSchema {
            type_: "string".to_string(), // invalid - should be "object"
            properties: None,
            required: None,
        };
        assert!(!SchemaTranslator::validate_schema(&schema));
    }
}
