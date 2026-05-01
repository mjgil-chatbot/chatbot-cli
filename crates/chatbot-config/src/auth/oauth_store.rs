use crate::config::auth::types::*;
use crate::{Config, ProviderConfig};

/// OAuth token storage and refresh helpers.
pub mod oauth_store {
    use super::*;

    /// Path for storing OAuth tokens.
    const OAUTH_TOKEN_DIR: &str = ".chatbot/auth";

    /// Store OAuth token for a provider.
    pub fn store_token(
        provider: &str,
        token: &str,
        refresh_token: Option<&str>,
    ) -> Result<PathBuf, AuthStorageError> {
        let token_path = token_path(provider);
        if let Some(parent) = token_path.parent() {
            fs::create_dir_all(parent).map_err(|e| AuthStorageError::Storage(e.to_string()))?;
        }

        let token_data = OAuthTokenData {
            access_token: token.to_string(),
            refresh_token: refresh_token.map(String::from),
            stored_at: std::time::SystemTime::now()
                .duration_since(std::time::SystemTime::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        };

        let json = serde_json::to_string(&token_data)
            .map_err(|e| AuthStorageError::Serialization(e.to_string()))?;

        // Set restrictive permissions (owner read/write only)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = fs::Permissions::from_mode(0o600);
            fs::set_permissions(&token_path, perms)
                .map_err(|e| AuthStorageError::Storage(e.to_string()))?;
        }

        fs::write(&token_path, json).map_err(|e| AuthStorageError::Storage(e.to_string()))?;

        Ok(token_path)
    }

    /// Load OAuth token for a provider.
    pub fn load_token(provider: &str) -> Result<OAuthTokenData, AuthStorageError> {
        let token_path = token_path(provider);
        let content = fs::read_to_string(&token_path)
            .map_err(|e| AuthStorageError::NotFound(format!("{}: {}", provider, e)))?;

        serde_json::from_str(&content).map_err(|e| AuthStorageError::Deserialization(e.to_string()))
    }

    /// Delete OAuth token for a provider.
    pub fn delete_token(provider: &str) -> Result<(), AuthStorageError> {
        let token_path = token_path(provider);
        if token_path.exists() {
            fs::remove_file(&token_path).map_err(|e| AuthStorageError::Storage(e.to_string()))?;
        }
        Ok(())
    }

    /// Check if token exists for a provider.
    pub fn has_token(provider: &str) -> bool {
        token_path(provider).exists()
    }

    pub(crate) fn token_path(provider: &str) -> PathBuf {
        if let Some(proj_dirs) = ProjectDirs::from("com", "chatbot-cli", "chatbot-cli") {
            proj_dirs
                .data_dir()
                .join(OAUTH_TOKEN_DIR)
                .join(format!("{}.json", provider))
        } else {
            PathBuf::from(format!("~/.chatbot/auth/{}.json", provider))
        }
    }
}