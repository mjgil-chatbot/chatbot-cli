//! Runtime executor for orchestrating agent execution.
//!
//! Connects the agent loop to providers and manages session lifecycle.
//! Now integrates ToolScheduler for dependency-aware tool execution
//! and transcript persistence via chatbot-state.

use crate::event::{Event, EventBus, EventType};
use crate::session::{SessionId, SessionManager};
use chatbot_core::agent::{Agent, AgentConfig, AgentError, AgentResult};
use chatbot_core::scheduler::{ExecutionOrder, ToolScheduler};
use chatbot_core::tool_executor::ToolExecutor;
use chatbot_core::transcript::TranscriptEvent as CoreTranscriptEvent;
use chatbot_provider_api::{Message, MessageRole, ModelProvider, ProviderError};
use chatbot_state::{
    SessionIndex as StateSessionIndex, SessionIndexEntry as StateSessionIndexEntry,
    SessionStatus as StateSessionStatus, TranscriptStore as StateTranscriptStore,
};
use chrono::{DateTime, Utc};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::RwLock;

/// Errors for runtime executor.
#[derive(Error, Debug)]
pub enum ExecutorError {
    #[error("Agent error: {0}")]
    Agent(#[from] AgentError),

    #[error("Provider error: {0}")]
    Provider(#[from] ProviderError),

    #[error("Session not found: {0}")]
    SessionNotFound(String),

    #[error("Session already exists: {0}")]
    SessionAlreadyExists(String),

    #[error("No provider configured")]
    NoProvider,

    #[error("State error: {0}")]
    State(String),
}

/// Convert a TranscriptEvent into an EventBus Event for event fanout.
fn event_from_transcript(te: &CoreTranscriptEvent) -> Event {
    let event_type = match te {
        CoreTranscriptEvent::Message { .. } => EventType::ProviderResponse,
        CoreTranscriptEvent::ModelRequest { .. } => EventType::ProviderRequest,
        CoreTranscriptEvent::ToolUse { .. } => EventType::ToolInvocation,
        CoreTranscriptEvent::ToolResult { .. } => EventType::ToolResult,
        CoreTranscriptEvent::Approval { .. } => EventType::PolicyDecision,
        CoreTranscriptEvent::Usage { .. } => EventType::ProviderResponse,
        CoreTranscriptEvent::Checkpoint { .. } => EventType::ProviderResponse,
        CoreTranscriptEvent::Error { .. } => EventType::Error,
        CoreTranscriptEvent::FinalResult { .. } => EventType::ProviderResponse,
        CoreTranscriptEvent::SessionStart { .. } => EventType::SessionStart,
        CoreTranscriptEvent::SessionEnd { .. } => EventType::SessionEnd,
        CoreTranscriptEvent::ShellCommand { .. } => EventType::ProviderResponse,
        CoreTranscriptEvent::ApprovalRequired { .. } => EventType::PolicyDecision,
    };
    let timestamp = match te {
        CoreTranscriptEvent::Message { timestamp, .. }
        | CoreTranscriptEvent::ModelRequest { timestamp, .. }
        | CoreTranscriptEvent::ToolUse { timestamp, .. }
        | CoreTranscriptEvent::ToolResult { timestamp, .. }
        | CoreTranscriptEvent::Approval { timestamp, .. }
        | CoreTranscriptEvent::Usage { timestamp, .. }
        | CoreTranscriptEvent::Checkpoint { timestamp, .. }
        | CoreTranscriptEvent::Error { timestamp, .. }
        | CoreTranscriptEvent::FinalResult { timestamp, .. }
        | CoreTranscriptEvent::SessionStart { timestamp, .. }
        | CoreTranscriptEvent::SessionEnd { timestamp, .. }
        | CoreTranscriptEvent::ShellCommand { timestamp, .. }
        | CoreTranscriptEvent::ApprovalRequired { timestamp, .. } => {
            DateTime::parse_from_rfc3339(timestamp)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now())
        }
    };
    Event {
        event_type,
        provider_id: None,
        session_id: None,
        data: match serde_json::to_value(te) {
            Ok(v) => v,
            Err(_) => serde_json::json!({}),
        },
        timestamp,
    }
}

/// Runtime executor for managing agent execution.
pub struct RuntimeExecutor {
    session_manager: Arc<RwLock<SessionManager>>,
    event_bus: Arc<EventBus>,
    provider: Option<Arc<dyn ModelProvider>>,
    agent: Agent,
    session_counter: AtomicU64,
    transcript_store: Option<Arc<StateTranscriptStore>>,
    session_index: Option<Arc<RwLock<StateSessionIndex>>>,
}

impl RuntimeExecutor {
    /// Create a new runtime executor.
    pub fn new() -> Self {
        Self {
            session_manager: Arc::new(RwLock::new(SessionManager::new())),
            event_bus: Arc::new(EventBus::new()),
            provider: None,
            agent: Agent::new(AgentConfig::default()),
            session_counter: AtomicU64::new(0),
            transcript_store: None,
            session_index: None,
        }
    }

    /// Set the transcript store for session persistence.
    pub fn with_transcript_store(mut self, store: Arc<StateTranscriptStore>) -> Self {
        self.transcript_store = Some(store);
        self
    }

    /// Set the session index for session tracking.
    pub fn with_session_index(mut self, index: Arc<RwLock<StateSessionIndex>>) -> Self {
        self.session_index = Some(index);
        self
    }

    /// Set the model provider.
    pub fn with_provider(mut self, provider: Arc<dyn ModelProvider>) -> Self {
        self.provider = Some(provider);
        self
    }

    /// Set the tool executor used by the agent loop.
    pub fn with_tool_executor(mut self, tool_executor: Arc<ToolExecutor>) -> Self {
        self.agent = self.agent.with_tool_executor(tool_executor);
        self
    }

    /// Set the agent's tool scheduler for dependency-aware execution.
    pub fn with_scheduler(mut self, scheduler: ToolScheduler) -> Self {
        self.agent = self.agent.with_scheduler(scheduler);
        self
    }

    /// Configure max concurrent tool executions.
    pub fn with_max_concurrent(mut self, max: usize) -> Self {
        self.agent = self.agent.with_max_concurrent(max);
        self
    }

    /// Configure execution order strategy.
    pub fn with_execution_order(mut self, order: ExecutionOrder) -> Self {
        self.agent = self.agent.with_execution_order(order);
        self
    }

    /// Register tool metadata with the scheduler.
    pub fn register_tool_metadata(&mut self, metadata: chatbot_core::scheduler::ToolMetadata) {
        self.agent.register_tool_metadata(metadata);
    }

    /// Get the session manager.
    pub fn session_manager(&self) -> Arc<RwLock<SessionManager>> {
        self.session_manager.clone()
    }

    /// Get the event bus.
    pub fn event_bus(&self) -> Arc<EventBus> {
        self.event_bus.clone()
    }

    /// Run the agent with the configured provider, initial messages, model, and session ID.
    ///
    /// This is the primary entry point for executing a chat session. It handles:
    /// - Session creation/resumption
    /// - Event lifecycle (SessionStart -> agent execution -> SessionEnd)
    /// - Transcript persistence via event bus subscriber and direct writes
    /// - Session index updates (if configured)
    pub async fn run(
        &mut self,
        initial_messages: Vec<Message>,
        model: String,
        session_id: Option<String>,
    ) -> Result<AgentResult, ExecutorError> {
        let provider = self.provider.as_ref().ok_or(ExecutorError::NoProvider)?;

        let provider_name = provider.provider_name().to_string();
        let session_id = session_id.unwrap_or_else(|| {
            format!(
                "session-{}",
                self.session_counter.fetch_add(1, Ordering::SeqCst)
            )
        });

        // Create session
        {
            let mut manager = self.session_manager.write().await;
            manager.create_session(session_id.clone(), &provider_name, &model);
        }

        // Wire transcript persistence subscriber BEFORE any events are published.
        if self.transcript_store.is_some() {
            let store = self.transcript_store.clone();
            self.event_bus.on_event(move |event: &Event| {
                if let Some(store) = &store {
                    if let Ok(json) = serde_json::to_string(event) {
                        if let Ok(te) = serde_json::from_str::<TranscriptEvent>(&json) {
                            let _ = store.append(&te);
                        }
                    }
                }
            });
        }

        // Publish SessionStart event
        let start_event = Event {
            event_type: EventType::SessionStart,
            provider_id: Some(provider_name.clone()),
            session_id: Some(session_id.clone()),
            data: serde_json::json!({
                "model": &model,
                "provider": &provider_name
            }),
            timestamp: chrono::Utc::now(),
        };
        self.event_bus.publish(start_event);

        let live_event_bus = self.event_bus.clone();
        self.agent
            .set_transcript_listener(Some(Arc::new(move |event| {
                live_event_bus.publish(event_from_transcript(event));
            })));

        // Run the agent loop
        let result = self
            .agent
            .run(provider.as_ref(), initial_messages, model.clone())
            .await;
        self.agent.set_transcript_listener(None);

        // Publish SessionEnd event
        let status_str = result.as_ref().map_or("error", AgentResult::end_reason);
        let end_event = Event {
            event_type: EventType::SessionEnd,
            provider_id: Some(provider_name.clone()),
            session_id: Some(session_id.clone()),
            data: serde_json::json!({ "status": status_str }),
            timestamp: chrono::Utc::now(),
        };
        self.event_bus.publish(end_event.clone());

        // Persist session index entry with correct status based on outcome
        if let Some(index) = &self.session_index {
            let mut idx = index.write().await;
            let message_count = if let Ok(ref ar) = result {
                ar.transcript_events.len()
            } else {
                1
            };
            let status = if status_str == "completed" {
                StateSessionStatus::Completed
            } else {
                StateSessionStatus::Idle
            };
            let entry = StateSessionIndexEntry {
                session_id: session_id.clone(),
                workspace: Some(std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))),
                title: format!("Session {}", &session_id[..8.min(session_id.len())]),
                timestamp: chrono::Utc::now(),
                last_activity: chrono::Utc::now(),
                model: Some(model),
                provider: Some(provider_name),
                status,
                tags: vec![],
                message_count,
                tool_call_count: 0,
            };
            idx.upsert(entry);
            let _ = idx.save();
        }

        result.map_err(ExecutorError::Agent)
    }

    /// Run the agent with streaming output, including full tool execution loop.
    ///
    /// This method implements a multi-round conversation loop:
    /// 1. Stream the initial request, collecting text deltas and tool calls
    /// 2. If tool calls exist, schedule and execute them (respecting dependencies)
    /// 3. Feed tool results back as messages and re-stream
    /// 4. Repeat until no more tool calls or max iterations reached
    pub async fn run_streaming(
        &mut self,
        initial_messages: Vec<Message>,
        model: String,
        session_id: Option<String>,
    ) -> Result<AgentResult, ExecutorError> {
        self.run(initial_messages, model, session_id).await
    }

    /// Resume a session from transcript.
    pub async fn resume_session(
        &self,
        _session_id: &SessionId,
        transcript_path: &std::path::Path,
    ) -> Result<Vec<Message>, ExecutorError> {
        use std::fs::File;
        use std::io::{BufRead, BufReader};

        let file = File::open(transcript_path)
            .map_err(|e| ExecutorError::State(format!("Failed to open transcript: {}", e)))?;

        let reader = BufReader::new(file);
        let mut messages = Vec::new();

        for line in reader.lines() {
            let line =
                line.map_err(|e| ExecutorError::State(format!("Failed to read line: {}", e)))?;

            if line.trim().is_empty() {
                continue;
            }

            let json: serde_json::Value = serde_json::from_str(&line)
                .map_err(|e| ExecutorError::State(format!("Failed to parse JSON: {}", e)))?;

            if let Some("message") = json.get("type").and_then(|v| v.as_str()) {
                let role = json.get("role").and_then(|v| v.as_str()).unwrap_or("user");
                let content = json.get("content").and_then(|v| v.as_str()).unwrap_or("");

                let message_role = match role {
                    "user" => MessageRole::User,
                    "assistant" => MessageRole::Assistant,
                    "system" => MessageRole::System,
                    "tool" => MessageRole::Tool,
                    _ => MessageRole::User,
                };

                messages.push(Message {
                    role: message_role,
                    content: content.to_string(),
                    name: None,
                    tool_calls: None,
                    tool_result: None,
                });
            }
        }

        Ok(messages)
    }

    /// Execute a tool directly.
    pub async fn execute_tool(
        &self,
        tool_name: &str,
        arguments: serde_json::Value,
    ) -> Result<String, ExecutorError> {
        self.agent
            .tool_executor()
            .execute(tool_name, arguments)
            .await
            .map_err(ExecutorError::Agent)
    }

    /// Delete a session.
    pub async fn delete_session(&self, session_id: &SessionId) -> Option<crate::session::Session> {
        let mut manager = self.session_manager.write().await;
        manager.delete_session(session_id)
    }
}

impl Default for RuntimeExecutor {
    fn default() -> Self {
        Self::new()
    }
}

// Re-export for convenience
pub use crate::event::ClosureListener;
pub use chatbot_state::{
    SessionIndex, SessionIndexEntry, SessionStatus, TranscriptEvent, TranscriptStore,
};
