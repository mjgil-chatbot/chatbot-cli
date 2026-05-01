//! Request builders for Claude-family providers.
//!
//! Builds properly formatted requests for Anthropic Claude, MiniMax, and GLM.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Request builder for Claude API requests.
pub struct ClaudeRequestBuilder {
    model: String,
    max_tokens: u32,
    messages: Vec<Message>,
    temperature: Option<f32>,
    system_prompt: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

impl ClaudeRequestBuilder {
    /// Create a new builder for the given model.
    pub fn new(model: &str) -> Self {
        Self {
            model: model.to_string(),
            max_tokens: 4096,
            messages: Vec::new(),
            temperature: None,
            system_prompt: None,
        }
    }

    /// Set max tokens.
    pub fn with_max_tokens(mut self, tokens: u32) -> Self {
        self.max_tokens = tokens;
        self
    }

    /// Set temperature.
    pub fn with_temperature(mut self, temp: f32) -> Self {
        self.temperature = Some(temp);
        self
    }

    /// Add a user message.
    pub fn add_user_message(mut self, content: &str) -> Self {
        self.messages.push(Message {
            role: "user".to_string(),
            content: content.to_string(),
        });
        self
    }

    /// Add an assistant message.
    pub fn add_assistant_message(mut self, content: &str) -> Self {
        self.messages.push(Message {
            role: "assistant".to_string(),
            content: content.to_string(),
        });
        self
    }

    /// Set system prompt.
    pub fn with_system_prompt(mut self, prompt: &str) -> Self {
        self.system_prompt = Some(prompt.to_string());
        self
    }

    /// Build the request body.
    pub fn build(self) -> Value {
        let mut body = serde_json::json!({
            "model": self.model,
            "max_tokens": self.max_tokens,
            "messages": self.messages,
        });

        if let Some(temp) = self.temperature {
            body["temperature"] = serde_json::json!(temp);
        }

        if let Some(system) = self.system_prompt {
            body["system"] = serde_json::json!(system);
        }

        body
    }
}

/// Request builder for MiniMax API requests.
pub struct MiniMaxRequestBuilder {
    model: String,
    max_tokens: u32,
    messages: Vec<Message>,
    temperature: Option<f32>,
}

impl MiniMaxRequestBuilder {
    /// Create a new builder for MiniMax.
    pub fn new(model: &str) -> Self {
        Self {
            model: model.to_string(),
            max_tokens: 4096,
            messages: Vec::new(),
            temperature: None,
        }
    }

    /// Set max tokens.
    pub fn with_max_tokens(mut self, tokens: u32) -> Self {
        self.max_tokens = tokens;
        self
    }

    /// Set temperature.
    pub fn with_temperature(mut self, temp: f32) -> Self {
        self.temperature = Some(temp);
        self
    }

    /// Add a user message.
    pub fn add_user_message(mut self, content: &str) -> Self {
        self.messages.push(Message {
            role: "user".to_string(),
            content: content.to_string(),
        });
        self
    }

    /// Build the request body.
    pub fn build(self) -> Value {
        let mut body = serde_json::json!({
            "model": self.model,
            "max_tokens": self.max_tokens,
            "messages": self.messages,
        });

        if let Some(temp) = self.temperature {
            body["temperature"] = serde_json::json!(temp);
        }

        body
    }
}

/// Request builder for GLM (Zhipu) API requests.
pub struct GlmRequestBuilder {
    model: String,
    max_tokens: u32,
    messages: Vec<Message>,
    temperature: Option<f32>,
}

impl GlmRequestBuilder {
    /// Create a new builder for GLM.
    pub fn new(model: &str) -> Self {
        Self {
            model: model.to_string(),
            max_tokens: 4096,
            messages: Vec::new(),
            temperature: None,
        }
    }

    /// Set max tokens.
    pub fn with_max_tokens(mut self, tokens: u32) -> Self {
        self.max_tokens = tokens;
        self
    }

    /// Set temperature.
    pub fn with_temperature(mut self, temp: f32) -> Self {
        self.temperature = Some(temp);
        self
    }

    /// Add a user message.
    pub fn add_user_message(mut self, content: &str) -> Self {
        self.messages.push(Message {
            role: "user".to_string(),
            content: content.to_string(),
        });
        self
    }

    /// Build the request body.
    pub fn build(self) -> Value {
        let mut body = serde_json::json!({
            "model": self.model,
            "max_tokens": self.max_tokens,
            "messages": self.messages,
        });

        if let Some(temp) = self.temperature {
            body["temperature"] = serde_json::json!(temp);
        }

        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_claude_request_builder_new() {
        let builder = ClaudeRequestBuilder::new("claude-3-5-sonnet-20241022");
        let body = builder.build();
        assert_eq!(body["model"], "claude-3-5-sonnet-20241022");
    }

    #[test]
    fn test_claude_request_builder_with_params() {
        let builder = ClaudeRequestBuilder::new("claude-3-5-sonnet-20241022")
            .with_max_tokens(8192)
            .with_temperature(0.7)
            .add_user_message("Hello");

        let body = builder.build();
        assert_eq!(body["max_tokens"], 8192);
        // Check temperature is approximately 0.7 (JSON serialization may slightly differ)
        let temp = body["temperature"].as_f64().unwrap();
        assert!((temp - 0.7).abs() < 0.001);
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn test_minimax_request_builder() {
        let builder = MiniMaxRequestBuilder::new("MiniMax-M2.7")
            .with_max_tokens(4096)
            .add_user_message("Hi");

        let body = builder.build();
        assert_eq!(body["model"], "MiniMax-M2.7");
    }

    #[test]
    fn test_glm_request_builder() {
        let builder = GlmRequestBuilder::new("glm-4")
            .with_max_tokens(4096)
            .add_user_message("Hi");

        let body = builder.build();
        assert_eq!(body["model"], "glm-4");
    }

    #[test]
    fn test_request_builder_with_system_prompt() {
        let builder = ClaudeRequestBuilder::new("claude-3-5-sonnet-20241022")
            .with_system_prompt("You are a helpful assistant.")
            .add_user_message("Hello");

        let body = builder.build();
        assert_eq!(body["system"], "You are a helpful assistant.");
    }

    #[test]
    fn test_request_builder_message_ordering() {
        // Messages should maintain insertion order
        let builder = ClaudeRequestBuilder::new("claude-3-5-sonnet-20241022")
            .add_user_message("First message")
            .add_assistant_message("Assistant response")
            .add_user_message("Second user message");

        let body = builder.build();
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0]["role"], "user");
        assert_eq!(messages[0]["content"], "First message");
        assert_eq!(messages[1]["role"], "assistant");
        assert_eq!(messages[1]["content"], "Assistant response");
        assert_eq!(messages[2]["role"], "user");
    }

    #[test]
    fn test_request_builder_multiple_user_messages() {
        let builder = ClaudeRequestBuilder::new("claude-3-5-sonnet-20241022")
            .add_user_message("Message 1")
            .add_user_message("Message 2")
            .add_user_message("Message 3");

        let body = builder.build();
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 3);
    }

    #[test]
    fn test_minimax_request_builder_temperature() {
        let builder = MiniMaxRequestBuilder::new("MiniMax-M2.7")
            .with_temperature(0.8)
            .add_user_message("Hello");

        let body = builder.build();
        let temp = body["temperature"].as_f64().unwrap();
        assert!((temp - 0.8).abs() < 0.001);
    }

    #[test]
    fn test_glm_request_builder_temperature() {
        let builder = GlmRequestBuilder::new("glm-4")
            .with_temperature(0.5)
            .add_user_message("Hello");

        let body = builder.build();
        let temp = body["temperature"].as_f64().unwrap();
        assert!((temp - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_claude_request_builder_all_params() {
        let builder = ClaudeRequestBuilder::new("claude-3-5-sonnet-20241022")
            .with_max_tokens(4096)
            .with_temperature(0.7)
            .with_system_prompt("You are a coding assistant.")
            .add_user_message("Write a function");

        let body = builder.build();
        assert_eq!(body["model"], "claude-3-5-sonnet-20241022");
        assert_eq!(body["max_tokens"], 4096);
        let temp = body["temperature"].as_f64().unwrap();
        assert!((temp - 0.7).abs() < 0.001);
        assert_eq!(body["system"], "You are a coding assistant.");
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
    }
}
