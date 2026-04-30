//! SSO/OAuth 2.0 authentication interface for provider configuration.

use serde::{Deserialize, Serialize};

/// OAuth 2.0 flow provider trait.
pub trait OAuthProvider: Send + Sync {
    /// Start the authorization flow.
    fn start_auth(&self, auth_params: &AuthParams) -> Result<AuthUrl, OAuthError>;

    /// Exchange authorization code for tokens.
    fn exchange_code(&self, _code: &str) -> Result<TokenResponse, OAuthError> {
        Err(OAuthError::NetworkError(
            "Not implemented - use HTTP client".to_string(),
        ))
    }

    /// Refresh an access token.
    fn refresh_token(&self, _refresh_token: &str) -> Result<TokenResponse, OAuthError> {
        Err(OAuthError::NetworkError(
            "Not implemented - use HTTP client".to_string(),
        ))
    }

    /// Revoke tokens.
    fn revoke_token(&self, _token: &str) -> Result<(), OAuthError> {
        Ok(())
    }

    /// Get the provider name.
    fn provider_name(&self) -> &str;
}

/// Authentication parameters for OAuth flow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthParams {
    /// Client ID.
    pub client_id: String,
    /// Authorization endpoint URL.
    pub auth_url: String,
    /// Token endpoint URL.
    pub token_url: String,
    /// Redirect URI.
    pub redirect_uri: String,
    /// OAuth scopes.
    pub scopes: Vec<String>,
    /// State parameter for CSRF protection.
    pub state: Option<String>,
}

impl AuthParams {
    /// Create new auth params.
    pub fn new(
        client_id: impl Into<String>,
        auth_url: impl Into<String>,
        token_url: impl Into<String>,
        redirect_uri: impl Into<String>,
    ) -> Self {
        Self {
            client_id: client_id.into(),
            auth_url: auth_url.into(),
            token_url: token_url.into(),
            redirect_uri: redirect_uri.into(),
            scopes: Vec::new(),
            state: None,
        }
    }

    /// Add a scope.
    pub fn with_scope(mut self, scope: impl Into<String>) -> Self {
        self.scopes.push(scope.into());
        self
    }

    /// Add state parameter.
    pub fn with_state(mut self, state: impl Into<String>) -> Self {
        self.state = Some(state.into());
        self
    }
}

/// Authorization URL with optional PKCE parameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUrl {
    /// The authorization URL.
    pub url: String,
    /// PKCE code challenge (if applicable).
    pub code_challenge: Option<String>,
    /// PKCE code verifier (if applicable).
    pub code_verifier: Option<String>,
    /// State parameter.
    pub state: String,
}

/// Token response from OAuth provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenResponse {
    /// Access token.
    pub access_token: String,
    /// Token type (usually "Bearer").
    pub token_type: String,
    /// Expiration in seconds.
    pub expires_in: u64,
    /// Refresh token.
    pub refresh_token: Option<String>,
    /// Issued scopes.
    pub scope: Option<String>,
}

impl TokenResponse {
    /// Check if token is expired given an issued_at timestamp.
    pub fn is_expired(&self, issued_at_secs: u64) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        now >= issued_at_secs + self.expires_in
    }

    /// Check if token is near expiration (within 5 minutes).
    pub fn is_near_expiry(&self, issued_at_secs: u64) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let expiry_threshold = self.expires_in.saturating_sub(300);
        now >= issued_at_secs + expiry_threshold
    }

    /// Create a new token response.
    pub fn new(access_token: String, expires_in: u64) -> Self {
        Self {
            access_token,
            token_type: "Bearer".to_string(),
            expires_in,
            refresh_token: None,
            scope: None,
        }
    }

    /// Create with refresh token.
    pub fn with_refresh_token(mut self, refresh_token: String) -> Self {
        self.refresh_token = Some(refresh_token);
        self
    }
}

/// OAuth errors that can occur.
#[derive(Debug, Clone)]
pub enum OAuthError {
    /// Authentication failed.
    AuthFailed(String),
    /// Token exchange failed.
    TokenExchange(String),
    /// Refresh failed.
    RefreshFailed(String),
    /// Revocation failed.
    RevocationFailed(String),
    /// Invalid state parameter.
    InvalidState,
    /// Network error.
    NetworkError(String),
    /// Configuration error.
    ConfigError(String),
}

impl std::fmt::Display for OAuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::result::Result<(), std::fmt::Error> {
        match self {
            OAuthError::AuthFailed(msg) => write!(f, "Authentication failed: {}", msg),
            OAuthError::TokenExchange(msg) => write!(f, "Token exchange failed: {}", msg),
            OAuthError::RefreshFailed(msg) => write!(f, "Token refresh failed: {}", msg),
            OAuthError::RevocationFailed(msg) => write!(f, "Token revocation failed: {}", msg),
            OAuthError::InvalidState => write!(f, "Invalid state parameter in OAuth response"),
            OAuthError::NetworkError(msg) => write!(f, "Network error: {}", msg),
            OAuthError::ConfigError(msg) => write!(f, "Configuration error: {}", msg),
        }
    }
}

impl std::error::Error for OAuthError {}

/// PKCE code challenge methods.
#[derive(Debug, Clone, Copy)]
pub enum CodeChallengeMethod {
    /// S256 challenge method.
    S256,
    /// Plain challenge method.
    Plain,
}

/// Generate PKCE code verifier and challenge.
pub fn generate_pkce() -> (String, String) {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};

    let verifier: String = (0..64)
        .map(|_| {
            let charset = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
            let idx = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos() as usize;
            charset[idx % charset.len()] as char
        })
        .collect();

    let challenge = URL_SAFE_NO_PAD.encode(verifier.as_bytes());
    (verifier, challenge)
}

/// Generic OAuth provider for standard OAuth 2.0 flows.
#[derive(Debug, Clone)]
pub struct GenericOAuthProvider {
    name: String,
    auth_url: String,
    token_url: String,
    client_id: String,
    client_secret: Option<String>,
}

impl GenericOAuthProvider {
    /// Create a new generic OAuth provider.
    pub fn new(
        name: impl Into<String>,
        auth_url: impl Into<String>,
        token_url: impl Into<String>,
        client_id: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            auth_url: auth_url.into(),
            token_url: token_url.into(),
            client_id: client_id.into(),
            client_secret: None,
        }
    }

    /// Set the client secret.
    pub fn with_secret(mut self, secret: impl Into<String>) -> Self {
        self.client_secret = Some(secret.into());
        self
    }

    /// Get the auth URL.
    pub fn auth_url(&self) -> &str {
        &self.auth_url
    }

    /// Get the token URL.
    pub fn token_url(&self) -> &str {
        &self.token_url
    }
}

impl OAuthProvider for GenericOAuthProvider {
    fn start_auth(&self, auth_params: &AuthParams) -> Result<AuthUrl, OAuthError> {
        let (_verifier, challenge) = generate_pkce();
        let state = auth_params.state.clone().unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
                .to_string()
        });

        let mut url = format!("{}?", self.auth_url);
        url.push_str(&format!(
            "client_id={}",
            urlencoding::encode(&self.client_id)
        ));
        url.push_str(&format!(
            "&redirect_uri={}",
            urlencoding::encode(&auth_params.redirect_uri)
        ));
        url.push_str("&response_type=code");
        url.push_str(&format!("&state={}", urlencoding::encode(&state)));
        url.push_str(&format!(
            "&code_challenge={}",
            urlencoding::encode(&challenge)
        ));
        url.push_str("&code_challenge_method=S256");

        if !auth_params.scopes.is_empty() {
            url.push_str(&format!(
                "&scope={}",
                urlencoding::encode(&auth_params.scopes.join(" "))
            ));
        }

        Ok(AuthUrl {
            url,
            code_challenge: Some(challenge),
            code_verifier: None,
            state,
        })
    }

    fn provider_name(&self) -> &str {
        &self.name
    }
}

/// OAuth integration with provider configuration.
#[derive(Debug, Clone)]
pub struct OAuthProviderConfig {
    /// Provider name.
    pub name: String,
    /// Auth params.
    pub auth_params: AuthParams,
}

impl OAuthProviderConfig {
    /// Create a new OAuth provider config.
    pub fn new(
        name: impl Into<String>,
        auth_url: impl Into<String>,
        token_url: impl Into<String>,
        client_id: impl Into<String>,
        redirect_uri: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            auth_params: AuthParams::new(client_id, auth_url, token_url, redirect_uri),
        }
    }

    /// Add a scope.
    pub fn add_scope(&mut self, scope: impl Into<String>) {
        self.auth_params.scopes.push(scope.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auth_params_new() {
        let params = AuthParams::new(
            "client-123",
            "https://auth.example.com/authorize",
            "https://auth.example.com/token",
            "http://localhost/callback",
        );
        assert_eq!(params.client_id, "client-123");
        assert!(params.scopes.is_empty());
    }

    #[test]
    fn test_auth_params_with_scope() {
        let params = AuthParams::new("id", "auth", "token", "redirect")
            .with_scope("read")
            .with_scope("write");
        assert_eq!(params.scopes.len(), 2);
    }

    #[test]
    fn test_token_response_is_expired() {
        let token = TokenResponse::new("test-token".to_string(), 3600);
        let issued_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        // Set issued 3700 seconds ago - should be expired
        assert!(token.is_expired(issued_at - 3700));
        assert!(!token.is_expired(issued_at));
    }

    #[test]
    fn test_token_response_is_near_expiry() {
        let token = TokenResponse::new("test-token".to_string(), 3600);
        let issued_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        // Set issued 3500 seconds ago (100 seconds before expiry)
        assert!(token.is_near_expiry(issued_at - 3500));
        assert!(!token.is_near_expiry(issued_at));
    }

    #[test]
    fn test_token_response_new() {
        let token = TokenResponse::new("access-123".to_string(), 1800);
        assert_eq!(token.access_token, "access-123");
        assert_eq!(token.token_type, "Bearer");
        assert_eq!(token.expires_in, 1800);
        assert!(token.refresh_token.is_none());
    }

    #[test]
    fn test_oauth_error_display() {
        let err = OAuthError::AuthFailed("Bad credentials".to_string());
        assert!(err.to_string().contains("Authentication failed"));
    }

    #[test]
    fn test_oauth_provider_config() {
        let mut config = OAuthProviderConfig::new(
            "test-provider",
            "https://auth.example.com/authorize",
            "https://auth.example.com/token",
            "client-id",
            "http://localhost/callback",
        );
        config.add_scope("email");
        assert_eq!(config.name, "test-provider");
        assert_eq!(config.auth_params.scopes.len(), 1);
    }

    #[test]
    fn test_generate_pkce() {
        let (verifier, challenge) = generate_pkce();
        assert!(!verifier.is_empty());
        assert!(!challenge.is_empty());
        assert_ne!(verifier, challenge);
    }

    #[test]
    fn test_generic_oauth_provider() {
        let provider = GenericOAuthProvider::new(
            "test",
            "https://auth.example.com/authorize",
            "https://auth.example.com/token",
            "my-client-id",
        );
        assert_eq!(provider.provider_name(), "test");
    }

    #[test]
    fn test_generic_oauth_start_auth() {
        let provider = GenericOAuthProvider::new(
            "google",
            "https://accounts.google.com/o/oauth2/v2/auth",
            "https://oauth2.googleapis.com/token",
            "client-id",
        );
        let params = AuthParams::new(
            "client-id",
            provider.auth_url(),
            "",
            "http://localhost/callback",
        )
        .with_scope("email")
        .with_state("random-state");

        let auth_url = provider.start_auth(&params);
        assert!(auth_url.is_ok());
        let url = auth_url.unwrap();
        assert!(url.url.contains("client_id="));
        assert!(url.url.contains("code_challenge="));
        assert_eq!(url.state, "random-state");
    }

    #[test]
    fn test_generic_oauth_provider_with_secret() {
        let provider = GenericOAuthProvider::new(
            "github",
            "https://github.com/login/oauth/authorize",
            "https://github.com/login/oauth/access_token",
            "client-id",
        )
        .with_secret("secret-value");
        assert_eq!(provider.provider_name(), "github");
    }
}
