//! Vertex AI provider compatibility tests.

use crate::{
    VertexAuthBootstrap, VertexConfigOverrides, VertexRequestBuilder, VertexResumeParser,
    VertexStreamParser,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auth_bootstrap_parity() {
        let bootstrap = VertexAuthBootstrap::default_config();
        assert!(!bootstrap.has_credentials());
    }

    #[test]
    fn test_request_builder_parity() {
        let builder = VertexRequestBuilder::new();
        let messages = vec![];
        let result = builder.build_chat_request(&messages, None, "gemini-1.5-pro");
        assert!(result.is_ok());
    }

    #[test]
    fn test_stream_parser_parity() {
        let mut parser = VertexStreamParser::new();
        let result = parser.parse_line("data: [DONE]");
        assert!(result.is_ok());
        assert!(matches!(
            result.unwrap(),
            Some(crate::stream::StreamEvent::Done)
        ));
    }

    #[test]
    fn test_resume_parser_parity() {
        let mut parser = VertexResumeParser::new();
        parser.set_session_id("test-session");
        let token = parser.generate_resume_token();
        assert!(token.is_ok());
    }

    #[test]
    fn test_config_overrides_parity() {
        let overrides = VertexConfigOverrides::default();
        assert!(overrides.project_id.is_none());
        assert!(overrides.location.is_none());
        assert!(overrides.api_version.is_none());
    }

    #[test]
    fn test_vertex_provider_parity_full() {
        // Test full integration path
        let bootstrap = VertexAuthBootstrap::default_config();
        assert!(!bootstrap.has_credentials());

        let builder = VertexRequestBuilder::new();
        let request = builder.build_chat_request(&[], None, "gemini-1.5-pro");
        assert!(request.is_ok());

        let parser = VertexStreamParser::new();
        assert!(!parser.is_complete());
    }
}
