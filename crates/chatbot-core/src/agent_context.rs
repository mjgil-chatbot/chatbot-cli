use crate::agent::{AgentConfig, ToolResult};
use crate::shell_mode::{ShellApproval, ShellModeState};
use chatbot_provider_api::{
    ChatMessage, ChatRequest, Message, MessageRole, ModelProvider, ToolCallSpec, ToolDefinition,
    ToolSpec,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

pub struct AgentContext {
    pub config: Arc<AgentConfig>,
    pub provider: Arc<dyn ModelProvider>,
    pub messages: Vec<Message>,
    pub tool_results: Vec<ToolResult>,
    pub working_directory: PathBuf,
    pub shell_mode: Option<ShellModeState>,
}

impl AgentContext {
    pub fn new(config: AgentConfig, provider: Arc<dyn ModelProvider>) -> Self {
        Self {
            config: Arc::new(config),
            provider,
            messages: Vec::new(),
            tool_results: Vec::new(),
            working_directory: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            shell_mode: None,
        }
    }

    pub fn with_working_directory(mut self, cwd: PathBuf) -> Self {
        self.working_directory = cwd;
        self
    }

    pub fn with_shell_mode(mut self, shell_mode: ShellModeState) -> Self {
        self.shell_mode = Some(shell_mode);
        self
    }

    pub fn get_cwd(&self) -> &PathBuf {
        &self.working_directory
    }

    pub fn set_cwd(&mut self, path: PathBuf) {
        self.working_directory = path;
    }

    pub fn is_shell_mode(&self) -> bool {
        self.shell_mode.is_some()
    }

    pub fn enter_shell_mode(&mut self, cwd: Option<PathBuf>) {
        let persistent_cwd = cwd.or_else(|| Some(self.working_directory.clone()));
        let previous_cwd = Some(self.working_directory.clone());
        if let Some(ref path) = persistent_cwd {
            self.working_directory = path.clone();
        }
        self.shell_mode = Some(ShellModeState {
            persistent_cwd,
            previous_cwd,
            env_filter: HashMap::new(),
            approval_history: Vec::new(),
            return_to_chat_mode: true,
        });
    }

    pub fn exit_shell_mode(&mut self) -> Option<PathBuf> {
        let last_cwd = self
            .shell_mode
            .as_ref()
            .and_then(|s| s.persistent_cwd.clone());
        if let Some(ref shell_state) = self.shell_mode {
            if let Some(ref prev_cwd) = shell_state.previous_cwd {
                self.working_directory = prev_cwd.clone();
            }
        }
        self.shell_mode = None;
        last_cwd
    }

    pub fn record_command_approval(&mut self, command: String, approved: bool, timestamp: String) {
        if let Some(ref mut state) = self.shell_mode {
            state.approval_history.push(ShellApproval {
                command,
                approved,
                timestamp,
            });
        }
    }

    pub fn add_message(&mut self, message: Message) {
        self.messages.push(message);
    }

    pub fn add_tool_result(&mut self, result: ToolResult) {
        self.tool_results.push(result);
    }

    pub fn build_chat_request(
        &self,
        model: &str,
        tools: Option<Vec<ToolDefinition>>,
    ) -> ChatRequest {
        ChatRequest {
            model: model.to_string(),
            messages: self
                .messages
                .iter()
                .map(chat_message_from_runtime)
                .collect(),
            temperature: None,
            max_tokens: None,
            tools: tools.map(|tools| tools.into_iter().map(tool_spec_from_definition).collect()),
        }
    }
}

fn chat_message_from_runtime(message: &Message) -> ChatMessage {
    ChatMessage {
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
                .map(|tool_call| ToolCallSpec {
                    id: tool_call.id.clone(),
                    name: tool_call.name.clone(),
                    arguments: tool_call.arguments.clone(),
                })
                .collect()
        }),
        tool_result: message.tool_result.clone(),
    }
}

fn tool_spec_from_definition(tool: ToolDefinition) -> ToolSpec {
    ToolSpec {
        name: tool.name,
        description: tool.description,
        input_schema: Some(tool.parameters),
    }
}
