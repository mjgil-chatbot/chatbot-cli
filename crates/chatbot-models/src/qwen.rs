use async_trait::async_trait;

use crate::provider::ModelProvider;
use chatbot_provider_api::{ChatRequest, ChatResponse, ProviderError, StreamingResponse};

use super::openai_compatible::OpenAiCompatibleProvider;

pub struct QwenProvider {
    inner: OpenAiCompatibleProvider,
}

impl QwenProvider {
    pub fn new(api_key: String) -> Self {
        let base_url = "https://dashscope.aliyuncs.com/compatible-mode/v1".to_string();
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
impl ModelProvider for QwenProvider {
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
        "qwen"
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
    fn test_qwen_provider_name() {
        let provider = QwenProvider::new("sk-test".to_string());
        assert_eq!(provider.provider_name(), "qwen");
    }

    #[test]
    fn test_qwen_supports_structured_output() {
        let provider = QwenProvider::new("sk-test".to_string());
        assert!(provider.supports_structured_output());
    }

    #[test]
    fn test_qwen_supports_tool_calls() {
        let provider = QwenProvider::new("sk-test".to_string());
        assert!(provider.supports_tool_calls());
    }

    #[test]
    fn test_qwen_with_custom_base_url() {
        let provider = QwenProvider::with_base_url(
            "sk-test".to_string(),
            "https://custom.endpoint.com/v1".to_string(),
        );
        assert_eq!(provider.provider_name(), "qwen");
    }
}
