use thiserror::Error;

#[derive(Error, Debug, Clone)]
pub enum Error {
    #[error("Tool error: {0}")]
    Tool(String),

    #[error("Path not found: {0}")]
    PathNotFound(String),

    #[error("Not a directory: {0}")]
    NotADirectory(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("IO error: {0}")]
    IoError(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Binary file not allowed: {0}")]
    BinaryFile(String),

    #[error("File too large: {0}")]
    FileTooLarge(String),

    #[error("Path outside workspace: {0}")]
    OutsideWorkspace(String),

    #[error("Parse error: {0}")]
    Parse(String),

    #[error("Timeout: {0}")]
    Timeout(String),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Sandbox violation: {0}")]
    SandboxViolation(String),

    #[error("Policy denied: {0}")]
    PolicyDenied(String),

    #[error("Checkpoint required: {0}")]
    CheckpointRequired(String),

    #[error("Network denied: {0}")]
    NetworkDenied(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn category(&self) -> ErrorCategory {
        match self {
            Error::Tool(_) => ErrorCategory::Tool,
            Error::PathNotFound(_) => ErrorCategory::NotFound,
            Error::NotADirectory(_) => ErrorCategory::NotFound,
            Error::PermissionDenied(_) => ErrorCategory::Permission,
            Error::IoError(_) => ErrorCategory::Io,
            Error::InvalidInput(_) => ErrorCategory::Parse,
            Error::BinaryFile(_) => ErrorCategory::Permission,
            Error::FileTooLarge(_) => ErrorCategory::Policy,
            Error::OutsideWorkspace(_) => ErrorCategory::Sandbox,
            Error::Parse(_) => ErrorCategory::Parse,
            Error::Timeout(_) => ErrorCategory::Timeout,
            Error::Conflict(_) => ErrorCategory::Conflict,
            Error::SandboxViolation(_) => ErrorCategory::Sandbox,
            Error::PolicyDenied(_) => ErrorCategory::Policy,
            Error::CheckpointRequired(_) => ErrorCategory::Policy,
            Error::NetworkDenied(_) => ErrorCategory::Network,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCategory {
    Tool,
    NotFound,
    Permission,
    Io,
    Parse,
    Timeout,
    Conflict,
    Sandbox,
    Policy,
    Network,
}

impl ErrorCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            ErrorCategory::Tool => "tool",
            ErrorCategory::NotFound => "not_found",
            ErrorCategory::Permission => "permission",
            ErrorCategory::Io => "io",
            ErrorCategory::Parse => "parse",
            ErrorCategory::Timeout => "timeout",
            ErrorCategory::Conflict => "conflict",
            ErrorCategory::Sandbox => "sandbox",
            ErrorCategory::Policy => "policy",
            ErrorCategory::Network => "network",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_categories() {
        assert_eq!(
            Error::PathNotFound("foo".to_string()).category(),
            ErrorCategory::NotFound
        );
        assert_eq!(
            Error::PermissionDenied("foo".to_string()).category(),
            ErrorCategory::Permission
        );
        assert_eq!(
            Error::IoError("foo".to_string()).category(),
            ErrorCategory::Io
        );
        assert_eq!(
            Error::InvalidInput("foo".to_string()).category(),
            ErrorCategory::Parse
        );
        assert_eq!(
            Error::Timeout("foo".to_string()).category(),
            ErrorCategory::Timeout
        );
        assert_eq!(
            Error::Conflict("foo".to_string()).category(),
            ErrorCategory::Conflict
        );
        assert_eq!(
            Error::OutsideWorkspace("foo".to_string()).category(),
            ErrorCategory::Sandbox
        );
        assert_eq!(
            Error::PolicyDenied("foo".to_string()).category(),
            ErrorCategory::Policy
        );
    }

    #[test]
    fn test_error_category_as_str() {
        assert_eq!(ErrorCategory::NotFound.as_str(), "not_found");
        assert_eq!(ErrorCategory::Permission.as_str(), "permission");
        assert_eq!(ErrorCategory::Timeout.as_str(), "timeout");
    }
}
