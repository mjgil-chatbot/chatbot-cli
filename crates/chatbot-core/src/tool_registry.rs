use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Tool privilege levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolPrivilege {
    /// Tool can be used without any special permissions
    Public,
    /// Tool requires explicit user approval
    Restricted,
    /// Tool is only available in privileged contexts (e.g., admin)
    Privileged,
}

/// Tool schema for registry with enhanced metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
    pub privilege: ToolPrivilege,
    pub source: ToolSource,
    /// Whether the tool is currently enabled/disabled
    pub enabled: bool,
}

/// Source of a tool registration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ToolSource {
    BuiltIn,
    MCP(String),    // server name
    Skill(String),  // skill name
    Plugin(String), // plugin name
}

/// Tool registry for managing available tools with collision handling
#[derive(Debug, Clone, Default)]
pub struct ToolRegistry {
    tools: HashMap<String, ToolSchema>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: HashMap::new(),
        }
    }

    /// Register a tool with collision handling
    /// Returns Ok(()) if registered, Err(String) if collision occurs
    pub fn register(&mut self, schema: ToolSchema) -> Result<(), String> {
        if let Some(existing) = self.tools.get(&schema.name) {
            Err(format!(
                "Tool '{}' already registered by {}",
                schema.name,
                match existing.source {
                    ToolSource::BuiltIn => "built-in".to_string(),
                    ToolSource::MCP(ref s) => format!("MCP server {}", s),
                    ToolSource::Skill(ref s) => format!("skill {}", s),
                    ToolSource::Plugin(ref s) => format!("plugin {}", s),
                }
            ))
        } else {
            self.tools.insert(schema.name.clone(), schema);
            Ok(())
        }
    }

    /// Register a tool, replacing any existing registration (force override)
    pub fn register_force(&mut self, schema: ToolSchema) {
        self.tools.insert(schema.name.clone(), schema);
    }

    pub fn get(&self, name: &str) -> Option<&ToolSchema> {
        self.tools.get(name)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut ToolSchema> {
        self.tools.get_mut(name)
    }

    pub fn list(&self) -> Vec<&ToolSchema> {
        self.tools.values().collect()
    }

    pub fn has_tool(&self, name: &str) -> bool {
        self.tools.contains_key(name)
    }

    pub fn names(&self) -> Vec<&str> {
        self.tools.keys().map(|s| s.as_str()).collect()
    }

    pub fn unregister(&mut self, name: &str) -> bool {
        self.tools.remove(name).is_some()
    }

    /// Register an MCP tool from its definition.
    pub fn register_mcp_tool(
        &mut self,
        server_name: &str,
        tool: &McpToolDefinition,
    ) -> Result<(), String> {
        let schema = ToolSchema {
            name: tool.name.clone(),
            description: tool.description.clone(),
            parameters: tool
                .input_schema
                .as_ref()
                .map(|s| serde_json::to_value(s).unwrap_or_default())
                .unwrap_or_default(),
            privilege: ToolPrivilege::Public, // MCP tools inherit provider privileges
            source: ToolSource::MCP(server_name.to_string()),
            enabled: true,
        };
        self.register(schema)
    }

    /// Register multiple MCP tools from the same server.
    pub fn register_mcp_tools(
        &mut self,
        server_name: &str,
        tools: &[McpToolDefinition],
    ) -> Result<(), String> {
        for tool in tools {
            self.register_mcp_tool(server_name, tool)?;
        }
        Ok(())
    }

    /// Register a skill tool.
    pub fn register_skill_tool(
        &mut self,
        skill_name: &str,
        mut schema: ToolSchema,
    ) -> Result<(), String> {
        schema.source = ToolSource::Skill(skill_name.to_string());
        self.register(schema)
    }

    /// Register a plugin tool.
    pub fn register_plugin_tool(
        &mut self,
        plugin_name: &str,
        mut schema: ToolSchema,
    ) -> Result<(), String> {
        schema.source = ToolSource::Plugin(plugin_name.to_string());
        self.register(schema)
    }

    /// Get tools by source type
    pub fn get_built_in_tools(&self) -> Vec<&ToolSchema> {
        self.tools
            .values()
            .filter(|t| matches!(t.source, ToolSource::BuiltIn))
            .collect()
    }

    pub fn get_mcp_tools(&self, server_name: &str) -> Vec<&ToolSchema> {
        self.tools
            .values()
            .filter(|t| matches!(t.source, ToolSource::MCP(ref s) if s == server_name))
            .collect()
    }

    pub fn get_skill_tools(&self, skill_name: &str) -> Vec<&ToolSchema> {
        self.tools
            .values()
            .filter(|t| matches!(t.source, ToolSource::Skill(ref s) if s == skill_name))
            .collect()
    }

    pub fn get_plugin_tools(&self, plugin_name: &str) -> Vec<&ToolSchema> {
        self.tools
            .values()
            .filter(|t| matches!(t.source, ToolSource::Plugin(ref s) if s == plugin_name))
            .collect()
    }

    /// Check if a tool name would collide with an existing registration
    pub fn would_collide(&self, name: &str) -> bool {
        self.tools.contains_key(name)
    }
}

/// MCP tool definition for registration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolDefinition {
    pub name: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_schema: Option<serde_json::Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tool_registry_register_and_get() {
        let mut registry = ToolRegistry::new();
        let result = registry.register(ToolSchema {
            name: "read_file".to_string(),
            description: "Read a file".to_string(),
            parameters: serde_json::json!({}),
            privilege: ToolPrivilege::Public,
            source: ToolSource::BuiltIn,
            enabled: true,
        });
        assert!(result.is_ok());
        assert!(registry.has_tool("read_file"));
        let schema = registry.get("read_file").unwrap();
        assert_eq!(schema.name, "read_file");
        assert_eq!(schema.description, "Read a file");
        assert_eq!(schema.privilege, ToolPrivilege::Public);
    }

    #[test]
    fn test_tool_registry_collision_handling() {
        let mut registry = ToolRegistry::new();
        // Register first tool
        let result1 = registry.register(ToolSchema {
            name: "test_tool".to_string(),
            description: "First tool".to_string(),
            parameters: serde_json::json!({}),
            privilege: ToolPrivilege::Public,
            source: ToolSource::BuiltIn,
            enabled: true,
        });
        assert!(result1.is_ok());

        // Try to register colliding tool
        let result2 = registry.register(ToolSchema {
            name: "test_tool".to_string(),
            description: "Second tool".to_string(),
            parameters: serde_json::json!({}),
            privilege: ToolPrivilege::Public,
            source: ToolSource::MCP("test-server".to_string()),
            enabled: true,
        });
        let error = result2.expect_err("colliding tool registration should fail");
        assert!(error.contains("already registered"));
        assert!(error.contains("built-in"));
    }

    #[test]
    fn test_tool_registry_force_override() {
        let mut registry = ToolRegistry::new();
        // Register first tool
        registry
            .register(ToolSchema {
                name: "test_tool".to_string(),
                description: "First tool".to_string(),
                parameters: serde_json::json!({}),
                privilege: ToolPrivilege::Public,
                source: ToolSource::BuiltIn,
                enabled: true,
            })
            .unwrap();

        // Force override with second tool
        registry.register_force(ToolSchema {
            name: "test_tool".to_string(),
            description: "Second tool".to_string(),
            parameters: serde_json::json!({}),
            privilege: ToolPrivilege::Restricted,
            source: ToolSource::MCP("test-server".to_string()),
            enabled: false,
        });

        let schema = registry.get("test_tool").unwrap();
        assert_eq!(schema.description, "Second tool");
        assert_eq!(schema.privilege, ToolPrivilege::Restricted);
        assert_eq!(schema.enabled, false);
        match &schema.source {
            ToolSource::MCP(s) => assert_eq!(s, "test-server"),
            _ => panic!("Expected MCP source"),
        }
    }

    #[test]
    fn test_tool_registry_list() {
        let mut registry = ToolRegistry::new();
        registry
            .register(ToolSchema {
                name: "read_file".to_string(),
                description: "Read a file".to_string(),
                parameters: serde_json::json!({}),
                privilege: ToolPrivilege::Public,
                source: ToolSource::BuiltIn,
                enabled: true,
            })
            .unwrap();
        registry
            .register(ToolSchema {
                name: "write_file".to_string(),
                description: "Write a file".to_string(),
                parameters: serde_json::json!({}),
                privilege: ToolPrivilege::Public,
                source: ToolSource::BuiltIn,
                enabled: true,
            })
            .unwrap();
        let tools = registry.list();
        assert_eq!(tools.len(), 2);
    }

    #[test]
    fn test_tool_registry_unregister() {
        let mut registry = ToolRegistry::new();
        registry
            .register(ToolSchema {
                name: "read_file".to_string(),
                description: "Read a file".to_string(),
                parameters: serde_json::json!({}),
                privilege: ToolPrivilege::Public,
                source: ToolSource::BuiltIn,
                enabled: true,
            })
            .unwrap();
        assert!(registry.unregister("read_file"));
        assert!(!registry.has_tool("read_file"));
    }

    #[test]
    fn test_register_mcp_tool() {
        let mut registry = ToolRegistry::new();

        let mcp_tool = McpToolDefinition {
            name: "mcp_read_file".to_string(),
            description: "Read a file via MCP".to_string(),
            input_schema: Some(serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"}
                }
            })),
        };

        let result = registry.register_mcp_tool("test-server", &mcp_tool);
        assert!(result.is_ok());
        assert!(registry.has_tool("mcp_read_file"));
        let schema = registry.get("mcp_read_file").unwrap();
        assert_eq!(schema.name, "mcp_read_file");
        assert_eq!(schema.description, "Read a file via MCP");
        match &schema.source {
            ToolSource::MCP(s) => assert_eq!(s, "test-server"),
            _ => panic!("Expected MCP source"),
        }
    }

    #[test]
    fn test_register_mcp_tools_batch() {
        let mut registry = ToolRegistry::new();

        let tools = vec![
            McpToolDefinition {
                name: "mcp_tool_1".to_string(),
                description: "First MCP tool".to_string(),
                input_schema: Some(serde_json::json!({ "param": "value" })),
            },
            McpToolDefinition {
                name: "mcp_tool_2".to_string(),
                description: "Second MCP tool".to_string(),
                input_schema: None,
            },
        ];

        let result = registry.register_mcp_tools("test-server", &tools);
        assert!(result.is_ok());
        assert!(registry.has_tool("mcp_tool_1"));
        assert!(registry.has_tool("mcp_tool_2"));
        assert_eq!(registry.list().len(), 2);
    }

    #[test]
    fn test_tool_registry_get_by_source() {
        let mut registry = ToolRegistry::new();
        registry
            .register(ToolSchema {
                name: "builtin_tool".to_string(),
                description: "Built-in tool".to_string(),
                parameters: serde_json::json!({}),
                privilege: ToolPrivilege::Public,
                source: ToolSource::BuiltIn,
                enabled: true,
            })
            .unwrap();
        registry
            .register_mcp_tool(
                "mcp-server",
                &McpToolDefinition {
                    name: "mcp_tool".to_string(),
                    description: "MCP tool".to_string(),
                    input_schema: None,
                },
            )
            .unwrap();
        registry
            .register_skill_tool(
                "my-skill",
                ToolSchema {
                    name: "skill_tool".to_string(),
                    description: "Skill tool".to_string(),
                    parameters: serde_json::json!({}),
                    privilege: ToolPrivilege::Public,
                    source: ToolSource::BuiltIn, // will be overridden
                    enabled: true,
                },
            )
            .unwrap();

        let builtins = registry.get_built_in_tools();
        assert_eq!(builtins.len(), 1);
        assert_eq!(builtins[0].name, "builtin_tool");

        let mcps = registry.get_mcp_tools("mcp-server");
        assert_eq!(mcps.len(), 1);
        assert_eq!(mcps[0].name, "mcp_tool");

        let skills = registry.get_skill_tools("my-skill");
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "skill_tool");
        match &skills[0].source {
            ToolSource::Skill(s) => assert_eq!(s, "my-skill"),
            _ => panic!("Expected Skill source"),
        }
    }

    #[test]
    fn test_tool_registry_would_collide() {
        let mut registry = ToolRegistry::new();
        registry
            .register(ToolSchema {
                name: "existing_tool".to_string(),
                description: "Existing tool".to_string(),
                parameters: serde_json::json!({}),
                privilege: ToolPrivilege::Public,
                source: ToolSource::BuiltIn,
                enabled: true,
            })
            .unwrap();

        assert!(registry.would_collide("existing_tool"));
        assert!(!registry.would_collide("new_tool"));
    }
}
