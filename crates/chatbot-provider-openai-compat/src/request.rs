//! Request builders for OpenAI-compatible providers.
//!
//! Builds properly formatted requests for OpenRouter, Qwen, and compatible providers.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Message structure for chat completions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

/// Request builder for OpenRouter API requests.
pub struct OpenRouterRequestBuilder {
    model: String,
    messages: Vec<Message>,
    temperature: Option<f32>,
    max_tokens: Option<u32>,
    top_p: Option<f32>,
    stream: bool,
    route: Option<String>,
}

impl OpenRouterRequestBuilder {
    /// Create a new builder for the given model.
    pub fn new(model: &str) -> Self {
        Self {
            model: model.to_string(),
            messages: Vec::new(),
            temperature: None,
            max_tokens: None,
            top_p: None,
            stream: false,
            route: None,
        }
    }

    /// Set temperature.
    pub fn with_temperature(mut self, temp: f32) -> Self {
        self.temperature = Some(temp);
        self
    }

    /// Set max tokens.
    pub fn with_max_tokens(mut self, tokens: u32) -> Self {
        self.max_tokens = Some(tokens);
        self
    }

    /// Set top_p.
    pub fn with_top_p(mut self, top_p: f32) -> Self {
        self.top_p = Some(top_p);
        self
    }

    /// Enable streaming.
    pub fn with_stream(mut self) -> Self {
        self.stream = true;
        self
    }

    /// Set route (OpenRouter-specific).
    pub fn with_route(mut self, route: &str) -> Self {
        self.route = Some(route.to_string());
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

    /// Add a system message.
    pub fn add_system_message(mut self, content: &str) -> Self {
        self.messages.push(Message {
            role: "system".to_string(),
            content: content.to_string(),
        });
        self
    }

    /// Build the request body.
    pub fn build(self) -> Value {
        let mut body = serde_json::json!({
            "model": self.model,
            "messages": self.messages,
        });

        if self.stream {
            body["stream"] = serde_json::json!(true);
        }
        if let Some(temp) = self.temperature {
            body["temperature"] = serde_json::json!(temp);
        }
        if let Some(tokens) = self.max_tokens {
            body["max_tokens"] = serde_json::json!(tokens);
        }
        if let Some(top) = self.top_p {
            body["top_p"] = serde_json::json!(top);
        }
        if let Some(route) = self.route {
            body["route"] = serde_json::json!(route);
        }

        body
    }
}

/// Request builder for Qwen API requests.
pub struct QwenRequestBuilder {
    model: String,
    messages: Vec<Message>,
    temperature: Option<f32>,
    max_tokens: Option<u32>,
    top_p: Option<f32>,
    stream: bool,
}

impl QwenRequestBuilder {
    /// Create a new builder for Qwen API.
    pub fn new(model: &str) -> Self {
        Self {
            model: model.to_string(),
            messages: Vec::new(),
            temperature: None,
            max_tokens: None,
            top_p: None,
            stream: false,
        }
    }

    /// Set temperature.
    pub fn with_temperature(mut self, temp: f32) -> Self {
        self.temperature = Some(temp);
        self
    }

    /// Set max tokens.
    pub fn with_max_tokens(mut self, tokens: u32) -> Self {
        self.max_tokens = Some(tokens);
        self
    }

    /// Set top_p.
    pub fn with_top_p(mut self, top_p: f32) -> Self {
        self.top_p = Some(top_p);
        self
    }

    /// Enable streaming.
    pub fn with_stream(mut self) -> Self {
        self.stream = true;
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

    /// Add a system message.
    pub fn add_system_message(mut self, content: &str) -> Self {
        self.messages.push(Message {
            role: "system".to_string(),
            content: content.to_string(),
        });
        self
    }

    /// Build the request body.
    pub fn build(self) -> Value {
        let mut body = serde_json::json!({
            "model": self.model,
            "messages": self.messages,
        });

        if self.stream {
            body["stream"] = serde_json::json!(true);
        }
        if let Some(temp) = self.temperature {
            body["temperature"] = serde_json::json!(temp);
        }
        if let Some(tokens) = self.max_tokens {
            body["max_tokens"] = serde_json::json!(tokens);
        }
        if let Some(top) = self.top_p {
            body["top_p"] = serde_json::json!(top);
        }

        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_openrouter_request_builder_new() {
        let builder = OpenRouterRequestBuilder::new("anthropic/claude-3.5-sonnet");
        let body = builder.build();
        assert_eq!(body["model"], "anthropic/claude-3.5-sonnet");
    }

    #[test]
    fn test_openrouter_request_builder_with_params() {
        let builder = OpenRouterRequestBuilder::new("anthropic/claude-3.5-sonnet")
            .with_temperature(0.7)
            .with_max_tokens(4096)
            .with_stream()
            .add_user_message("Hello");

        let body = builder.build();
        assert_eq!(body["stream"], true);
        assert_eq!(body["max_tokens"], 4096);
    }

    #[test]
    fn test_openrouter_request_builder_with_route() {
        let builder = OpenRouterRequestBuilder::new("anthropic/claude-3.5-sonnet")
            .with_route("simple")
            .add_user_message("Hi");

        let body = builder.build();
        assert_eq!(body["route"], "simple");
    }

    #[test]
    fn test_qwen_request_builder_new() {
        let builder = QwenRequestBuilder::new("qwen-turbo");
        let body = builder.build();
        assert_eq!(body["model"], "qwen-turbo");
    }

    #[test]
    fn test_qwen_request_builder_with_params() {
        let builder = QwenRequestBuilder::new("qwen-turbo")
            .with_temperature(0.8)
            .with_max_tokens(2048)
            .add_user_message("Hi");

        let body = builder.build();
        assert_eq!(body["model"], "qwen-turbo");
        assert_eq!(body["max_tokens"], 2048);
    }

    #[test]
    fn test_openrouter_request_builder_system_message() {
        let builder = OpenRouterRequestBuilder::new("anthropic/claude-3.5-sonnet")
            .add_system_message("You are a helpful assistant.")
            .add_user_message("Hello");

        let body = builder.build();
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0]["role"], "system");
        assert_eq!(messages[1]["role"], "user");
    }

    #[test]
    fn test_openrouter_request_builder_all_params() {
        let builder = OpenRouterRequestBuilder::new("openai/gpt-4")
            .with_temperature(0.7)
            .with_max_tokens(4096)
            .with_top_p(0.9)
            .with_route("fallback")
            .add_user_message("Hello");

        let body = builder.build();
        assert_eq!(body["model"], "openai/gpt-4");
        assert_eq!(body["max_tokens"], 4096);
        let temp = body["temperature"].as_f64().unwrap();
        assert!((temp - 0.7).abs() < 0.001);
        let top_p = body["top_p"].as_f64().unwrap();
        assert!((top_p - 0.9).abs() < 0.001);
        assert_eq!(body["route"], "fallback");
    }

    #[test]
    fn test_qwen_request_builder_system_message() {
        let builder = QwenRequestBuilder::new("qwen-plus")
            .add_system_message("You are a coding assistant.")
            .add_user_message("Write code");

        let body = builder.build();
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0]["role"], "system");
    }

    #[test]
    fn test_openrouter_request_multiple_messages() {
        let builder = OpenRouterRequestBuilder::new("anthropic/claude-3.5-sonnet")
            .add_user_message("Hello")
            .add_user_message("How are you?");

        let body = builder.build();
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 2);
    }

    #[test]
    fn test_openrouter_request_without_stream() {
        let builder = OpenRouterRequestBuilder::new("openai/gpt-4").add_user_message("Hello");

        let body = builder.build();
        assert!(body.get("stream").is_none() || body["stream"] == false);
    }
}
