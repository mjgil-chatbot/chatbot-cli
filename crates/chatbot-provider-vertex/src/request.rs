//! Vertex AI request builder.

use crate::Result;

use chatbot_provider_api::adapter::{ChatMessage, ChatRequest, ToolSpec};

/// Vertex AI request builder.
pub struct VertexRequestBuilder;

impl VertexRequestBuilder {
    /// Create a new request builder.
    pub fn new() -> Self {
        Self
    }

    /// Build a chat request for Vertex AI.
    pub fn build_chat_request(
        &self,
        messages: &[ChatMessage],
        tools: Option<&[ToolSpec]>,
        model: &str,
    ) -> Result<ChatRequest> {
        let chat_messages: Vec<ChatMessage> = messages
            .iter()
            .map(|m| ChatMessage {
                role: m.role.clone(),
                content: m.content.clone(),
                name: m.name.clone(),
                tool_calls: m.tool_calls.clone(),
                tool_result: m.tool_result.clone(),
            })
            .collect();

        let chat_tools = tools.map(|t| {
            t.iter()
                .map(|tool| ToolSpec {
                    name: tool.name.clone(),
                    description: tool.description.clone(),
                    input_schema: tool.input_schema.clone(),
                })
                .collect()
        });

        Ok(ChatRequest {
            model: model.to_string(),
            messages: chat_messages,
            tools: chat_tools,
            temperature: None,
            max_tokens: None,
        })
    }

    /// Build a system prompt for Vertex.
    pub fn build_system_prompt(&self, system: Option<&str>) -> Option<String> {
        system.map(|s| s.to_string())
    }
}

impl Default for VertexRequestBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Map general model names to Vertex AI model IDs.
#[allow(dead_code)]
fn map_model_to_vertex_model(model: &str) -> String {
    match model {
        "gemini-1.5-pro" => "gemini-1.5-pro".to_string(),
        "gemini-1.5-flash" => "gemini-1.5-flash".to_string(),
        "gemini-1.5-pro-002" => "gemini-1.5-pro-002".to_string(),
        "gemini-1.5-flash-002" => "gemini-1.5-flash-002".to_string(),
        "gemini-2.0-flash" => "gemini-2.0-flash".to_string(),
        "gemini-2.0-flash-exp" => "gemini-2.0-flash-exp".to_string(),
        "gemini-pro" => "gemini-pro".to_string(),
        "gemini-pro-vision" => "gemini-pro-vision".to_string(),
        // Direct Vertex model names pass through
        m if m.starts_with("vertex://") => m.trim_start_matches("vertex://").to_string(),
        // Default: use model name as-is
        _ => model.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vertex_request_builder_default() {
        let builder = VertexRequestBuilder::new();
        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "Hello".to_string(),
            name: None,
            tool_calls: None,
            tool_result: None,
        }];
        let request = builder.build_chat_request(&messages, None, "gemini-1.5-pro");
        assert!(request.is_ok());
        let req = request.unwrap();
        assert_eq!(req.model, "gemini-1.5-pro");
    }

    #[test]
    fn test_vertex_request_builder_with_tools() {
        let builder = VertexRequestBuilder::new();
        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "Use the calculator".to_string(),
            name: None,
            tool_calls: None,
            tool_result: None,
        }];
        let tools = vec![ToolSpec {
            name: "calculator".to_string(),
            description: "A simple calculator".to_string(),
            input_schema: Some(serde_json::json!({
                "type": "object",
                "properties": {
                    "expression": {"type": "string"}
                }
            })),
        }];
        let request = builder.build_chat_request(&messages, Some(&tools), "gemini-1.5-pro");
        assert!(request.is_ok());
        let req = request.unwrap();
        assert!(req.tools.is_some());
    }

    #[test]
    fn test_map_model_to_vertex_model() {
        assert_eq!(
            map_model_to_vertex_model("gemini-1.5-pro"),
            "gemini-1.5-pro"
        );
        assert_eq!(
            map_model_to_vertex_model("gemini-1.5-flash"),
            "gemini-1.5-flash"
        );
        assert_eq!(map_model_to_vertex_model("gemini-pro"), "gemini-pro");
        assert_eq!(map_model_to_vertex_model("vertex://my-model"), "my-model");
    }

    #[test]
    fn test_build_system_prompt() {
        let builder = VertexRequestBuilder::new();
        let system = Some("You are a helpful assistant.");
        let result = builder.build_system_prompt(system);
        assert_eq!(result, Some("You are a helpful assistant.".to_string()));
        assert!(builder.build_system_prompt(None).is_none());
    }
}
