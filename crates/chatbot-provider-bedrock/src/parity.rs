//! Parity tests for Bedrock provider.

#[cfg(test)]
mod tests {
    use crate::auth::BedrockAuthConfig;
    use crate::request::BedrockRequestBuilder;
    use crate::resume::BedrockResumeParser;
    use crate::stream::BedrockStreamParser;
    use crate::{AwsRegion, BedrockError};

    #[test]
    fn test_lib_exports() {
        // Ensure all exports work correctly
        let _ = crate::BedrockAuthBootstrap::default();
        let _ = BedrockRequestBuilder::new();
        let _ = BedrockStreamParser::new();
        let _ = BedrockResumeParser::new();
    }

    #[test]
    fn test_auth_config_default() {
        let config = BedrockAuthConfig::default();
        assert!(config.access_key_id.is_none());
        assert!(config.secret_access_key.is_none());
        assert!(config.use_sigv4);
    }

    #[test]
    fn test_region_default() {
        let region = AwsRegion::default();
        assert_eq!(region.as_str(), "us-east-1");
    }

    #[test]
    fn test_error_types() {
        let err = BedrockError::RequestBuild("test".to_string());
        assert!(err.to_string().contains("Request build error"));

        let err = BedrockError::StreamParse("test".to_string());
        assert!(err.to_string().contains("Stream parse error"));

        let err = BedrockError::AuthBootstrap("test".to_string());
        assert!(err.to_string().contains("Auth bootstrap error"));

        let err = BedrockError::ResumeParse("test".to_string());
        assert!(err.to_string().contains("Resume parse error"));

        let err = BedrockError::Region("test".to_string());
        assert!(err.to_string().contains("AWS region error"));
    }
}
