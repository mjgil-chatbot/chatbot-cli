//! Bedrock request builder.

use crate::Result;

use chatbot_provider_api::adapter::{ChatMessage, ChatRequest, ToolSpec};

/// Bedrock request builder.
pub struct BedrockRequestBuilder;

impl BedrockRequestBuilder {
    /// Create a new request builder.
    pub fn new() -> Self {
        Self
    }

    /// Build a chat request for Claude on Bedrock.
    pub fn build_chat_request(
        &self,
        messages: &[ChatMessage],
        tools: Option<&[ToolSpec]>,
        model: &str,
    ) -> Result<ChatRequest> {
        // Map model name to Bedrock model ID
        let bedrock_model = map_model_to_bedrock(model);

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
            model: bedrock_model,
            messages: chat_messages,
            tools: chat_tools,
            temperature: None,
            max_tokens: None,
        })
    }

    /// Build a system prompt for Bedrock.
    pub fn build_system_prompt(&self, system: Option<&str>) -> Option<String> {
        system.map(|s| s.to_string())
    }
}

impl Default for BedrockRequestBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Map general model names to Bedrock-specific model IDs.
fn map_model_to_bedrock(model: &str) -> String {
    match model {
        // Anthropic Claude models on Bedrock
        "claude-3-opus" | "claude-3.5-opus" => "anthropic.claude-3-5-opus-20241022".to_string(),
        "claude-3-sonnet" | "claude-3.5-sonnet" => {
            "anthropic.claude-3-5-sonnet-20241022".to_string()
        }
        "claude-3-haiku" | "claude-3.5-haiku" => "anthropic.claude-3-5-haiku-20241022".to_string(),
        "claude-3" => "anthropic.claude-3-sonnet-20240229".to_string(),
        // Direct Bedrock model IDs
        m if m.starts_with("anthropic.") => m.to_string(),
        // Default fallback
        _ => format!("anthropic.{}", model),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bedrock_request_builder_default() {
        let builder = BedrockRequestBuilder::new();
        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "Hello".to_string(),
            name: None,
            tool_calls: None,
            tool_result: None,
        }];
        let request = builder.build_chat_request(&messages, None, "claude-3-sonnet");
        assert!(request.is_ok());
        let req = request.unwrap();
        assert!(req.model.contains("claude"));
    }

    #[test]
    fn test_bedrock_request_builder_with_tools() {
        let builder = BedrockRequestBuilder::new();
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
        let request = builder.build_chat_request(&messages, Some(&tools), "claude-3-sonnet");
        assert!(request.is_ok());
        let req = request.unwrap();
        assert!(req.tools.is_some());
    }

    #[test]
    fn test_map_model_to_bedrock() {
        assert_eq!(
            map_model_to_bedrock("claude-3-sonnet"),
            "anthropic.claude-3-5-sonnet-20241022"
        );
        assert_eq!(
            map_model_to_bedrock("claude-3.5-opus"),
            "anthropic.claude-3-5-opus-20241022"
        );
        assert_eq!(
            map_model_to_bedrock("anthropic.claude-3-5-sonnet-20241022"),
            "anthropic.claude-3-5-sonnet-20241022"
        );
    }

    #[test]
    fn test_build_system_prompt() {
        let builder = BedrockRequestBuilder::new();
        let system = Some("You are a helpful assistant.");
        let result = builder.build_system_prompt(system);
        assert_eq!(result, Some("You are a helpful assistant.".to_string()));
        assert!(builder.build_system_prompt(None).is_none());
    }
}
