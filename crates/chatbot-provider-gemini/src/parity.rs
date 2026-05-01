//! Gemini parity tests.
//!
//! Tests to prove end-to-end Gemini parity within the runtime system.

#[cfg(test)]
mod tests {
    use crate::{
        GeminiAuthBootstrap, GeminiProviderHooks, GeminiRequestBuilder, GeminiResumeParser,
        GeminiStreamParser,
    };

    /// Test that all Gemini components can be instantiated together.
    #[test]
    fn test_gemini_components_instantiation() {
        // Request builder
        let request_builder = GeminiRequestBuilder::new("gemini-1.5-pro");
        assert_eq!(request_builder.build()["model"], "gemini-1.5-pro");

        // Stream parser
        let _stream_parser = GeminiStreamParser::new();

        // Auth bootstrap
        let auth = GeminiAuthBootstrap::from_api_key("test-key");
        assert!(auth.validate().is_ok());

        // Resume parser
        let resume_parser = GeminiResumeParser::new();
        assert!(!resume_parser.has_resume_state());
    }

    /// Test Gemini request to stream parsing flow.
    #[test]
    fn test_gemini_request_stream_flow() {
        let request = GeminiRequestBuilder::new("gemini-1.5-pro")
            .with_temperature(0.7)
            .with_max_tokens(2048)
            .add_user_message("Hello")
            .build();

        assert_eq!(request["model"], "gemini-1.5-pro");
        // Use approximate comparison for floating point
        let temp = request["generationConfig"]["temperature"].as_f64().unwrap();
        assert!((temp - 0.7).abs() < 0.001);

        let mut parser = GeminiStreamParser::new();
        // Gemini SSE uses JSON lines format without "data:" prefix
        let sse_data = r#"{"candidates": [{"content": {"parts": [{"text": "Hi"}]}}]}"#;
        let events = parser.parse_sse(sse_data);
        assert!(!events.is_empty());
    }

    /// Test Gemini auth and resume flow.
    #[test]
    fn test_gemini_auth_resume_flow() {
        let auth = GeminiAuthBootstrap::from_api_key("AIza...");
        assert!(auth.validate().is_ok());

        let mut resume_parser = GeminiResumeParser::new();
        let response = serde_json::json!({
            "modelVersion": "gemini-1.5-pro",
            "promptFeedback": {"safetyRatings": []}
        });

        let handle = resume_parser.parse_response(&response);
        assert!(handle.is_ok());
        assert!(resume_parser.has_resume_state());

        let continuation = resume_parser.build_continuation(vec![]);
        assert!(continuation.is_ok());
    }

    /// Test Gemini provider hooks workspace integration.
    #[test]
    fn test_gemini_hooks_workspace_integration() {
        let hooks = GeminiProviderHooks::new(None);
        assert!(hooks.workspace_root().is_none());

        let settings = hooks.discover_settings();
        assert!(settings.settings_dir.as_os_str().is_empty());

        let overrides = hooks.build_config_overrides();
        assert!(overrides.is_none());
    }

    /// Test Gemini parity with event structure.
    #[test]
    fn test_gemini_event_normalization() {
        let mut parser = GeminiStreamParser::new();

        // Test text event - Gemini JSON lines format
        let text_event = r#"{"candidates": [{"content": {"parts": [{"text": "Hello"}]}}]}"#;
        let events = parser.parse_sse(text_event);
        assert!(!events.is_empty());

        // Test tool call event
        let tool_event = r#"{"candidates": [{"content": {"parts": [{"functionCall": {"id": "call_123", "name": "read_file", "args": {"path": "/test"}}}]}}]}"#;
        let events = parser.parse_sse(tool_event);
        assert!(!events.is_empty());

        // Test usage event
        let usage_event = r#"{"usageMetadata": {"promptTokenCount": 100, "candidatesTokenCount": 50, "totalTokenCount": 150}}"#;
        let events = parser.parse_sse(usage_event);
        assert!(!events.is_empty());
    }

    /// Test that Gemini components work together in a request-response cycle.
    #[test]
    fn test_gemini_request_response_cycle() {
        // Build request
        let request = GeminiRequestBuilder::new("gemini-1.5-flash")
            .with_temperature(0.5)
            .add_user_message("What is rust?")
            .with_safety_settings(vec![crate::request::SafetySetting {
                category: "HARM_CATEGORY_DANGEROUS".to_string(),
                threshold: "BLOCK_ONLY_HIGH".to_string(),
            }])
            .build();

        assert_eq!(request["model"], "gemini-1.5-flash");
        assert!(request.get("safetySettings").is_some());

        // Parse response
        let mut parser = GeminiResumeParser::new();
        let response = serde_json::json!({
            "modelVersion": "gemini-1.5-flash",
            "promptFeedback": {"safetyRatings": []}
        });

        let handle = parser.parse_response(&response);
        assert!(handle.is_ok());

        // Build continuation
        let continuation = parser.build_continuation(vec![]);
        assert!(continuation.is_ok());
    }
}
