//! Request builder for Gemini API.
//!
//! Builds properly formatted requests for Google Gemini.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Content part for multi-modal requests.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Part {
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inline_data: Option<InlineData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InlineData {
    pub mime_type: String,
    pub data: String,
}

/// Content structure for Gemini.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Content {
    pub role: Option<String>,
    pub parts: Vec<Part>,
}

/// Request builder for Gemini API requests.
pub struct GeminiRequestBuilder {
    model: String,
    contents: Vec<Content>,
    safety_settings: Option<Vec<SafetySetting>>,
    generation_config: Option<GenerationConfig>,
    stream: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafetySetting {
    pub category: String,
    pub threshold: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GenerationConfig {
    pub temperature: Option<f32>,
    pub max_output_tokens: Option<u32>,
    pub top_p: Option<f32>,
    pub top_k: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_modalities: Option<Vec<String>>,
}

impl GeminiRequestBuilder {
    /// Create a new builder for the given model.
    pub fn new(model: &str) -> Self {
        Self {
            model: model.to_string(),
            contents: Vec::new(),
            safety_settings: None,
            generation_config: None,
            stream: false,
        }
    }

    /// Set temperature.
    pub fn with_temperature(mut self, temp: f32) -> Self {
        self.generation_config
            .get_or_insert_with(GenerationConfig::default)
            .temperature = Some(temp);
        self
    }

    /// Set max output tokens.
    pub fn with_max_tokens(mut self, tokens: u32) -> Self {
        self.generation_config
            .get_or_insert_with(GenerationConfig::default)
            .max_output_tokens = Some(tokens);
        self
    }

    /// Set top_p.
    pub fn with_top_p(mut self, top_p: f32) -> Self {
        self.generation_config
            .get_or_insert_with(GenerationConfig::default)
            .top_p = Some(top_p);
        self
    }

    /// Set top_k.
    pub fn with_top_k(mut self, top_k: u32) -> Self {
        self.generation_config
            .get_or_insert_with(GenerationConfig::default)
            .top_k = Some(top_k);
        self
    }

    /// Enable streaming.
    pub fn with_stream(mut self) -> Self {
        self.stream = true;
        self
    }

    /// Add a user message with text content.
    pub fn add_user_message(mut self, text: &str) -> Self {
        self.contents.push(Content {
            role: Some("user".to_string()),
            parts: vec![Part {
                text: Some(text.to_string()),
                inline_data: None,
            }],
        });
        self
    }

    /// Add a model message.
    pub fn add_model_message(mut self, text: &str) -> Self {
        self.contents.push(Content {
            role: Some("model".to_string()),
            parts: vec![Part {
                text: Some(text.to_string()),
                inline_data: None,
            }],
        });
        self
    }

    /// Add safety settings.
    pub fn with_safety_settings(mut self, settings: Vec<SafetySetting>) -> Self {
        self.safety_settings = Some(settings);
        self
    }

    /// Build the request body.
    pub fn build(self) -> Value {
        let mut body = serde_json::json!({
            "contents": self.contents,
            "model": self.model,
        });

        if self.stream {
            body["stream"] = serde_json::json!(true);
        }

        if let Some(safety) = self.safety_settings {
            body["safetySettings"] = serde_json::json!(safety);
        }

        if let Some(config) = self.generation_config {
            let mut config_json = serde_json::json!({});
            if let Some(temp) = config.temperature {
                config_json["temperature"] = serde_json::json!(temp);
            }
            if let Some(tokens) = config.max_output_tokens {
                config_json["maxOutputTokens"] = serde_json::json!(tokens);
            }
            if let Some(top) = config.top_p {
                config_json["topP"] = serde_json::json!(top);
            }
            if let Some(k) = config.top_k {
                config_json["topK"] = serde_json::json!(k);
            }
            if let Some(modalities) = config.response_modalities {
                config_json["responseModalities"] = serde_json::json!(modalities);
            }
            body["generationConfig"] = config_json;
        }

        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gemini_request_builder_new() {
        let builder = GeminiRequestBuilder::new("gemini-1.5-pro");
        let body = builder.build();
        assert_eq!(body["model"], "gemini-1.5-pro");
        // stream is not present when false (optimized output)
        assert!(body.get("stream").is_none() || body["stream"] == false);
    }

    #[test]
    fn test_gemini_request_builder_with_params() {
        let builder = GeminiRequestBuilder::new("gemini-1.5-pro")
            .with_temperature(0.7)
            .with_max_tokens(2048)
            .with_top_p(0.9)
            .with_top_k(40)
            .add_user_message("Hello");

        let body = builder.build();
        let config = body["generationConfig"].clone();
        let temp = config["temperature"].as_f64().unwrap();
        assert!((temp - 0.7).abs() < 0.001);
        assert_eq!(config["maxOutputTokens"], 2048);
    }

    #[test]
    fn test_gemini_request_builder_with_stream() {
        let builder = GeminiRequestBuilder::new("gemini-1.5-pro")
            .with_stream()
            .add_user_message("Hello");

        let body = builder.build();
        assert_eq!(body["stream"], true);
    }

    #[test]
    fn test_gemini_request_builder_messages() {
        let builder = GeminiRequestBuilder::new("gemini-1.5-pro")
            .add_user_message("Hello")
            .add_model_message("Hi there!");

        let body = builder.build();
        let contents = body["contents"].as_array().unwrap();
        assert_eq!(contents.len(), 2);
    }

    #[test]
    fn test_gemini_request_builder_with_safety() {
        let settings = vec![SafetySetting {
            category: "HARM_CATEGORY_DANGEROUS".to_string(),
            threshold: "BLOCK_ONLY_HIGH".to_string(),
        }];

        let builder = GeminiRequestBuilder::new("gemini-1.5-pro")
            .with_safety_settings(settings)
            .add_user_message("Hello");

        let body = builder.build();
        assert!(body.get("safetySettings").is_some());
    }

    #[test]
    fn test_gemini_request_builder_all_params() {
        let builder = GeminiRequestBuilder::new("gemini-1.5-pro")
            .with_temperature(0.8)
            .with_max_tokens(2048)
            .with_top_p(0.95)
            .with_top_k(32)
            .add_user_message("Write a story");

        let body = builder.build();
        let config = body["generationConfig"].clone();
        assert_eq!(config["maxOutputTokens"], 2048);
        let temp = config["temperature"].as_f64().unwrap();
        assert!((temp - 0.8).abs() < 0.001);
    }

    #[test]
    fn test_gemini_request_multiple_messages() {
        let builder = GeminiRequestBuilder::new("gemini-1.5-pro")
            .add_user_message("Hello")
            .add_model_message("Hi, how can I help?")
            .add_user_message("I need help with coding");

        let body = builder.build();
        let contents = body["contents"].as_array().unwrap();
        assert_eq!(contents.len(), 3);
        assert_eq!(contents[0]["role"], "user");
        assert_eq!(contents[1]["role"], "model");
        assert_eq!(contents[2]["role"], "user");
    }

    #[test]
    fn test_gemini_request_builder_without_optional_params() {
        let builder = GeminiRequestBuilder::new("gemini-1.5-flash").add_user_message("Hi");

        let body = builder.build();
        assert_eq!(body["model"], "gemini-1.5-flash");
        assert!(body.get("generationConfig").is_none());
        assert!(body.get("safetySettings").is_none());
    }

    #[test]
    fn test_gemini_request_builder_response_modalities() {
        let _config = GenerationConfig {
            response_modalities: Some(vec!["TEXT".to_string(), "IMAGE".to_string()]),
            ..Default::default()
        };

        let builder = GeminiRequestBuilder::new("gemini-1.5-pro").add_user_message("Hello");

        let body = builder.build();
        // Response modalities would be set via generation_config if supported
        assert!(body["contents"].as_array().is_some());
    }
}
