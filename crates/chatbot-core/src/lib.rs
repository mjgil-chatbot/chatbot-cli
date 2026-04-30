//! Core domain crate for chatbot.
//!
//! Owns: IDs, enums, runtime events, normalized request/response types, usage summaries.
//! Must NOT own: file IO, network IO, provider-specific parsing.
//!
//! ## Public Entry Points
//!
//! - [`Agent`] — agent orchestration
//! - [`RunId`], [`SessionId`], [`ToolCallId`], [`ApprovalRequestId`] — typed IDs
//! - [`RuntimeEvent`] — unified event stream
//! - [`ToolDefinition`], [`ToolCallRequest`], [`ToolResult`] — normalized tool contracts
//! - [`ApprovalRequest`], [`ApprovalDecision`], [`ApprovalResult`] — approval contracts
//! - [`Usage`], [`Cost`], [`Latency`] — usage and cost models
//! - [`PermissionProfile`], [`OutputMode`], [`StopReason`] — run-level enums
//! - [`ToolRegistry`], [`ToolScheduler`] — tool execution infrastructure
//! - [`ExitCode`] — machine exit-code constants

#[allow(unused_imports, unused_variables, clippy::field_reassign_with_default)]
pub mod agent;
pub mod agent_context;
pub mod approval;
pub mod background;
pub mod compaction;
pub mod error;
pub mod exit_code;
pub mod file_watcher;
pub mod ids;
pub mod interactive_terminal;
pub mod interrupt;
pub mod metrics;
pub mod oauth;
pub mod otlp_tracing;
pub mod planner;
pub mod plugin;
pub mod provider;
pub mod run_enums;
pub mod run_request;
pub mod runtime_event;
pub mod scheduler;
pub mod schema_version;
pub mod shell_mode;
pub mod structured_logging;
pub mod synthesizer;
pub mod todo;
pub mod tool_chain;
pub mod tool_executor;
pub mod tool_registry;
pub mod tools;
pub mod transaction;
pub mod transcript;
pub mod usage;
pub mod workspace_diff;

pub use agent::{
    Agent, AgentConfig, AgentContext, AgentError, AgentMode, AgentResult, ShellModeState,
    ToolResult,
};
pub use approval::{
    ApprovalAuditRecord, ApprovalDecision, ApprovalRequest, ApprovalResult, ApprovalScope,
};
pub use background::{BackgroundManager, BackgroundTask};
pub use compaction::{CompactionResult, Compactor};
pub use error::{Error, Result};
pub use exit_code::ExitCode;
pub use file_watcher::{
    FileWatcher, FsEvent, FsEventType, WatchFilter, WatchManager, WatcherStatus,
};
pub use ids::{ApprovalRequestId, ProviderHandleKey, RequestId, RunId, SessionId, ToolCallId};
pub use interactive_terminal::{
    AnsiCode, AnsiCodeType, InteractiveTerminal, PtyAllocator, PtyInstance, TerminalEvent,
    TerminalInputHandler, TerminalSize,
};
pub use interrupt::{InterruptHandler, InterruptReason};
pub use metrics::{Metric, MetricValue, MetricsRegistry, Timer, METRICS};
pub use oauth::{
    AuthParams, AuthUrl, CodeChallengeMethod, GenericOAuthProvider, OAuthError, OAuthProvider,
    OAuthProviderConfig, TokenResponse,
};
pub use otlp_tracing::{
    attr, generate_correlation_id, get_tracer, shutdown, ChatbotSpan, CorrelationIdGenerator,
    OtlpExportError, OtlpExporter, OtlpTraceConfig, TraceContext,
};
pub use planner::{PlanResult, Planner, PlannerConfig, PlannerMode};
pub use plugin::{
    verify_isolation, IsolationResult, Plugin, PluginError, PluginMetadata, PluginPhase,
    PluginRegistry, PluginResult, ProviderCapabilities, ProviderConfig, ProviderInstance,
    ProviderPlugin, Sandbox, SandboxConfig, SandboxUsage, ToolExecutionResult, ToolPlugin,
};
pub use provider::{ProviderFamily, ProviderId};
pub use run_enums::{ApprovalMode, MessageRole, OutputMode, PermissionProfile, StopReason};
pub use runtime_event::{RuntimeEvent, RuntimeEventBuilder, SCHEMA_VERSION};
pub use scheduler::{ExecutionOrder, ScheduledTool, ToolScheduler};
pub use schema_version::{
    MigrationError, MigrationResult, SchemaVersion, SessionDataV0, SessionDataV1, VersionedConfig,
    VersionedSession, VersionedTranscript,
};
pub use shell_mode::ShellApproval;
pub use structured_logging::{
    format_log_entry, next_log_sequence, LogEntry, LogFieldValue, LogFilter, LogLevel,
    RequestLogContext,
};
pub use synthesizer::{ResponseSynthesizer, SynthesizedResponse};
pub use todo::{TodoItem, TodoList, TodoStatus};
pub use tool_chain::{
    AggregatedResults, ChainBuilder, ChainMode, ChainResult, ChainStep, ChainValidationError,
    StepResult, ToolChain,
};
pub use tool_executor::{McpRouter, ToolExecutionContext, ToolExecutor};
pub use tool_registry::{ToolRegistry, ToolSchema};
pub use tools::{
    RiskAssessment, RiskCategory, RiskLevel, ToolCallPreview, ToolCallRequest, ToolDefinition,
    ToolInputSchema, ToolOutput, ToolProperty,
};
pub use transaction::{
    FileEdit, Transaction, TransactionBuilder, TransactionError, TransactionManager,
    TransactionStatus,
};
pub use transcript::{TranscriptEmitter, TranscriptEvent, UsageSummary};
pub use usage::{AggregatedUsage, Cost, Latency, Usage, UsageRecord};
pub use workspace_diff::{
    DiffHunk, DiffPosition, DiffStats, DiffType, DiffViewer, FileDiff, WorkspaceDiff,
};
