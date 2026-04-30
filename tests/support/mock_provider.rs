//! Mock provider for testing.

use async_trait::async_trait;
use chatbot_provider_api::{
    ChatMessage, ChatRequest, ChatResponse, Choice, ModelProvider, ProviderError, StreamEvent,
    StreamingResponse, ToolCallSpec, Usage,
};
use std::sync::{Arc, Mutex};

fn assistant_message(content: &str, tool_calls: Option<Vec<ToolCallSpec>>) -> ChatMessage {
    ChatMessage {
        role: "assistant".to_string(),
        content: content.to_string(),
        name: None,
        tool_calls,
        tool_result: None,
    }
}

fn chat_response(
    id: &str,
    model: &str,
    content: &str,
    tool_calls: Option<Vec<ToolCallSpec>>,
    usage: Usage,
    finish_reason: Option<&str>,
) -> ChatResponse {
    ChatResponse {
        id: id.to_string(),
        model: model.to_string(),
        choices: vec![Choice {
            index: 0,
            message: assistant_message(content, tool_calls),
            finish_reason: finish_reason.map(str::to_string),
        }],
        usage: Some(usage),
    }
}

/// A mock provider for testing.
pub struct MockProvider {
    responses: Arc<Mutex<Vec<ChatResponse>>>,
    streaming_responses: Arc<Mutex<Vec<Vec<StreamEvent>>>>,
}

impl MockProvider {
    /// Create a new mock provider with predefined responses.
    #[allow(dead_code)]
    pub fn new(responses: Vec<ChatResponse>) -> Self {
        Self {
            responses: Arc::new(Mutex::new(responses)),
            streaming_responses: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Create a mock provider that returns a simple text response.
    pub fn with_text_response(text: &str) -> Self {
        let response = chat_response(
            "mock-response-1",
            "mock-model",
            text,
            None,
            Usage {
                input_tokens: 10,
                output_tokens: 20,
                cached_tokens: None,
                total_tokens: Some(30),
            },
            Some("stop"),
        );

        Self {
            responses: Arc::new(Mutex::new(vec![response])),
            streaming_responses: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Create a mock provider that returns a tool call response.
    pub fn with_tool_call(tool_name: &str, tool_call_id: &str) -> Self {
        let response = chat_response(
            "mock-response-1",
            "mock-model",
            "I'll use a tool",
            Some(vec![ToolCallSpec {
                id: tool_call_id.to_string(),
                name: tool_name.to_string(),
                arguments: serde_json::json!({}),
            }]),
            Usage {
                input_tokens: 10,
                output_tokens: 5,
                cached_tokens: None,
                total_tokens: Some(15),
            },
            Some("tool_use"),
        );

        Self {
            responses: Arc::new(Mutex::new(vec![response])),
            streaming_responses: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Add streaming responses to the mock provider.
    #[allow(dead_code)]
    pub fn with_streaming_responses(responses: Vec<Vec<StreamEvent>>) -> Self {
        Self {
            responses: Arc::new(Mutex::new(Vec::new())),
            streaming_responses: Arc::new(Mutex::new(responses)),
        }
    }
}

#[async_trait]
impl ModelProvider for MockProvider {
    async fn chat(&self, _request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        let mut responses = self.responses.lock().unwrap();
        if !responses.is_empty() {
            Ok(responses.remove(0))
        } else {
            Err(ProviderError::Capability("no more responses".to_string()))
        }
    }

    async fn streaming_chat(
        &self,
        _request: ChatRequest,
    ) -> Result<StreamingResponse, ProviderError> {
        let mut responses = self.streaming_responses.lock().unwrap();
        if !responses.is_empty() {
            Ok(StreamingResponse::new(responses.remove(0)))
        } else {
            Err(ProviderError::Capability(
                "streaming not supported".to_string(),
            ))
        }
    }

    async fn count_tokens(&self, text: &str) -> Result<usize, ProviderError> {
        Ok(text.split_whitespace().count())
    }

    fn provider_name(&self) -> &str {
        "mock"
    }

    fn supports_structured_output(&self) -> bool {
        false
    }

    fn supports_streaming(&self) -> bool {
        true
    }

    fn supports_tool_calls(&self) -> bool {
        true
    }
}

#[cfg(test)]
fn test_request(model: &str) -> ChatRequest {
    ChatRequest {
        model: model.to_string(),
        messages: vec![],
        tools: None,
        temperature: None,
        max_tokens: None,
    }
}

#[cfg(test)]
mod streaming_integration_tests {
    use super::*;
    use chatbot_provider_api::ToolCall;

    /// Test that StreamingResponse::next_event() returns all events in sequence
    #[tokio::test]
    async fn test_streaming_response_next_event_returns_all_events() {
        let streaming_events = vec![
            StreamEvent::TextDelta {
                delta: "Hello".to_string(),
            },
            StreamEvent::TextDelta {
                delta: " world".to_string(),
            },
            StreamEvent::TextDelta {
                delta: "!".to_string(),
            },
            StreamEvent::Done,
        ];

        let provider = MockProvider::with_streaming_responses(vec![streaming_events]);
        let mut response = provider.streaming_chat(test_request("test")).await.unwrap();

        let mut count = 0;
        let mut events = Vec::new();
        loop {
            match response.next_event().await {
                Some(StreamEvent::Done) => {
                    events.push(StreamEvent::Done);
                    count += 1;
                    break;
                }
                Some(event) => {
                    events.push(event);
                    count += 1;
                }
                None => break,
            }
        }

        assert_eq!(count, 4, "Expected 4 events including Done");
        assert!(matches!(events[0], StreamEvent::TextDelta { .. }));
        assert!(matches!(events[1], StreamEvent::TextDelta { .. }));
        assert!(matches!(events[2], StreamEvent::TextDelta { .. }));
        assert!(matches!(events[3], StreamEvent::Done));
    }

    /// Test that completion signal (Done event) is properly emitted
    #[tokio::test]
    async fn test_streaming_completion_signal_done_event() {
        let streaming_events = vec![
            StreamEvent::TextDelta {
                delta: "Final".to_string(),
            },
            StreamEvent::Done,
        ];

        let provider = MockProvider::with_streaming_responses(vec![streaming_events]);
        let mut response = provider.streaming_chat(test_request("test")).await.unwrap();

        let mut found_done = false;
        while let Some(event) = response.next_event().await {
            if matches!(event, StreamEvent::Done) {
                found_done = true;
                break;
            }
        }

        assert!(found_done, "Expected Done event to be present");
    }

    /// Test error handling in streaming
    #[tokio::test]
    async fn test_streaming_error_handling() {
        let streaming_events = vec![
            StreamEvent::TextDelta {
                delta: "Partial".to_string(),
            },
            StreamEvent::Error {
                error: "Connection reset".to_string(),
            },
            StreamEvent::Done,
        ];

        let provider = MockProvider::with_streaming_responses(vec![streaming_events]);
        let mut response = provider.streaming_chat(test_request("test")).await.unwrap();

        let mut found_error = false;
        while let Some(event) = response.next_event().await {
            if let StreamEvent::Error { .. } = event {
                found_error = true;
                break;
            }
        }

        assert!(found_error, "Expected Error event to be present");
    }

    /// Test streaming response with tool calls
    #[tokio::test]
    async fn test_streaming_with_tool_calls() {
        let streaming_events = vec![
            StreamEvent::TextDelta {
                delta: "Let me".to_string(),
            },
            StreamEvent::TextDelta {
                delta: " use a tool".to_string(),
            },
            StreamEvent::ToolCall {
                tool_call: ToolCall {
                    id: "tc123".to_string(),
                    name: "shell".to_string(),
                    arguments: serde_json::json!({"command": "ls"}),
                },
            },
            StreamEvent::Done,
        ];

        let provider = MockProvider::with_streaming_responses(vec![streaming_events]);
        let mut response = provider.streaming_chat(test_request("test")).await.unwrap();

        let mut found_tool_call = false;
        while let Some(event) = response.next_event().await {
            if let StreamEvent::ToolCall { .. } = event {
                found_tool_call = true;
                break;
            }
        }

        assert!(found_tool_call, "Expected ToolCall event to be present");
    }

    /// Test streaming response with usage info
    #[tokio::test]
    async fn test_streaming_with_usage_info() {
        let streaming_events = vec![
            StreamEvent::TextDelta {
                delta: "Response text".to_string(),
            },
            StreamEvent::Usage {
                usage: Usage {
                    input_tokens: 100,
                    output_tokens: 50,
                    cached_tokens: Some(25),
                    total_tokens: Some(175),
                },
            },
            StreamEvent::Done,
        ];

        let provider = MockProvider::with_streaming_responses(vec![streaming_events]);
        let mut response = provider.streaming_chat(test_request("test")).await.unwrap();

        let mut found_usage = false;
        while let Some(event) = response.next_event().await {
            if let StreamEvent::Usage { .. } = event {
                found_usage = true;
                break;
            }
        }

        assert!(found_usage, "Expected Usage event to be present");
    }

    /// Test empty streaming response
    #[tokio::test]
    async fn test_streaming_empty_response() {
        let provider = MockProvider::with_streaming_responses(vec![vec![]]);
        let mut response = provider.streaming_chat(test_request("test")).await.unwrap();
        let event = response.next_event().await;
        assert!(event.is_none(), "Expected no events for empty response");
    }

    /// Test streaming response reset functionality
    #[tokio::test]
    async fn test_streaming_response_reset() {
        let streaming_events = vec![
            StreamEvent::TextDelta {
                delta: "A".to_string(),
            },
            StreamEvent::TextDelta {
                delta: "B".to_string(),
            },
            StreamEvent::Done,
        ];

        let provider = MockProvider::with_streaming_responses(vec![streaming_events]);
        let mut response = provider.streaming_chat(test_request("test")).await.unwrap();

        let _ = response.next_event().await;
        let _ = response.next_event().await;
        response.reset();

        let mut count = 0;
        while response.next_event().await.is_some() {
            count += 1;
        }

        assert_eq!(count, 3, "Expected 3 events after reset");
    }

    /// Test streaming request model field
    #[tokio::test]
    async fn test_streaming_request_model_field() {
        let streaming_events = vec![
            StreamEvent::TextDelta {
                delta: "Test".to_string(),
            },
            StreamEvent::Done,
        ];

        let provider = MockProvider::with_streaming_responses(vec![streaming_events]);
        let request = test_request("claude-3-sonnet-4-20250501");

        assert_eq!(request.model, "claude-3-sonnet-4-20250501");

        let response = provider.streaming_chat(request).await.unwrap();
        assert!(!response.is_empty());
    }

    /// Test multiple streaming sessions
    #[tokio::test]
    async fn test_multiple_streaming_sessions() {
        let provider = MockProvider::with_streaming_responses(vec![
            vec![
                StreamEvent::TextDelta {
                    delta: "First".to_string(),
                },
                StreamEvent::Done,
            ],
            vec![
                StreamEvent::TextDelta {
                    delta: "Second".to_string(),
                },
                StreamEvent::Done,
            ],
        ]);

        let response1 = provider
            .streaming_chat(test_request("model-1"))
            .await
            .unwrap();
        let response2 = provider
            .streaming_chat(test_request("model-2"))
            .await
            .unwrap();

        assert!(!response1.is_empty());
        assert!(!response2.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_provider_with_text_response() {
        let provider = MockProvider::with_text_response("Hello, world!");
        let response = provider.chat(test_request("test")).await.unwrap();

        assert_eq!(response.choices[0].message.content, "Hello, world!");
    }

    #[tokio::test]
    async fn test_mock_provider_with_tool_call() {
        let provider = MockProvider::with_tool_call("shell", "tc123");
        let response = provider.chat(test_request("test")).await.unwrap();

        assert!(response.choices[0].message.tool_calls.is_some());
        let tool_calls = response.choices[0].message.tool_calls.as_ref().unwrap();
        assert_eq!(tool_calls[0].name, "shell");
        assert_eq!(tool_calls[0].id, "tc123");
    }

    #[test]
    fn test_mock_provider_supports_tool_calls() {
        let provider = MockProvider::with_text_response("test");
        assert!(provider.supports_tool_calls());
    }

    #[test]
    fn test_mock_provider_name() {
        let provider = MockProvider::with_text_response("test");
        assert_eq!(provider.provider_name(), "mock");
    }

    #[tokio::test]
    async fn test_mock_provider_multiple_responses() {
        let provider = MockProvider::new(vec![
            chat_response(
                "mock-response-1",
                "mock-model",
                "First",
                None,
                Usage {
                    input_tokens: 1,
                    output_tokens: 1,
                    cached_tokens: None,
                    total_tokens: Some(2),
                },
                Some("stop"),
            ),
            chat_response(
                "mock-response-2",
                "mock-model",
                "Second",
                None,
                Usage {
                    input_tokens: 1,
                    output_tokens: 1,
                    cached_tokens: None,
                    total_tokens: Some(2),
                },
                Some("stop"),
            ),
        ]);

        let request = test_request("test");

        let resp1 = provider.chat(request.clone()).await.unwrap();
        assert_eq!(resp1.choices[0].message.content, "First");

        let resp2 = provider.chat(request).await.unwrap();
        assert_eq!(resp2.choices[0].message.content, "Second");
    }

    #[tokio::test]
    async fn test_mock_provider_streaming() {
        let streaming_events = vec![vec![
            StreamEvent::TextDelta {
                delta: "Hello".to_string(),
            },
            StreamEvent::TextDelta {
                delta: " world".to_string(),
            },
            StreamEvent::Done,
        ]];

        let provider = MockProvider::with_streaming_responses(streaming_events);

        assert!(provider.supports_streaming());

        let response = provider.streaming_chat(test_request("test")).await.unwrap();
        assert_eq!(response.len(), 3);
    }
}
