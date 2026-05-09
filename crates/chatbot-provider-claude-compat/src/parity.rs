//! Claude family parity tests.
//!
//! Tests to prove end-to-end Claude family parity (Claude, MiniMax, GLM).

#[cfg(test)]
mod tests {
    use crate::{
        get_overrides, normalize_provider_url, ClaudeAuthBootstrap, ClaudeRequestBuilder,
        ClaudeResumeParser, ClaudeStreamParser, GlmRequestBuilder, MiniMaxRequestBuilder,
    };

    /// Test that all Claude family components can be instantiated.
    #[test]
    fn test_claude_family_components_instantiation() {
        // Claude request builder
        let request = ClaudeRequestBuilder::new("claude-3-5-sonnet-20241022")
            .with_temperature(0.7)
            .add_user_message("Hello")
            .build();
        assert_eq!(request["model"], "claude-3-5-sonnet-20241022");

        // Stream parser
        let _stream_parser = ClaudeStreamParser::new();

        // Auth bootstrap
        let auth = ClaudeAuthBootstrap::from_api_key("sk-ant-...");
        assert!(auth.validate().is_ok());

        // Resume parser
        let resume_parser = ClaudeResumeParser::new();
        assert!(!resume_parser.has_resume_state());
    }

    /// Test MiniMax components.
    #[test]
    fn test_minimax_components() {
        let request = MiniMaxRequestBuilder::new("MiniMax-M2.7")
            .with_temperature(0.8)
            .add_user_message("Hello")
            .build();
        assert_eq!(request["model"], "MiniMax-M2.7");

        // MiniMax uses sk- prefixed keys like Claude
        let auth = ClaudeAuthBootstrap::from_api_key("sk-minimax-...");
        assert!(auth.validate().is_ok());

        let resume_parser = ClaudeResumeParser::new();
        assert!(!resume_parser.has_resume_state());
    }

    /// Test GLM components.
    #[test]
    fn test_glm_components() {
        let request = GlmRequestBuilder::new("glm-4")
            .with_temperature(0.9)
            .add_user_message("Hello")
            .build();
        assert_eq!(request["model"], "glm-4");

        // GLM also uses sk- prefixed keys like Claude
        let auth = ClaudeAuthBootstrap::from_api_key("sk-glm-...");
        assert!(auth.validate().is_ok());

        let resume_parser = ClaudeResumeParser::new();
        assert!(!resume_parser.has_resume_state());
    }

    /// Test Claude request to stream flow.
    #[test]
    fn test_claude_request_stream_flow() {
        let request = ClaudeRequestBuilder::new("claude-3-5-sonnet-20241022")
            .with_temperature(0.7)
            .with_max_tokens(2048)
            .add_user_message("Hello")
            .build();

        assert_eq!(request["model"], "claude-3-5-sonnet-20241022");

        let mut parser = ClaudeStreamParser::new();
        let sse_data = r#"data: {"type": "content_block","content_block":{"type":"text","text":"Hello"}}
data: {"type": "content_block","content_block":{"type":"text","text":" world"}}
data: {"type": "message_delta","delta":{"stop_reason":"end_turn"}}"#;
        let events = parser.parse_sse(sse_data);
        assert!(!events.is_empty());
    }

    /// Test Claude auth and resume flow.
    #[test]
    fn test_claude_auth_resume_flow() {
        let auth = ClaudeAuthBootstrap::from_api_key("sk-ant-...");
        assert!(auth.validate().is_ok());

        let mut resume_parser = ClaudeResumeParser::new();
        let response = serde_json::json!({
            "id": "msg_123",
            "type": "message",
            "role": "assistant",
            "content": [{"type": "text", "text": "Hi"}]
        });

        let handle = resume_parser.parse_response(&response);
        assert!(handle.is_ok());
        assert!(resume_parser.has_resume_state());

        let continuation = resume_parser.build_continuation("");
        assert!(continuation.is_ok());
    }

    /// Test MiniMax overrides configuration.
    #[test]
    fn test_minimax_overrides() {
        let overrides = get_overrides("minimax");
        assert!(overrides.is_some());
        let o = overrides.unwrap();
        assert_eq!(o.provider_id, "minimax");
        assert!(o.base_url.is_some());

        // Test URL normalization
        let normalized = normalize_provider_url("minimax", "https://api.minimax.io");
        assert_eq!(normalized, "https://api.minimax.io/anthropic/v1");
    }

    /// Test GLM overrides configuration.
    #[test]
    fn test_glm_overrides() {
        let overrides = get_overrides("glm");
        assert!(overrides.is_some());
        let o = overrides.unwrap();
        assert_eq!(o.provider_id, "zhipu"); // GLM maps to zhipu
        assert!(o.base_url.is_some());

        // Test URL normalization
        let normalized = normalize_provider_url("glm", "https://open.bigmodel.cn/api/paas");
        assert_eq!(normalized, "https://open.bigmodel.cn/api/paas/v4");
    }

    /// Test provider overrides discovery.
    #[test]
    fn test_get_overrides_function() {
        let minimax_overrides = get_overrides("minimax");
        assert!(minimax_overrides.is_some());

        let glm_overrides = get_overrides("glm");
        assert!(glm_overrides.is_some());

        let claude_overrides = get_overrides("claude");
        assert!(claude_overrides.is_none()); // No special overrides for Claude
    }

    /// Test URL normalization.
    #[test]
    fn test_normalize_provider_url() {
        // MiniMax URL normalization
        let mm_url = normalize_provider_url("minimax", "https://api.minimax.io/anthropic");
        assert_eq!(mm_url, "https://api.minimax.io/anthropic/v1");

        // GLM URL normalization
        let glm_url = normalize_provider_url("glm", "https://open.bigmodel.cn/api/paas/v1");
        assert!(glm_url.contains("/v4"));

        // Unknown provider returns unchanged
        let unknown = normalize_provider_url("unknown", "https://example.com");
        assert_eq!(unknown, "https://example.com");
    }

    /// Test Claude event normalization.
    #[test]
    fn test_claude_event_normalization() {
        let mut parser = ClaudeStreamParser::new();

        // Test text event - use data: prefix format for SSE
        let text_event = "data: {\"type\": \"content_block\",\"content_block\":{\"type\":\"text\",\"text\":\"Hello\"}}";
        let events = parser.parse_sse(text_event);
        assert!(!events.is_empty());

        // Test tool use event
        let tool_event = "data: {\"type\": \"content_block\",\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_123\",\"name\":\"read_file\",\"input\":{\"path\":\"/test\"}}}";
        let events = parser.parse_sse(tool_event);
        assert!(!events.is_empty());

        // Test usage event
        let usage_event = "data: {\"type\": \"message_delta\",\"usage\":{\"input_tokens\":100,\"output_tokens\":50},\"delta\":{}}";
        let events = parser.parse_sse(usage_event);
        assert!(!events.is_empty());
    }

    /// Test request-response cycle for all Claude family providers.
    #[test]
    fn test_claude_family_request_response_cycle() {
        // Claude
        let claude_req = ClaudeRequestBuilder::new("claude-3-5-sonnet-20241022")
            .with_temperature(0.5)
            .add_user_message("What is rust?")
            .build();
        assert_eq!(claude_req["model"], "claude-3-5-sonnet-20241022");

        // MiniMax
        let mm_req = MiniMaxRequestBuilder::new("MiniMax-M2.7")
            .with_temperature(0.6)
            .add_user_message("What is rust?")
            .build();
        assert_eq!(mm_req["model"], "MiniMax-M2.7");

        // GLM
        let glm_req = GlmRequestBuilder::new("glm-4")
            .with_temperature(0.7)
            .add_user_message("What is rust?")
            .build();
        assert_eq!(glm_req["model"], "glm-4");

        // Verify all have messages
        assert!(claude_req["messages"].as_array().is_some());
        assert!(mm_req["messages"].as_array().is_some());
        assert!(glm_req["messages"].as_array().is_some());
    }
}
