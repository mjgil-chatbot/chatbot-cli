use std::fmt::Debug;
use thiserror::Error;

/// Plugin initialization error
#[derive(Error, Debug)]
pub enum PluginError {
    #[error("Plugin initialization failed: {0}")]
    Init(String),

    #[error("Plugin not found: {0}")]
    NotFound(String),

    #[error("Plugin already registered: {0}")]
    AlreadyRegistered(String),

    #[error("Plugin activation failed: {0}")]
    Activation(String),

    #[error("Plugin deactivated: {0}")]
    Deactivated(String),
}

/// Result type for plugin operations
pub type PluginResult<T> = std::result::Result<T, PluginError>;
