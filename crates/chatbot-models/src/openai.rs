use async_trait::async_trait;

use crate::provider::ModelProvider;
use chatbot_provider_api::{ChatRequest, ChatResponse, ProviderError, StreamingResponse};

use super::openai_compatible::OpenAiCompatibleProvider;

pub struct OpenAiProvider {
    inner: OpenAiCompatibleProvider,
}

impl OpenAiProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            inner: OpenAiCompatibleProvider::new(api_key, "https://api.openai.com/v1".to_string()),
        }
    }

    pub fn with_base_url(api_key: String, base_url: String) -> Self {
        Self {
            inner: OpenAiCompatibleProvider::new(api_key, base_url),
        }
    }
}

#[async_trait]
impl ModelProvider for OpenAiProvider {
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
        "openai"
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
    fn test_openai_provider_name() {
        let provider = OpenAiProvider::new("sk-test".to_string());
        assert_eq!(provider.provider_name(), "openai");
    }

    #[test]
    fn test_openai_provider_supports_structured_output() {
        let provider = OpenAiProvider::new("sk-test".to_string());
        assert!(provider.supports_structured_output());
    }

    #[test]
    fn test_openai_provider_supports_tool_calls() {
        let provider = OpenAiProvider::new("sk-test".to_string());
        assert!(provider.supports_tool_calls());
    }

    #[test]
    fn test_openai_provider_supports_streaming() {
        let provider = OpenAiProvider::new("sk-test".to_string());
        assert!(provider.supports_streaming());
    }

    #[tokio::test]
    async fn test_count_tokens() {
        let provider = OpenAiProvider::new("sk-test".to_string());
        let count = provider.count_tokens("hello world test").await.unwrap();
        assert_eq!(count, 3);
    }
}
