//! Codex family parity tests.
//!
//! Tests to prove end-to-end Codex family parity (Codex and Nvidia).

#[cfg(test)]
mod tests {
    use crate::{
        CodexAuthBootstrap, CodexRequestBuilder, CodexResumeParser, CodexStreamParser,
        NvidiaAuthBootstrap, NvidiaRequestBuilder,
    };

    /// Test that all Codex family components can be instantiated.
    #[test]
    fn test_codex_family_components_instantiation() {
        // Codex request builder
        let request = CodexRequestBuilder::new("gpt-4o")
            .with_temperature(0.7)
            .add_user_message("Hello")
            .build();
        assert_eq!(request["model"], "gpt-4o");

        // Stream parser
        let _stream_parser = CodexStreamParser::new();

        // Auth bootstrap - Codex uses sk- prefix
        let auth = CodexAuthBootstrap::from_api_key("sk-codex-...");
        assert!(auth.validate().is_ok());

        // Resume parser
        let resume_parser = CodexResumeParser::new();
        assert!(!resume_parser.has_resume_state());
    }

    /// Test Nvidia components.
    #[test]
    fn test_nvidia_components() {
        let request = NvidiaRequestBuilder::new("nvidia/llama-3.1-nemotron-70b-instruct")
            .with_temperature(0.8)
            .add_user_message("Hello")
            .build();
        assert_eq!(request["model"], "nvidia/llama-3.1-nemotron-70b-instruct");

        let auth = NvidiaAuthBootstrap::from_api_key("nvapi-...");
        assert!(auth.validate().is_ok());

        let resume_parser = CodexResumeParser::new();
        assert!(!resume_parser.has_resume_state());
    }

    /// Test Codex request to stream flow.
    #[test]
    fn test_codex_request_stream_flow() {
        let request = CodexRequestBuilder::new("gpt-4o")
            .with_temperature(0.7)
            .with_max_tokens(2048)
            .add_user_message("Hello")
            .build();

        assert_eq!(request["model"], "gpt-4o");

        let mut parser = CodexStreamParser::new();
        // OpenAI-style SSE format with data: prefix
        let sse_data = "data: {\"choices\": [{\"delta\": {\"content\": \"Hello\"}, \"index\": 0}]}\ndata: {\"choices\": [{\"delta\": {\"content\": \" world\"}, \"index\": 0}]}\ndata: [DONE]";
        let events = parser.parse_sse(sse_data);
        assert!(!events.is_empty());
    }

    /// Test Codex auth and resume flow.
    #[test]
    fn test_codex_auth_resume_flow() {
        let auth = CodexAuthBootstrap::from_api_key("sk-codex-...");
        assert!(auth.validate().is_ok());

        let mut resume_parser = CodexResumeParser::new();
        let response = serde_json::json!({
            "id": "chatcmpl_123",
            "model": "gpt-4o",
            "choices": [{"message": {"role": "assistant", "content": "Hi"}}]
        });

        let handle = resume_parser.parse_response(&response);
        assert!(handle.is_ok());
        assert!(resume_parser.has_resume_state());

        use crate::resume::Message;
        let continuation = resume_parser.build_continuation(vec![Message {
            role: "user".to_string(),
            content: "Continue please".to_string(),
        }]);
        assert!(continuation.is_ok());
    }

    /// Test Nvidia auth bootstrap.
    #[test]
    fn test_nvidia_auth_bootstrap() {
        let auth = NvidiaAuthBootstrap::from_api_key("nvapi-abc123XYZ");
        assert!(auth.validate().is_ok());
        assert!(auth.api_key().starts_with("nvapi-"));
    }

    /// Test Codex auth bootstrap.
    #[test]
    fn test_codex_auth_bootstrap() {
        let auth = CodexAuthBootstrap::from_api_key("sk-codex-testkey");
        assert!(auth.validate().is_ok());
        let header = auth.auth_header();
        assert!(header.starts_with("Bearer "));
    }

    /// Test Nvidia request building.
    #[test]
    fn test_nvidia_request_building() {
        let request = NvidiaRequestBuilder::new("nvidia/llama-3.1-nemotron-70b-instruct")
            .with_temperature(0.9)
            .with_max_tokens(4096)
            .add_user_message("What is CUDA?")
            .build();

        assert_eq!(request["model"], "nvidia/llama-3.1-nemotron-70b-instruct");
        let temp = request["temperature"].as_f64().unwrap();
        assert!((temp - 0.9).abs() < 0.001);
        assert_eq!(request["max_tokens"], 4096);
    }

    /// Test Codex event normalization.
    #[test]
    fn test_codex_event_normalization() {
        let mut parser = CodexStreamParser::new();

        // Test content delta
        let text_event =
            "data: {\"choices\": [{\"delta\": {\"content\": \"Hello\"}, \"index\": 0}]}";
        let events = parser.parse_sse(text_event);
        assert!(!events.is_empty());

        // Test tool call event
        let tool_event = "data: {\"choices\": [{\"delta\": {\"tool_calls\": [{\"id\": \"call_123\", \"function\": {\"name\": \"bash\", \"arguments\": {\"cmd\": \"ls\"}}}]}}]}";
        let events = parser.parse_sse(tool_event);
        assert!(!events.is_empty());

        // Test usage event
        let usage_event = "data: {\"usage\": {\"prompt_tokens\": 100, \"completion_tokens\": 50, \"total_tokens\": 150}}";
        let events = parser.parse_sse(usage_event);
        assert!(!events.is_empty());
    }

    /// Test request-response cycle for Codex family providers.
    #[test]
    fn test_codex_family_request_response_cycle() {
        // Codex
        let codex_req = CodexRequestBuilder::new("gpt-4o")
            .with_temperature(0.5)
            .add_user_message("What is rust?")
            .build();
        assert_eq!(codex_req["model"], "gpt-4o");

        // Nvidia
        let nvidia_req = NvidiaRequestBuilder::new("nvidia/llama-3.1-nemotron-70b-instruct")
            .with_temperature(0.6)
            .add_user_message("What is rust?")
            .build();
        assert_eq!(
            nvidia_req["model"],
            "nvidia/llama-3.1-nemotron-70b-instruct"
        );

        // Verify all have messages
        assert!(codex_req["messages"].as_array().is_some());
        assert!(nvidia_req["messages"].as_array().is_some());
    }

    /// Test done marker parsing.
    #[test]
    fn test_codex_done_marker() {
        let mut parser = CodexStreamParser::new();
        let events = parser.parse_sse("data: [DONE]");
        assert!(!events.is_empty());
    }
}
