use async_trait::async_trait;

use crate::provider::ModelProvider;
use chatbot_provider_api::{ChatRequest, ChatResponse, ProviderError, StreamingResponse};

use super::openai_compatible::OpenAiCompatibleProvider;

pub struct LocalModelProvider {
    inner: OpenAiCompatibleProvider,
}

impl LocalModelProvider {
    pub fn new(base_url: String) -> Self {
        Self {
            inner: OpenAiCompatibleProvider::new("dummy".to_string(), base_url),
        }
    }

    pub fn with_api_key(base_url: String, api_key: String) -> Self {
        Self {
            inner: OpenAiCompatibleProvider::new(api_key, base_url),
        }
    }
}

#[async_trait]
impl ModelProvider for LocalModelProvider {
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
        "local"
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
    fn test_local_provider_name() {
        let provider = LocalModelProvider::new("http://localhost:11434/v1".to_string());
        assert_eq!(provider.provider_name(), "local");
    }

    #[test]
    fn test_local_supports_structured_output() {
        let provider = LocalModelProvider::new("http://localhost:11434/v1".to_string());
        assert!(provider.supports_structured_output());
    }

    #[test]
    fn test_local_supports_streaming() {
        let provider = LocalModelProvider::new("http://localhost:11434/v1".to_string());
        assert!(!provider.supports_streaming());
    }

    #[test]
    fn test_local_with_api_key() {
        let provider = LocalModelProvider::with_api_key(
            "http://localhost:11434/v1".to_string(),
            "sk-test".to_string(),
        );
        assert_eq!(provider.provider_name(), "local");
    }

    #[test]
    fn test_ollama_compatible() {
        let provider = LocalModelProvider::new("http://localhost:11434/v1".to_string());
        assert_eq!(provider.provider_name(), "local");
    }

    #[test]
    fn test_llama_cpp_compatible() {
        let provider = LocalModelProvider::new("http://localhost:8080/v1".to_string());
        assert_eq!(provider.provider_name(), "local");
    }
}
