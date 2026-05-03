//! MCP integration tests.
//!
//! Tests the integration between MCP components including tool discovery,
//! tool routing, resource templates, and prompt templates.

#[cfg(test)]
mod tests {
    use crate::{
        McpDispatcher, McpResponse, PromptRenderer, PromptTemplate, ResourceTemplate, ResourceUri,
    };
    use std::collections::HashMap;

    #[test]
    fn test_mcp_tool_discovery_integration() {
        // Simulate discovering MCP tools from a server response
        let tools_response = serde_json::json!({
            "tools": [
                {
                    "name": "read_file",
                    "description": "Read file contents",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "path": {"type": "string"}
                        },
                        "required": ["path"]
                    }
                },
                {
                    "name": "write_file",
                    "description": "Write content to file",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "path": {"type": "string"},
                            "content": {"type": "string"}
                        },
                        "required": ["path", "content"]
                    }
                }
            ]
        });

        // Verify the response structure
        assert!(tools_response.get("tools").is_some());
        let tools = tools_response["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0]["name"], "read_file");
        assert_eq!(tools[1]["name"], "write_file");
    }

    #[test]
    fn test_mcp_tool_call_round_trip() {
        let dispatcher = McpDispatcher::new("test-server");

        // Build a tool call request
        let args = serde_json::json!({
            "path": "/tmp/test.txt"
        });
        let request = dispatcher.build_tool_request("ReadFile", &args);

        // Verify request structure
        assert_eq!(request.method, "tools/call");
        assert!(request.params.is_some());
        let params = request.params.as_ref().unwrap();
        assert_eq!(params["name"], "ReadFile");
        assert_eq!(params["arguments"]["path"], "/tmp/test.txt");

        // Simulate response parsing
        let response_json = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": {
                "content": "Hello, World!"
            }
        });

        let response: McpResponse = serde_json::from_value(response_json).unwrap();
        let result = dispatcher.parse_response(&response);
        assert!(result.is_ok());
        let parsed_result = result.unwrap();
        assert_eq!(parsed_result["content"], "Hello, World!");
    }

    #[test]
    fn test_mcp_tool_call_error_handling() {
        let dispatcher = McpDispatcher::new("test-server");

        // Simulate an error response
        let error_response = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "error": {
                "code": -32600,
                "message": "Invalid request"
            }
        });

        let response: McpResponse = serde_json::from_value(error_response).unwrap();
        let result = dispatcher.parse_response(&response);
        assert!(result.is_err());
    }

    #[test]
    fn test_mcp_resource_access() {
        // Test resource template resolution for MCP resource access
        let template = ResourceTemplate::parse("file://{workspace}/src/{file}").unwrap();

        let vars: HashMap<String, String> = [
            ("workspace".to_string(), "/home/user".to_string()),
            ("file".to_string(), "main.rs".to_string()),
        ]
        .into_iter()
        .collect();

        let resolved = template.substitute(&vars).unwrap();
        assert_eq!(resolved, "file:///home/user/src/main.rs");
    }

    #[test]
    fn test_mcp_resource_uri_with_context() {
        // Test ResourceUri with context for MCP resource access
        let uri = ResourceUri::new("file://{workspace}/data/{filename}");

        assert!(uri.is_template());

        let mut vars: HashMap<String, String> = HashMap::new();
        vars.insert("workspace".to_string(), "/project".to_string());
        vars.insert("filename".to_string(), "config.json".to_string());

        let resolved = uri.resolve(&vars).unwrap();
        assert_eq!(resolved, "file:///project/data/config.json");
    }

    #[test]
    fn test_mcp_prompt_template_rendering() {
        // Test prompt template integration with MCP
        let template = PromptTemplate::parse(
            "code_review",
            "Code review prompt",
            "Review the following {language} code:\n```{language}\n{code}\n```\nIssues found: {issue_count}"
        ).unwrap();

        let vars: HashMap<String, String> = [
            ("language".to_string(), "rust".to_string()),
            ("code".to_string(), "fn main() {}".to_string()),
            ("issue_count".to_string(), "0".to_string()),
        ]
        .into_iter()
        .collect();

        let rendered = template.render(&vars).unwrap();
        assert!(rendered.contains("rust"));
        assert!(rendered.contains("fn main() {}"));
    }

    #[test]
    fn test_mcp_prompt_renderer_integration() {
        // Test PromptRenderer with MCP-style templates
        let greet_template = PromptTemplate::parse(
            "greet",
            "Greeting template",
            "Hello, {name}! You have {count} messages.",
        )
        .unwrap();

        let renderer = PromptRenderer::new()
            .register_template(greet_template)
            .with_default("name", "User");

        // Render without providing count - should fail (no default)
        let vars: HashMap<String, String> = HashMap::new();
        let result = renderer.render("greet", &vars);
        assert!(result.is_err()); // Missing count

        // Render with count provided
        let mut vars_with_count: HashMap<String, String> = HashMap::new();
        vars_with_count.insert("count".to_string(), "5".to_string());
        let result = renderer.render("greet", &vars_with_count).unwrap();
        assert_eq!(result, "Hello, User! You have 5 messages.");
    }

    #[test]
    fn test_mcp_dispatcher_request_format() {
        let dispatcher = McpDispatcher::new("context7-mcp");

        // Build a complex tool call
        let args = serde_json::json!({
            "query": "What is Rust?",
            "filter": {
                "type": "documentation"
            }
        });

        let request = dispatcher.build_tool_request("search", &args);

        // Verify JSON-RPC format
        assert_eq!(request.jsonrpc, "2.0");
        assert_eq!(request.method, "tools/call");
        assert!(request.params.is_some());
        assert!(request.id.is_some());
    }

    #[test]
    fn test_mcp_multiple_tool_calls_sequence() {
        // Simulate multiple sequential tool calls
        let dispatcher = McpDispatcher::new("test-server");

        let tools = ["ReadFile", "WriteFile", "ListDir"];
        let mut results = Vec::new();

        for (i, tool_name) in tools.iter().enumerate() {
            let args = serde_json::json!({"index": i});
            let _request = dispatcher.build_tool_request(tool_name, &args);

            // Simulate successful response
            let response = McpResponse {
                jsonrpc: "2.0".to_string(),
                result: Some(serde_json::json!({"status": "ok", "tool": tool_name})),
                error: None,
                id: Some(serde_json::json!(i as i64)),
            };

            let result = dispatcher.parse_response(&response).unwrap();
            results.push(result);
        }

        assert_eq!(results.len(), 3);
        assert_eq!(results[0]["tool"], "ReadFile");
        assert_eq!(results[1]["tool"], "WriteFile");
        assert_eq!(results[2]["tool"], "ListDir");
    }

    #[test]
    fn test_mcp_resource_template_caching() {
        // Test that templates can be created and used multiple times
        let templates: Vec<ResourceTemplate> = vec![
            ResourceTemplate::parse("file://{workspace}/src/{file}").unwrap(),
            ResourceTemplate::parse("https://api.example.com/{version}/users/{id}").unwrap(),
        ];

        // Use first template twice
        let vars1: HashMap<String, String> = [
            ("workspace".to_string(), "/home".to_string()),
            ("file".to_string(), "mod.rs".to_string()),
        ]
        .into_iter()
        .collect();

        let vars2: HashMap<String, String> = [
            ("workspace".to_string(), "/project".to_string()),
            ("file".to_string(), "lib.rs".to_string()),
        ]
        .into_iter()
        .collect();

        let result1 = templates[0].substitute(&vars1).unwrap();
        let result2 = templates[0].substitute(&vars2).unwrap();

        assert_eq!(result1, "file:///home/src/mod.rs");
        assert_eq!(result2, "file:///project/src/lib.rs");
    }

    #[test]
    fn test_mcp_prompt_with_optional_sections() {
        // Test prompt template with optional sections
        let template = PromptTemplate::parse(
            "file_summary",
            "File summary template",
            "File: {filename}\nSize: {size}\nModified: {modified}",
        )
        .unwrap();

        // All variables provided
        let vars_complete: HashMap<String, String> = [
            ("filename".to_string(), "test.rs".to_string()),
            ("size".to_string(), "1024".to_string()),
            ("modified".to_string(), "2024-01-01".to_string()),
        ]
        .into_iter()
        .collect();

        let result = template.render(&vars_complete).unwrap();
        assert!(result.contains("test.rs"));
        assert!(result.contains("1024"));

        // Missing optional - template itself doesn't have defaults, but render_with_defaults can help
        let vars_partial: HashMap<String, String> =
            [("filename".to_string(), "test.rs".to_string())]
                .into_iter()
                .collect();

        let result = template.render(&vars_partial);
        assert!(result.is_err()); // size and modified missing
    }

    #[test]
    fn test_mcp_jsonrpc_request_id_handling() {
        let dispatcher = McpDispatcher::new("test");

        // Create request with numeric ID
        let args = serde_json::json!({});
        let request = dispatcher.build_tool_request("ping", &args);

        // ID should be set
        assert!(request.id.is_some());

        // Parse the ID as i64
        if let Some(id) = request.id.as_ref().and_then(|v| v.as_i64()) {
            assert_eq!(id, 1);
        }
    }

    #[test]
    fn test_mcp_error_response_parsing() {
        // Test parsing various error responses
        let error_codes = vec![
            (-32600, "Invalid Request"),
            (-32601, "Method not found"),
            (-32602, "Invalid params"),
            (-32603, "Internal error"),
            (-32700, "Parse error"),
        ];

        for (code, _message) in error_codes {
            let response_json = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "error": {
                    "code": code,
                    "message": "Test error"
                }
            });

            let response: McpResponse = serde_json::from_value(response_json).unwrap();
            assert!(response.error.is_some());
            assert_eq!(response.error.as_ref().unwrap().code, code);
        }
    }

    #[test]
    fn test_mcp_null_result_is_error() {
        // null result is treated as missing result by parse_response
        let dispatcher = McpDispatcher::new("test");

        let response_json = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": null
        });

        let response: McpResponse = serde_json::from_value(response_json).unwrap();
        let result = dispatcher.parse_response(&response);
        // null is not a valid result - should be an error
        assert!(result.is_err());
    }

    #[test]
    fn test_mcp_compound_resource_uri() {
        // Test complex resource URI patterns
        let template =
            ResourceTemplate::parse("https://{host}:{port}/{path}?query={query}").unwrap();

        let vars: HashMap<String, String> = [
            ("host".to_string(), "api.example.com".to_string()),
            ("port".to_string(), "443".to_string()),
            ("path".to_string(), "users/123".to_string()),
            ("query".to_string(), "fields=name,email".to_string()),
        ]
        .into_iter()
        .collect();

        let resolved = template.substitute(&vars).unwrap();
        assert_eq!(
            resolved,
            "https://api.example.com:443/users/123?query=fields=name,email"
        );
    }

    #[test]
    fn test_mcp_tool_metadata_pass_through() {
        // Test that tool metadata is preserved through the dispatch cycle
        let dispatcher = McpDispatcher::new("metadata-test");

        let args = serde_json::json!({
            "tool": "test-tool",
            "metadata": {
                "session": "abc123",
                "timestamp": 1700000000
            }
        });

        let request = dispatcher.build_tool_request("TestTool", &args);

        // Metadata should be in arguments
        let params = request.params.as_ref().unwrap();
        let metadata = &params["arguments"]["metadata"];
        assert_eq!(metadata["session"], "abc123");
        assert_eq!(metadata["timestamp"], 1700000000);
    }
}
