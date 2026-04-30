use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ids::{RequestId, SessionId};

/// Structured error code for all chatbot-core errors
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCode {
    // Agent errors (1xxx)
    AgentError = 1000,
    AgentMaxIterations = 1001,
    AgentToolNotFound = 1002,
    AgentToolExecution = 1003,
    AgentContext = 1004,
    AgentProvider = 1005,
    AgentShellDenied = 1006,
    AgentShellCwdOutside = 1007,
    AgentShellNotActive = 1008,
    AgentShellTimeout = 1009,
    AgentSafetyPolicy = 1010,
    AgentState = 1011,
    AgentProtocol = 1012,
    AgentConfig = 1013,
    AgentUi = 1014,

    // Scheduler errors (2xxx)
    SchedulerError = 2000,
    SchedulerMaxRetries = 2001,
    SchedulerRetryCalc = 2002,

    // Planner errors (3xxx)
    PlannerError = 3000,
    PlannerMutation = 3001,
    PlannerSerialize = 3002,
    PlannerFileWrite = 3003,
    PlannerNoPlanPath = 3004,

    // Other core errors (9xxx)
    InterruptError = 9001,
    BackgroundError = 9002,
    CompactionError = 9003,
    SynthesizerError = 9004,
}

impl ErrorCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ErrorCode::AgentError => "AGENT_ERROR",
            ErrorCode::AgentMaxIterations => "AGENT_MAX_ITERATIONS",
            ErrorCode::AgentToolNotFound => "AGENT_TOOL_NOT_FOUND",
            ErrorCode::AgentToolExecution => "AGENT_TOOL_EXECUTION",
            ErrorCode::AgentContext => "AGENT_CONTEXT",
            ErrorCode::AgentProvider => "AGENT_PROVIDER",
            ErrorCode::AgentShellDenied => "AGENT_SHELL_DENIED",
            ErrorCode::AgentShellCwdOutside => "AGENT_SHELL_CWD_OUTSIDE",
            ErrorCode::AgentShellNotActive => "AGENT_SHELL_NOT_ACTIVE",
            ErrorCode::AgentShellTimeout => "AGENT_SHELL_TIMEOUT",
            ErrorCode::AgentSafetyPolicy => "AGENT_SAFETY_POLICY",
            ErrorCode::AgentState => "AGENT_STATE",
            ErrorCode::AgentProtocol => "AGENT_PROTOCOL",
            ErrorCode::AgentConfig => "AGENT_CONFIG",
            ErrorCode::AgentUi => "AGENT_UI",
            ErrorCode::SchedulerError => "SCHEDULER_ERROR",
            ErrorCode::SchedulerMaxRetries => "SCHEDULER_MAX_RETRIES",
            ErrorCode::SchedulerRetryCalc => "SCHEDULER_RETRY_CALC",
            ErrorCode::PlannerError => "PLANNER_ERROR",
            ErrorCode::PlannerMutation => "PLANNER_MUTATION",
            ErrorCode::PlannerSerialize => "PLANNER_SERIALIZE",
            ErrorCode::PlannerFileWrite => "PLANNER_FILE_WRITE",
            ErrorCode::PlannerNoPlanPath => "PLANNER_NO_PLAN_PATH",
            ErrorCode::InterruptError => "INTERRUPT_ERROR",
            ErrorCode::BackgroundError => "BACKGROUND_ERROR",
            ErrorCode::CompactionError => "COMPACTION_ERROR",
            ErrorCode::SynthesizerError => "SYNTHESIZER_ERROR",
        }
    }

    /// Get a recovery suggestion for this error code.
    pub fn recovery_suggestion(&self) -> Option<&'static str> {
        match self {
            ErrorCode::AgentMaxIterations => {
                Some("Consider breaking the task into smaller steps or using a more capable model.")
            }
            ErrorCode::AgentToolNotFound => {
                Some("Check if the tool name is correct or if the tool is registered in the registry.")
            }
            ErrorCode::AgentToolExecution => {
                Some("Check the tool's documentation and ensure arguments are correct.")
            }
            ErrorCode::AgentContext => {
                Some("The context window may be full. Consider summarizing or clearing context.")
            }
            ErrorCode::AgentProvider => {
                Some("Check your API key and network connection. The model provider may be unavailable.")
            }
            ErrorCode::AgentShellDenied | ErrorCode::AgentSafetyPolicy => {
                Some("This action was blocked by safety policy. Consider using safer alternatives.")
            }
            ErrorCode::AgentShellCwdOutside => {
                Some("Change to a directory within the workspace using 'cd <workspace-path>'.")
            }
            ErrorCode::AgentShellTimeout => {
                Some("The shell command timed out. Try breaking it into smaller commands.")
            }
            ErrorCode::SchedulerMaxRetries => {
                Some("The tool failed after multiple retries. Check the tool's availability and arguments.")
            }
            ErrorCode::PlannerMutation => {
                Some("The planner is in read-only mode. Enable write mode or work with existing plans.")
            }
            _ => None,
        }
    }
}

impl std::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (code {})", self.as_str(), *self as u32)
    }
}

#[derive(Error, Debug)]
pub enum Error {
    #[error("Agent error: {0}")]
    Agent(String),

    #[error("Planner error: {0}")]
    Planner(String),

    #[error("Scheduler error: {0}")]
    Scheduler(String),

    #[error("Interrupt error: {0}")]
    Interrupt(String),

    #[error("Background error: {0}")]
    Background(String),

    #[error("Compaction error: {0}")]
    Compaction(String),

    #[error("Synthesizer error: {0}")]
    Synthesizer(String),
}

impl Error {
    pub fn code(&self) -> ErrorCode {
        match self {
            Error::Agent(_) => ErrorCode::AgentError,
            Error::Planner(_) => ErrorCode::PlannerError,
            Error::Scheduler(_) => ErrorCode::SchedulerError,
            Error::Interrupt(_) => ErrorCode::InterruptError,
            Error::Background(_) => ErrorCode::BackgroundError,
            Error::Compaction(_) => ErrorCode::CompactionError,
            Error::Synthesizer(_) => ErrorCode::SynthesizerError,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Additional context for errors - provides supplemental information for debugging
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorContext {
    /// Session ID if available
    pub session_id: Option<String>,
    /// Tool name if applicable
    pub tool_name: Option<String>,
    /// Model name if applicable
    pub model: Option<String>,
    /// Token counts if applicable
    pub token_counts: Option<TokenCounts>,
    /// Request ID for tracing
    pub request_id: Option<String>,
}

impl ErrorContext {
    pub fn new() -> Self {
        Self {
            session_id: None,
            tool_name: None,
            model: None,
            token_counts: None,
            request_id: None,
        }
    }

    pub fn with_session_id(mut self, session_id: SessionId) -> Self {
        self.session_id = Some(session_id.to_string());
        self
    }

    pub fn with_tool_name(mut self, tool_name: impl Into<String>) -> Self {
        self.tool_name = Some(tool_name.into());
        self
    }

    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn with_token_counts(mut self, input_tokens: u32, output_tokens: u32) -> Self {
        self.token_counts = Some(TokenCounts {
            input_tokens,
            output_tokens,
        });
        self
    }

    pub fn with_request_id(mut self, request_id: RequestId) -> Self {
        self.request_id = Some(request_id.to_string());
        self
    }
}

impl Default for ErrorContext {
    fn default() -> Self {
        Self::new()
    }
}

/// Token usage counts
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenCounts {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

impl std::fmt::Display for TokenCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "input={}, output={}",
            self.input_tokens, self.output_tokens
        )
    }
}

impl Error {
    /// Add context to this error.
    pub fn with_context(self, ctx: ErrorContext) -> ContextualError {
        ContextualError {
            error: Box::new(self),
            context: ctx,
        }
    }
}

/// An error with additional context
#[derive(Debug)]
pub struct ContextualError {
    pub error: Box<Error>,
    pub context: ErrorContext,
}

impl std::fmt::Display for ContextualError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.error)?;
        if self.context.session_id.is_some()
            || self.context.tool_name.is_some()
            || self.context.model.is_some()
            || self.context.token_counts.is_some()
            || self.context.request_id.is_some()
        {
            write!(f, " [context:")?;
            if let Some(ref sid) = self.context.session_id {
                write!(f, " session={}", sid)?;
            }
            if let Some(ref tid) = self.context.tool_name {
                write!(f, " tool={}", tid)?;
            }
            if let Some(ref m) = self.context.model {
                write!(f, " model={}", m)?;
            }
            if let Some(ref tc) = self.context.token_counts {
                write!(f, " tokens={}", tc)?;
            }
            if let Some(ref rid) = self.context.request_id {
                write!(f, " request={}", rid)?;
            }
            write!(f, "]")?;
        }
        Ok(())
    }
}

impl std::error::Error for ContextualError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.error.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_code_as_str() {
        assert_eq!(
            ErrorCode::AgentMaxIterations.as_str(),
            "AGENT_MAX_ITERATIONS"
        );
        assert_eq!(
            ErrorCode::SchedulerMaxRetries.as_str(),
            "SCHEDULER_MAX_RETRIES"
        );
        assert_eq!(ErrorCode::PlannerMutation.as_str(), "PLANNER_MUTATION");
    }

    #[test]
    fn test_error_code_display() {
        let code = ErrorCode::AgentToolNotFound;
        let display = format!("{}", code);
        assert!(display.contains("AGENT_TOOL_NOT_FOUND"));
        assert!(display.contains("1002"));
    }

    #[test]
    fn test_error_code_serde_serialize() {
        // ErrorCode serializes as string variant name by default
        let code = ErrorCode::AgentProvider;
        let json = serde_json::to_string(&code).unwrap();
        assert_eq!(json, "\"AgentProvider\"");
    }

    #[test]
    fn test_error_code_serde_deserialize() {
        // Deserialize from variant name string
        let json = "\"AgentToolExecution\"";
        let code: ErrorCode = serde_json::from_str(json).unwrap();
        assert_eq!(code, ErrorCode::AgentToolExecution);
    }

    #[test]
    fn test_error_code_equality() {
        assert_eq!(ErrorCode::AgentMaxIterations, ErrorCode::AgentMaxIterations);
        assert_ne!(ErrorCode::AgentMaxIterations, ErrorCode::AgentToolNotFound);
    }

    #[test]
    fn test_error_code_from_core_error() {
        let err = Error::Agent("test".to_string());
        assert_eq!(err.code(), ErrorCode::AgentError);

        let err = Error::Planner("test".to_string());
        assert_eq!(err.code(), ErrorCode::PlannerError);

        let err = Error::Scheduler("test".to_string());
        assert_eq!(err.code(), ErrorCode::SchedulerError);
    }

    #[test]
    fn test_error_code_recovery_suggestion() {
        assert_eq!(
            ErrorCode::AgentMaxIterations.recovery_suggestion(),
            Some("Consider breaking the task into smaller steps or using a more capable model.")
        );
        assert_eq!(
            ErrorCode::AgentToolNotFound.recovery_suggestion(),
            Some("Check if the tool name is correct or if the tool is registered in the registry.")
        );
        assert_eq!(
            ErrorCode::AgentProvider.recovery_suggestion(),
            Some(
                "Check your API key and network connection. The model provider may be unavailable."
            )
        );
        assert_eq!(ErrorCode::InterruptError.recovery_suggestion(), None);
    }

    #[test]
    fn test_error_context_builder() {
        let ctx = ErrorContext::new()
            .with_session_id(SessionId::new("sess-123"))
            .with_tool_name("ReadFile")
            .with_model("claude-3-opus")
            .with_token_counts(100, 50)
            .with_request_id(RequestId::new("req-456"));

        assert_eq!(ctx.session_id.as_deref(), Some("sess-123"));
        assert_eq!(ctx.tool_name.as_deref(), Some("ReadFile"));
        assert_eq!(ctx.model.as_deref(), Some("claude-3-opus"));
        assert!(ctx.token_counts.is_some());
        assert_eq!(ctx.request_id.as_deref(), Some("req-456"));
    }

    #[test]
    fn test_token_counts_display() {
        let tc = TokenCounts {
            input_tokens: 100,
            output_tokens: 50,
        };
        assert_eq!(format!("{}", tc), "input=100, output=50");
    }

    #[test]
    fn test_contextual_error_display() {
        let err = Error::Agent("test error".to_string());
        let ctx = ErrorContext::new()
            .with_session_id(SessionId::new("sess-abc"))
            .with_tool_name("TestTool");
        let contextual = err.with_context(ctx);

        let display = format!("{}", contextual);
        assert!(display.contains("test error"));
        assert!(display.contains("sess-abc"));
        assert!(display.contains("TestTool"));
    }
}
