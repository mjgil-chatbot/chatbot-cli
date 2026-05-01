//! Request builders for Codex-family providers.
//!
//! Builds properly formatted requests for Codex (Azure OpenAI) and Nvidia.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Message structure for chat completions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

/// Request builder for Codex (Azure OpenAI compatible) API requests.
pub struct CodexRequestBuilder {
    model: String,
    messages: Vec<Message>,
    temperature: Option<f32>,
    max_tokens: Option<u32>,
    top_p: Option<f32>,
    stream: bool,
}

impl CodexRequestBuilder {
    /// Create a new builder for the given model.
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
            "stream": self.stream,
        });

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

/// Request builder for Nvidia API requests.
pub struct NvidiaRequestBuilder {
    model: String,
    messages: Vec<Message>,
    temperature: Option<f32>,
    max_tokens: Option<u32>,
    top_p: Option<f32>,
    stream: bool,
}

impl NvidiaRequestBuilder {
    /// Create a new builder for Nvidia API.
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

    /// Build the request body.
    pub fn build(self) -> Value {
        let mut body = serde_json::json!({
            "model": self.model,
            "messages": self.messages,
            "stream": self.stream,
        });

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
    fn test_codex_request_builder_new() {
        let builder = CodexRequestBuilder::new("codex");
        let body = builder.build();
        assert_eq!(body["model"], "codex");
        assert_eq!(body["stream"], false);
    }

    #[test]
    fn test_codex_request_builder_with_params() {
        let builder = CodexRequestBuilder::new("codex")
            .with_temperature(0.7)
            .with_max_tokens(2048)
            .with_top_p(0.9)
            .with_stream()
            .add_user_message("Hello");

        let body = builder.build();
        let temp = body["temperature"].as_f64().unwrap();
        assert!((temp - 0.7).abs() < 0.001);
        assert_eq!(body["max_tokens"], 2048);
        assert_eq!(body["stream"], true);
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn test_codex_request_builder_with_system_message() {
        let builder = CodexRequestBuilder::new("codex")
            .add_system_message("You are a coding assistant.")
            .add_user_message("Hello");

        let body = builder.build();
        assert_eq!(body["messages"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn test_nvidia_request_builder_new() {
        let builder = NvidiaRequestBuilder::new("nvidia/llama");
        let body = builder.build();
        assert_eq!(body["model"], "nvidia/llama");
    }

    #[test]
    fn test_nvidia_request_builder_with_params() {
        let builder = NvidiaRequestBuilder::new("nvidia/llama")
            .with_temperature(0.5)
            .with_max_tokens(1024)
            .add_user_message("Hi");

        let body = builder.build();
        assert_eq!(body["model"], "nvidia/llama");
        let temp = body["temperature"].as_f64().unwrap();
        assert!((temp - 0.5).abs() < 0.001);
    }
}
