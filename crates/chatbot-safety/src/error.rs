use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Safety error: {0}")]
    Safety(String),

    #[error("Sandbox error: {0}")]
    Sandbox(String),

    #[error("Approval denied: {0}")]
    ApprovalDenied(String),
}

pub type Result<T> = std::result::Result<T, Error>;
