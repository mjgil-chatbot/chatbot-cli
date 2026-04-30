use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Provider error: {0}")]
    Provider(String),

    #[error("Tool error: {0}")]
    Tool(String),

    #[error("Sandbox error: {0}")]
    Sandbox(String),

    #[error("Permissions error: {0}")]
    Permissions(String),

    #[error("Protocol error: {0}")]
    Protocol(String),

    #[error("State error: {0}")]
    State(String),

    #[error("UI error: {0}")]
    UI(String),
}

pub type Result<T> = std::result::Result<T, Error>;
