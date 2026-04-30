//! Azure OpenAI request builder.

use crate::Result;

use chatbot_provider_api::adapter::{ChatMessage, ChatRequest, ToolSpec};

/// Azure OpenAI request builder.
pub struct AzureRequestBuilder;

impl AzureRequestBuilder {
    /// Create a new request builder.
    pub fn new() -> Self {
        Self
    }

    /// Build a chat request for Azure OpenAI.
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

    /// Build a system prompt for Azure.
    pub fn build_system_prompt(&self, system: Option<&str>) -> Option<String> {
        system.map(|s| s.to_string())
    }
}

impl Default for AzureRequestBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Map general model names to Azure OpenAI deployments.
#[allow(dead_code)]
fn map_model_to_azure_deployment(model: &str) -> String {
    match model {
        "gpt-4" => "gpt-4".to_string(),
        "gpt-4-turbo" => "gpt-4-turbo".to_string(),
        "gpt-4o" => "gpt-4o".to_string(),
        "gpt-4o-mini" => "gpt-4o-mini".to_string(),
        "gpt-35-turbo" | "gpt-3.5-turbo" => "gpt-35-turbo".to_string(),
        "gpt-4-32k" => "gpt-4-32k".to_string(),
        // Direct Azure deployment names pass through
        m if m.starts_with("azure://") => m.trim_start_matches("azure://").to_string(),
        // Default: use model name as deployment
        _ => model.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_azure_request_builder_default() {
        let builder = AzureRequestBuilder::new();
        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "Hello".to_string(),
            name: None,
            tool_calls: None,
            tool_result: None,
        }];
        let request = builder.build_chat_request(&messages, None, "gpt-4");
        assert!(request.is_ok());
        let req = request.unwrap();
        assert_eq!(req.model, "gpt-4");
    }

    #[test]
    fn test_azure_request_builder_with_tools() {
        let builder = AzureRequestBuilder::new();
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
        let request = builder.build_chat_request(&messages, Some(&tools), "gpt-4");
        assert!(request.is_ok());
        let req = request.unwrap();
        assert!(req.tools.is_some());
    }

    #[test]
    fn test_map_model_to_azure_deployment() {
        assert_eq!(map_model_to_azure_deployment("gpt-4"), "gpt-4");
        assert_eq!(map_model_to_azure_deployment("gpt-4o"), "gpt-4o");
        assert_eq!(
            map_model_to_azure_deployment("gpt-35-turbo"),
            "gpt-35-turbo"
        );
        assert_eq!(
            map_model_to_azure_deployment("azure://my-deployment"),
            "my-deployment"
        );
    }

    #[test]
    fn test_build_system_prompt() {
        let builder = AzureRequestBuilder::new();
        let system = Some("You are a helpful assistant.");
        let result = builder.build_system_prompt(system);
        assert_eq!(result, Some("You are a helpful assistant.".to_string()));
        assert!(builder.build_system_prompt(None).is_none());
    }
}
