//! Agent orchestration for chatbot.
//!
//! Manages the agent loop: sending requests to providers, handling tool calls,
//! and tracking session state. Supports dependency-aware tool scheduling via
//! the ToolScheduler.

use crate::error::ErrorCode;
use crate::scheduler::{
    ExecutionOrder, ScheduledTool, ScheduledToolStatus, ToolCall, ToolMetadata, ToolScheduler,
};
use crate::tool_executor::ToolExecutor;
use crate::transcript::{TranscriptEmitter, TranscriptEvent, UsageSummary};
use chatbot_provider_api::{
    ChatRequest, ChatResponse, Message, MessageRole, ModelProvider, ProviderError,
    StreamingResponse, ToolSpec, Usage,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub enum AgentMode {
    #[default]
    Interactive,
    Plan,
    Implementation,
    Review,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    pub mode: AgentMode,
    pub max_iterations: usize,
    pub timeout_secs: u64,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            mode: AgentMode::Interactive,
            max_iterations: usize::MAX,
            timeout_secs: 300,
        }
    }
}

pub struct Agent {
    config: AgentConfig,
    context: Option<AgentContext>,
    tool_executor: Arc<ToolExecutor>,
    scheduler: ToolScheduler,
    transcript_listener: Option<Arc<dyn Fn(&TranscriptEvent) + Send + Sync>>,
}

impl Agent {
    pub fn new(config: AgentConfig) -> Self {
        Self {
            config,
            context: None,
            tool_executor: Arc::new(ToolExecutor::new()),
            scheduler: ToolScheduler::new(),
            transcript_listener: None,
        }
    }

    pub fn with_context(mut self, context: AgentContext) -> Self {
        self.context = Some(context);
        self
    }

    pub fn with_tool_executor(mut self, executor: Arc<ToolExecutor>) -> Self {
        self.tool_executor = executor;
        self
    }

    /// Set the tool scheduler for dependency-aware execution.
    pub fn with_scheduler(mut self, scheduler: ToolScheduler) -> Self {
        self.scheduler = scheduler;
        self
    }

    /// Configure a tool with its metadata in the scheduler.
    pub fn register_tool_metadata(&mut self, metadata: ToolMetadata) {
        self.scheduler.register_tool_metadata(metadata);
    }

    /// Configure max concurrent tool executions.
    pub fn with_max_concurrent(mut self, max: usize) -> Self {
        self.scheduler = self.scheduler.with_max_concurrent(max);
        self
    }

    /// Configure execution order strategy.
    pub fn with_execution_order(mut self, order: ExecutionOrder) -> Self {
        self.scheduler = self.scheduler.with_execution_order(order);
        self
    }

    pub fn set_transcript_listener(
        &mut self,
        listener: Option<Arc<dyn Fn(&TranscriptEvent) + Send + Sync>>,
    ) {
        self.transcript_listener = listener;
    }

    pub async fn run(
        &mut self,
        provider: &dyn ModelProvider,
        initial_messages: Vec<Message>,
        model: String,
    ) -> Result<AgentResult, AgentError> {
        const MAX_TOKEN_CONTINUATIONS: usize = 2;
        const MAX_TOKENS_CONTINUATION_PROMPT: &str = "Your previous response reached the max_tokens output limit before completing or emitting tool calls. Continue from where you left off without repeating earlier work.";

        let mut messages = initial_messages;
        let mut iteration = 0;
        let mut max_token_continuations = 0usize;
        let mut pending_max_token_chunks: Vec<String> = Vec::new();
        let mut tool_results = Vec::new();
        let mut emitter = self
            .transcript_listener
            .clone()
            .map(TranscriptEmitter::with_listener)
            .unwrap_or_default();

        let tools = if provider.supports_tool_calls() {
            Some(self.tool_executor.get_tool_definitions())
        } else {
            None
        };

        loop {
            if iteration >= self.config.max_iterations {
                return Err(AgentError::MaxIterationsExceeded);
            }

            let request = ChatRequest {
                model: model.clone(),
                messages: messages
                    .iter()
                    .map(runtime_message_to_chat_message)
                    .collect(),
                temperature: None,
                max_tokens: None,
                tools: tools.clone().map(|tools| {
                    tools
                        .into_iter()
                        .map(|tool| ToolSpec {
                            name: tool.name,
                            description: tool.description,
                            input_schema: Some(tool.parameters),
                        })
                        .collect()
                }),
            };

            emitter.emit(TranscriptEvent::model_request(
                &model,
                messages.len(),
                tools.as_ref().map(|t| t.len()),
            ));

            match provider.chat(request).await {
                Ok(response) => {
                    let usage = response.usage.unwrap_or(Usage {
                        input_tokens: 0,
                        output_tokens: 0,
                        cached_tokens: None,
                        total_tokens: Some(0),
                    });
                    let choice = response.choices.into_iter().next().ok_or_else(|| {
                        AgentError::Provider("Provider returned no choices".to_string())
                    })?;
                    let finish_reason = choice.finish_reason;
                    let assistant_message = choice.message;
                    let total = usage
                        .total_tokens
                        .unwrap_or(usage.input_tokens + usage.output_tokens);
                    emitter.emit(TranscriptEvent::Usage {
                        timestamp: chrono::Utc::now().to_rfc3339(),
                        input_tokens: usage.input_tokens,
                        output_tokens: usage.output_tokens,
                        total_tokens: total,
                    });

                    let (final_message, workflow_blocked) = if let Some(tool_calls) =
                        assistant_message
                            .tool_calls
                            .filter(|calls| !calls.is_empty())
                    {
                        pending_max_token_chunks.clear();
                        let tc_clone = tool_calls
                            .iter()
                            .map(|tool_call| chatbot_provider_api::stream::ToolCall {
                                id: tool_call.id.clone(),
                                name: tool_call.name.clone(),
                                arguments: tool_call.arguments.clone(),
                            })
                            .collect();
                        let assistant_msg = Message {
                            role: MessageRole::Assistant,
                            content: assistant_message.content.clone(),
                            name: assistant_message.name.clone(),
                            tool_calls: Some(tc_clone),
                            tool_result: None,
                        };
                        messages.push(assistant_msg);

                        // Schedule all tool calls through the scheduler
                        for tc in &tool_calls {
                            let call = ToolCall {
                                id: tc.id.clone(),
                                name: tc.name.clone(),
                                arguments: tc.arguments.clone(),
                            };
                            self.scheduler.schedule(call);
                        }

                        // Execute scheduled tools respecting dependencies
                        while !self.scheduler.is_idle() {
                            let ready = self.scheduler.dequeue_parallel();
                            if ready.is_empty() {
                                // Fall back to sequential for non-parallelizable tools
                                if let Some(tool) = self.scheduler.dequeue_next() {
                                    emit_tool_use(&mut emitter, &tool.tool_call);
                                    let result = self
                                        .tool_executor
                                        .execute(
                                            &tool.tool_call.name,
                                            tool.tool_call.arguments.clone(),
                                        )
                                        .await;
                                    let scheduled_tool = if result.is_ok() {
                                        self.scheduler.complete(&tool.tool_call.id, "")
                                    } else {
                                        self.scheduler.fail(&tool.tool_call.id, "")
                                    };
                                    if let Some(scheduled_tool) = scheduled_tool {
                                        self.process_tool_result(
                                            &scheduled_tool,
                                            &result,
                                            &mut messages,
                                            &mut tool_results,
                                            &mut emitter,
                                        );
                                    } else {
                                        emitter.emit(TranscriptEvent::error(
                                            "scheduler",
                                            &format!(
                                                "Sequential tool '{}' was not tracked as running",
                                                tool.tool_call.id
                                            ),
                                            true,
                                        ));
                                    }
                                }
                            } else {
                                // Execute parallel-ready tools concurrently
                                let mut handles = Vec::new();
                                for tool in &ready {
                                    emit_tool_use(&mut emitter, &tool.tool_call);
                                    let executor = self.tool_executor.clone();
                                    let name = tool.tool_call.name.clone();
                                    let args = tool.tool_call.arguments.clone();
                                    let id = tool.tool_call.id.clone();
                                    handles.push(tokio::spawn(async move {
                                        let result = executor.execute(&name, args).await;
                                        (id, result)
                                    }));
                                }
                                for handle in handles {
                                    match handle.await {
                                        Ok((id, result)) => {
                                            let scheduled_tool = if result.is_ok() {
                                                self.scheduler.complete(&id, "")
                                            } else {
                                                self.scheduler.fail(&id, "")
                                            };
                                            if let Some(tool) = scheduled_tool {
                                                self.process_tool_result(
                                                    &tool,
                                                    &result,
                                                    &mut messages,
                                                    &mut tool_results,
                                                    &mut emitter,
                                                );
                                            } else {
                                                emitter.emit(TranscriptEvent::error(
                                                    "scheduler",
                                                    &format!(
                                                        "Parallel tool '{}' was not tracked as running",
                                                        id
                                                    ),
                                                    true,
                                                ));
                                            }
                                        }
                                        Err(e) => {
                                            emitter.emit(TranscriptEvent::error(
                                                "scheduler",
                                                &format!("Task join error: {}", e),
                                                true,
                                            ));
                                        }
                                    }
                                }
                            }
                        }

                        iteration += 1;
                        match self.tool_executor.workflow_stop_reason(iteration).await {
                            Some(reason) => (reason, true),
                            None => continue,
                        }
                    } else if matches!(finish_reason.as_deref(), Some("max_tokens" | "length")) {
                        if !assistant_message.content.trim().is_empty()
                            && max_token_continuations < MAX_TOKEN_CONTINUATIONS
                            && iteration + 1 < self.config.max_iterations
                        {
                            pending_max_token_chunks.push(assistant_message.content.clone());
                            messages.push(Message {
                                role: MessageRole::Assistant,
                                content: assistant_message.content,
                                name: assistant_message.name,
                                tool_calls: None,
                                tool_result: None,
                            });
                            messages.push(Message {
                                role: MessageRole::User,
                                content: MAX_TOKENS_CONTINUATION_PROMPT.to_string(),
                                name: None,
                                tool_calls: None,
                                tool_result: None,
                            });
                            max_token_continuations += 1;
                            iteration += 1;
                            continue;
                        }
                        if !assistant_message.content.trim().is_empty() {
                            pending_max_token_chunks.push(assistant_message.content);
                        }
                        if pending_max_token_chunks.is_empty() {
                            let msg = format!(
                                "Model '{}' reached max_tokens ({} output tokens) before producing a visible response or tool call",
                                model, usage.output_tokens
                            );
                            emitter.emit(TranscriptEvent::error("provider", &msg, true));
                            return Err(AgentError::Provider(msg));
                        }
                        (pending_max_token_chunks.join("\n\n"), false)
                    } else {
                        let final_text = if pending_max_token_chunks.is_empty() {
                            assistant_message.content
                        } else {
                            if !assistant_message.content.trim().is_empty() {
                                pending_max_token_chunks.push(assistant_message.content);
                            }
                            pending_max_token_chunks.join("\n\n")
                        };
                        (final_text, false)
                    };

                    if workflow_blocked {
                        emitter.emit(TranscriptEvent::error(
                            WORKFLOW_BLOCKED,
                            &final_message,
                            true,
                        ));
                    } else {
                        let total_usage = UsageSummary {
                            input_tokens: usage.input_tokens,
                            output_tokens: usage.output_tokens,
                            total_tokens: usage
                                .total_tokens
                                .unwrap_or(usage.input_tokens + usage.output_tokens),
                            tool_calls: tool_results.len(),
                        };
                        emitter.emit(TranscriptEvent::final_result(
                            &final_message,
                            tool_results.len(),
                            total_usage,
                        ));
                    }

                    return Ok(AgentResult {
                        final_message,
                        usage,
                        tool_results,
                        workflow_blocked,
                        transcript_events: emitter.drain(),
                    });
                }
                Err(e) => {
                    emitter.emit(TranscriptEvent::error("provider", &e.to_string(), true));
                    return Err(AgentError::Provider(e.to_string()));
                }
            }
        }
    }

    /// Get a reference to the tool executor.
    pub fn tool_executor(&self) -> &Arc<ToolExecutor> {
        &self.tool_executor
    }

    /// Get the tool scheduler.
    pub fn scheduler(&self) -> &ToolScheduler {
        &self.scheduler
    }

    /// Get a mutable reference to the tool scheduler.
    pub fn scheduler_mut(&mut self) -> &mut ToolScheduler {
        &mut self.scheduler
    }

    /// Process a tool execution result: update messages, results, and emit events.
    fn process_tool_result(
        &self,
        tool: &ScheduledTool,
        result: &Result<String, AgentError>,
        messages: &mut Vec<Message>,
        tool_results: &mut Vec<ToolResult>,
        emitter: &mut TranscriptEmitter,
    ) {
        let tool_name = &tool.tool_call.name;
        let tool_id = &tool.tool_call.id;

        match result {
            Ok(content) => {
                let tool_result = ToolResult {
                    tool_name: tool_name.clone(),
                    tool_call_id: tool_id.clone(),
                    content: content.clone(),
                };
                tool_results.push(tool_result);

                emitter.emit(TranscriptEvent::tool_result(tool_id, true, content));

                messages.push(Message {
                    role: MessageRole::Tool,
                    content: content.clone(),
                    name: Some(tool_name.clone()),
                    tool_calls: None,
                    tool_result: Some(chatbot_provider_api::ToolResultSpec {
                        tool_call_id: tool_id.clone(),
                        content: content.clone(),
                        is_error: Some(false),
                    }),
                });
            }
            Err(e) => {
                let error_msg = format_tool_failure(e);
                let tool_result = ToolResult {
                    tool_name: tool_name.clone(),
                    tool_call_id: tool_id.clone(),
                    content: error_msg.clone(),
                };
                tool_results.push(tool_result);

                emitter.emit(TranscriptEvent::tool_result(tool_id, false, &error_msg));

                messages.push(Message {
                    role: MessageRole::Tool,
                    content: error_msg.clone(),
                    name: Some(tool_name.clone()),
                    tool_calls: None,
                    tool_result: Some(chatbot_provider_api::ToolResultSpec {
                        tool_call_id: tool_id.clone(),
                        content: error_msg.clone(),
                        is_error: Some(true),
                    }),
                });
            }
        }
    }
}

fn emit_tool_use(emitter: &mut TranscriptEmitter, call: &ToolCall) {
    emitter.emit(TranscriptEvent::tool_use(
        &call.name,
        &call.id,
        call.arguments.clone(),
    ));
}

fn runtime_message_to_chat_message(message: &Message) -> chatbot_provider_api::ChatMessage {
    chatbot_provider_api::ChatMessage {
        role: match message.role {
            MessageRole::User => "user".to_string(),
            MessageRole::Assistant => "assistant".to_string(),
            MessageRole::System => "system".to_string(),
            MessageRole::Tool => "tool".to_string(),
        },
        content: message.content.clone(),
        name: message.name.clone(),
        tool_calls: message.tool_calls.as_ref().map(|tool_calls| {
            tool_calls
                .iter()
                .map(|tool_call| chatbot_provider_api::ToolCallSpec {
                    id: tool_call.id.clone(),
                    name: tool_call.name.clone(),
                    arguments: tool_call.arguments.clone(),
                })
                .collect()
        }),
        tool_result: message.tool_result.clone(),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("Max iterations exceeded")]
    MaxIterationsExceeded,

    #[error("Tool not found: {0}")]
    ToolNotFound(String),

    #[error("Tool execution failed: {0}")]
    ToolExecution(String),

    #[error("Context error: {0}")]
    Context(String),

    #[error("Provider error: {0}")]
    Provider(String),

    #[error("Shell mode: command denied: {0}")]
    ShellCommandDenied(String),

    #[error("Shell mode: working directory outside workspace: {0}")]
    ShellCwdOutsideWorkspace(std::path::PathBuf),

    #[error("Shell mode: not active")]
    ShellModeNotActive,

    #[error("Shell mode: timeout")]
    ShellTimeout,

    #[error("Safety policy denied: {0}")]
    SafetyPolicy(String),

    #[error("State error: {0}")]
    State(String),

    #[error("Protocol error: {0}")]
    Protocol(String),

    #[error("Config error: {0}")]
    Config(String),

    #[error("UI error: {0}")]
    Ui(String),
}

impl AgentError {
    pub fn code(&self) -> ErrorCode {
        match self {
            AgentError::MaxIterationsExceeded => ErrorCode::AgentMaxIterations,
            AgentError::ToolNotFound(_) => ErrorCode::AgentToolNotFound,
            AgentError::ToolExecution(_) => ErrorCode::AgentToolExecution,
            AgentError::Context(_) => ErrorCode::AgentContext,
            AgentError::Provider(_) => ErrorCode::AgentProvider,
            AgentError::ShellCommandDenied(_) => ErrorCode::AgentShellDenied,
            AgentError::ShellCwdOutsideWorkspace(_) => ErrorCode::AgentShellCwdOutside,
            AgentError::ShellModeNotActive => ErrorCode::AgentShellNotActive,
            AgentError::ShellTimeout => ErrorCode::AgentShellTimeout,
            AgentError::SafetyPolicy(_) => ErrorCode::AgentSafetyPolicy,
            AgentError::State(_) => ErrorCode::AgentState,
            AgentError::Protocol(_) => ErrorCode::AgentProtocol,
            AgentError::Config(_) => ErrorCode::AgentConfig,
            AgentError::Ui(_) => ErrorCode::AgentUi,
        }
    }

    pub fn exit_code(&self) -> i32 {
        match self {
            AgentError::MaxIterationsExceeded => 7,
            AgentError::ToolNotFound(_) => 10,
            AgentError::ToolExecution(_) => 3,
            AgentError::Context(_) => 9,
            AgentError::Provider(_) => 2,
            AgentError::ShellCommandDenied(_) => 5,
            AgentError::ShellCwdOutsideWorkspace(_) => 5,
            AgentError::ShellModeNotActive => 9,
            AgentError::ShellTimeout => 7,
            AgentError::SafetyPolicy(_) => 5,
            AgentError::State(_) => 9,
            AgentError::Protocol(_) => 8,
            AgentError::Config(_) => 6,
            AgentError::Ui(_) => 1,
        }
    }

    pub fn user_message(&self) -> String {
        match self {
            AgentError::MaxIterationsExceeded => {
                "Maximum iterations reached. The task may require too many steps.".to_string()
            }
            AgentError::ToolNotFound(name) => {
                format!("Tool '{}' was not found in the registry.", name)
            }
            AgentError::ToolExecution(msg) => format!("Tool execution failed: {}", msg),
            AgentError::Context(msg) => format!("Context error: {}", msg),
            AgentError::Provider(msg) => format!("AI model error: {}", msg),
            AgentError::ShellCommandDenied(cmd) => {
                format!("Shell command '{}' was denied by policy.", cmd)
            }
            AgentError::ShellCwdOutsideWorkspace(path) => {
                format!(
                    "Working directory '{}' is outside the workspace.",
                    path.display()
                )
            }
            AgentError::ShellModeNotActive => "Shell mode is not currently active.".to_string(),
            AgentError::ShellTimeout => "Shell command timed out.".to_string(),
            AgentError::SafetyPolicy(msg) => format!("Action blocked by safety policy: {}", msg),
            AgentError::State(msg) => format!("State error: {}", msg),
            AgentError::Protocol(msg) => format!("Protocol error: {}", msg),
            AgentError::Config(msg) => format!("Configuration error: {}", msg),
            AgentError::Ui(msg) => format!("UI error: {}", msg),
        }
    }

    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            AgentError::Provider(_) | AgentError::ShellTimeout | AgentError::State(_)
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub tool_name: String,
    pub tool_call_id: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentResult {
    pub final_message: String,
    pub usage: Usage,
    pub tool_results: Vec<ToolResult>,
    #[serde(default)]
    pub workflow_blocked: bool,
    #[serde(default)]
    pub transcript_events: Vec<super::transcript::TranscriptEvent>,
}

pub const WORKFLOW_BLOCKED: &str = "workflow_blocked";

/// Formats a failed tool call for the model.
///
/// `AgentError::user_message` already prefixes tool execution failures, so the
/// prefix is only added when the message does not carry one. Without this the
/// model sees `Tool execution failed: Tool execution failed: ...`.
fn format_tool_failure(error: &AgentError) -> String {
    let message = error.user_message();
    if message.starts_with("Tool execution failed:") {
        message
    } else {
        format!("Tool execution failed: {message}")
    }
}

impl AgentResult {
    pub fn end_reason(&self) -> &'static str {
        if self.workflow_blocked {
            WORKFLOW_BLOCKED
        } else {
            "completed"
        }
    }
}

pub use crate::agent_context::AgentContext;
pub use crate::shell_mode::{ShellApproval, ShellModeState};

#[cfg(test)]
mod tests;
