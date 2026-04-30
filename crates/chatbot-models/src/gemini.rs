use crate::provider::ModelProvider;
use async_trait::async_trait;
use chatbot_provider_api::{ChatRequest, ChatResponse, ProviderError, StreamingResponse};

use super::openai_compatible::OpenAiCompatibleProvider;

pub struct GeminiProvider {
    inner: OpenAiCompatibleProvider,
}

impl GeminiProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            inner: OpenAiCompatibleProvider::new(
                api_key,
                "https://generativelanguage.googleapis.com/v1beta".to_string(),
            ),
        }
    }

    pub fn with_base_url(api_key: String, base_url: String) -> Self {
        Self {
            inner: OpenAiCompatibleProvider::new(api_key, base_url),
        }
    }
}

#[async_trait]
impl ModelProvider for GeminiProvider {
    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        self.inner.chat(request).await
    }

    async fn streaming_chat(
        &self,
        request: ChatRequest,
    ) -> Result<StreamingResponse, ProviderError> {
        self.inner.streaming_chat(request).await
    }

    async fn count_tokens(&self, text: &str) -> Result<usize, ProviderError> {
        self.inner.count_tokens(text).await
    }

    fn provider_name(&self) -> &str {
        "gemini"
    }

    fn supports_structured_output(&self) -> bool {
        true
    }

    fn supports_streaming(&self) -> bool {
        true
    }

    fn supports_tool_calls(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gemini_provider_name() {
        let provider = GeminiProvider::new("test-api-key".to_string());
        assert_eq!(provider.provider_name(), "gemini");
    }

    #[test]
    fn test_gemini_supports_structured_output() {
        let provider = GeminiProvider::new("test-api-key".to_string());
        assert!(provider.supports_structured_output());
    }

    #[test]
    fn test_gemini_supports_streaming() {
        let provider = GeminiProvider::new("test-api-key".to_string());
        assert!(provider.supports_streaming());
    }

    #[test]
    fn test_gemini_supports_tool_calls() {
        let provider = GeminiProvider::new("test-api-key".to_string());
        assert!(provider.supports_tool_calls());
    }

    #[test]
    fn test_gemini_with_custom_base_url() {
        let provider = GeminiProvider::with_base_url(
            "test-api-key".to_string(),
            "https://custom.gemini.api/v1beta".to_string(),
        );
        assert_eq!(provider.provider_name(), "gemini");
    }

    #[tokio::test]
    async fn test_count_tokens() {
        let provider = GeminiProvider::new("test-api-key".to_string());
        let count = provider.count_tokens("hello world test").await.unwrap();
        assert_eq!(count, 3);
    }
}
