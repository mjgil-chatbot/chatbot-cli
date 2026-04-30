use async_trait::async_trait;

use crate::provider::ModelProvider;
use chatbot_provider_api::{ChatRequest, ChatResponse, ProviderError, StreamingResponse};

use super::openai_compatible::OpenAiCompatibleProvider;

pub struct FireworksProvider {
    inner: OpenAiCompatibleProvider,
}

impl FireworksProvider {
    pub fn new(api_key: String) -> Self {
        let base_url = "https://api.fireworks.ai/inference/v1".to_string();
        Self {
            inner: OpenAiCompatibleProvider::new(api_key, base_url),
        }
    }

    pub fn with_base_url(api_key: String, base_url: String) -> Self {
        Self {
            inner: OpenAiCompatibleProvider::new(api_key, base_url),
        }
    }
}

#[async_trait]
impl ModelProvider for FireworksProvider {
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
        "fireworks"
    }

    fn supports_structured_output(&self) -> bool {
        true
    }

    fn supports_streaming(&self) -> bool {
        false
    }

    fn supports_tool_calls(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fireworks_provider_name() {
        let provider = FireworksProvider::new("sk-test".to_string());
        assert_eq!(provider.provider_name(), "fireworks");
    }

    #[test]
    fn test_fireworks_supports_structured_output() {
        let provider = FireworksProvider::new("sk-test".to_string());
        assert!(provider.supports_structured_output());
    }

    #[test]
    fn test_fireworks_supports_streaming() {
        let provider = FireworksProvider::new("sk-test".to_string());
        assert!(!provider.supports_streaming());
    }

    #[test]
    fn test_fireworks_with_custom_base_url() {
        let provider = FireworksProvider::with_base_url(
            "sk-test".to_string(),
            "https://custom.fireworks.ai/v1".to_string(),
        );
        assert_eq!(provider.provider_name(), "fireworks");
    }
}
