//! Azure OpenAI provider compatibility tests.

use crate::{
    AzureAuthBootstrap, AzureConfigOverrides, AzureRequestBuilder, AzureResumeParser,
    AzureStreamParser,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auth_bootstrap_parity() {
        let bootstrap = AzureAuthBootstrap::default_config();
        assert!(!bootstrap.has_credentials());
    }

    #[test]
    fn test_request_builder_parity() {
        let builder = AzureRequestBuilder::new();
        let messages = vec![];
        let result = builder.build_chat_request(&messages, None, "gpt-4");
        assert!(result.is_ok());
    }

    #[test]
    fn test_stream_parser_parity() {
        let mut parser = AzureStreamParser::new();
        let result = parser.parse_line("data: [DONE]");
        assert!(result.is_ok());
        assert!(matches!(
            result.unwrap(),
            Some(crate::stream::StreamEvent::Done)
        ));
    }

    #[test]
    fn test_resume_parser_parity() {
        let mut parser = AzureResumeParser::new();
        parser.set_session_id("test-session");
        let token = parser.generate_resume_token();
        assert!(token.is_ok());
    }

    #[test]
    fn test_config_overrides_parity() {
        let overrides = AzureConfigOverrides::default();
        assert!(overrides.endpoint.is_none());
        assert!(overrides.api_version.is_none());
        assert!(overrides.deployment.is_none());
    }

    #[test]
    fn test_azure_provider_parity_full() {
        // Test full integration path
        let bootstrap = AzureAuthBootstrap::default_config();
        assert!(!bootstrap.has_credentials());

        let builder = AzureRequestBuilder::new();
        let request = builder.build_chat_request(&[], None, "gpt-4o");
        assert!(request.is_ok());

        let parser = AzureStreamParser::new();
        assert!(!parser.is_complete());
    }
}
