use crate::app_dirs::AppDirs;
use crate::config::Config;
use crate::license_policy::LicensePolicy;
use crate::provider_catalog::ProviderCatalog;
use crate::resume::SessionResumer;
use crate::run_context::{load_resumed_messages, project_root, RunContext, SkillOptions};
use crate::run_workflow::Workflow;
use anyhow::{Context, Result};
use chatbot_core::agent::{AgentError, AgentResult};
use chatbot_core::transcript::TranscriptEvent as CoreEvent;
use chatbot_core::{ToolExecutionContext, ToolExecutor};
use chatbot_models::openai_compatible::is_nanogpt_endpoint;
use chatbot_provider_api::adapter::{Message, MessageRole};
use chatbot_runtime::{ExecutorError, RuntimeExecutor};
use chatbot_state::{
    replay_transcript, SessionIndex, SessionIndexEntry, SessionStatus,
    TranscriptEvent as StoredTranscriptEvent,
};
use chrono::Utc;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use uuid::Uuid;

#[path = "run_result.rs"]
mod result;
pub use result::{ErrorDetails, JsonRunResult, RunOutcome, ToolResultJson};

mod transcript;
pub use transcript::stream_json_event_from_runtime_event;
use transcript::{append_core_events, append_session_start_if_needed, open_transcript_store};

pub type EventObserver = Arc<dyn Fn(&CoreEvent) + Send + Sync>;

pub struct HeadlessRunner {
    config: Config,
    prompt: String,
    output_format: String,
    catalog: ProviderCatalog,
    session_id: String,
    explicit_session_id: Option<String>,
    resume: bool,
    resume_last: bool,
    skills: SkillOptions,
    resume_recent_dialogue: bool,
    acp_instructions: Option<String>,
}

impl HeadlessRunner {
    pub fn new(
        prompt: String,
        output_format: Option<String>,
        session_id: Option<String>,
        model: Option<String>,
        resume: bool,
        resume_last: bool,
    ) -> Result<Self> {
        let mut config = Config::load()?;
        if let Some(ref m) = model {
            config.model.default = m.clone();
        }
        let catalog = ProviderCatalog::from_config(&config);
        let generated_session_id = session_id
            .clone()
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        Ok(Self {
            config,
            prompt,
            output_format: output_format.unwrap_or_else(|| "stream-json".to_string()),
            catalog,
            session_id: generated_session_id,
            explicit_session_id: session_id,
            resume,
            resume_last,
            skills: SkillOptions::default(),
            resume_recent_dialogue: false,
            acp_instructions: None,
        })
    }

    pub(crate) fn configure_acp(mut self, instructions: Option<&str>) -> Self {
        let parent_agents = std::env::var_os("CHATBOT_ACP_PARENT_AGENTS")
            .and_then(|path| std::fs::read_to_string(path).ok());
        let instructions = [parent_agents.as_deref(), instructions]
            .into_iter()
            .flatten()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        self.acp_instructions = (!instructions.is_empty()).then_some(instructions);
        if let Ok(name) = std::env::var("CHATBOT_ACP_SKILL") {
            self.skills.names.push(name);
        }
        if let Some(root) = std::env::var_os("CHATBOT_ACP_SKILL_ROOT") {
            self.skills.roots.push(PathBuf::from(root));
        }
        self.resume_recent_dialogue =
            std::env::var("CHATBOT_ACP_RESUME_RECENT_DIALOGUE").as_deref() == Ok("1");
        self
    }

    pub async fn run(&self) -> i32 {
        let event_observer = if self.output_format == "stream-json" {
            Some(Arc::new(|event: &CoreEvent| {
                println!("{}", serde_json::to_string(event).unwrap_or_default());
            }) as EventObserver)
        } else {
            None
        };
        let outcome = self.execute(event_observer).await;
        println!("{}", outcome.result.to_json());
        outcome.exit_code
    }

    pub async fn execute(&self, event_observer: Option<EventObserver>) -> RunOutcome {
        if let Err(e) = self.check_prerequisites() {
            return RunOutcome {
                exit_code: 5,
                result: JsonRunResult::failure(
                    self.default_result_session_id().to_string(),
                    "prerequisites".to_string(),
                    format!("Prerequisite check failed: {e}"),
                ),
            };
        }

        if self.config.providers.is_empty() {
            return RunOutcome {
                exit_code: 5,
                result: JsonRunResult::failure(
                    self.default_result_session_id().to_string(),
                    "no_providers".to_string(),
                    "No providers configured".to_string(),
                ),
            };
        }

        let resolved = match self.catalog.resolve_model(&self.config.model.default) {
            Ok(r) => r,
            Err(e) => {
                let error_type = match &e {
                    crate::provider_catalog::ModelResolveError::ProviderNotConfigured {
                        ..
                    } => "provider_not_configured",
                    crate::provider_catalog::ModelResolveError::ModelRequired { .. } => {
                        "model_resolution"
                    }
                    crate::provider_catalog::ModelResolveError::ModelNotFound { .. } => {
                        "model_not_found"
                    }
                    crate::provider_catalog::ModelResolveError::UnknownModel { .. } => {
                        "unknown_model"
                    }
                };
                return RunOutcome {
                    exit_code: 5,
                    result: JsonRunResult::failure(
                        self.default_result_session_id().to_string(),
                        error_type.to_string(),
                        format!("{e:?}"),
                    ),
                };
            }
        };

        let nanogpt = resolved.provider_name == "generic"
            && self.config.providers["generic"]
                .base_url
                .as_deref()
                .is_some_and(is_nanogpt_endpoint);
        let provider = match (&event_observer, resolved.provider_name.as_str()) {
            (Some(observer), "generic") => {
                let observer = observer.clone();
                self.catalog
                    .build_generic_streaming_provider(Arc::new(move |text| {
                        observer(&CoreEvent::message("assistant", text));
                    }))
            }
            _ => self.catalog.build_provider(
                &resolved.provider_name,
                &resolved.model,
                resolved.streaming,
            ),
        };
        let provider = match provider {
            Some(p) => p,
            None => {
                return RunOutcome {
                    exit_code: 5,
                    result: JsonRunResult::failure(
                        self.default_result_session_id().to_string(),
                        "provider_construction".to_string(),
                        format!(
                            "Failed to build provider '{}' with model '{}'",
                            resolved.provider_name, resolved.model
                        ),
                    ),
                };
            }
        };

        let prepared_session = match self.prepare_session() {
            Ok(session) => session,
            Err(e) => {
                return RunOutcome {
                    exit_code: 5,
                    result: JsonRunResult::failure(
                        self.default_result_session_id().to_string(),
                        "session".to_string(),
                        e.to_string(),
                    ),
                };
            }
        };

        let workspace_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let project_root = project_root(&workspace_root);
        let (mut initial_messages, context) =
            match self.build_initial_messages(&prepared_session, project_root) {
                Ok(value) => value,
                Err(e) => {
                    return RunOutcome {
                        exit_code: 5,
                        result: JsonRunResult::failure(
                            prepared_session.session_id.clone(),
                            "run_context".to_string(),
                            e.to_string(),
                        ),
                    };
                }
            };

        let workflow = match Workflow::load(
            project_root,
            &context.skills,
            &prepared_session.session_id,
            self.skills.authorized_workflow.as_deref(),
            &self.config.safety.permission_profile,
        )
        .and_then(|workflow| {
            let name = workflow.as_ref().map(Workflow::name);
            for required in &context.required_workflows {
                anyhow::ensure!(
                    name == Some(required.as_str()),
                    "The selected skill requires the '{required}' workflow manifest. Open the project that owns the skill."
                );
            }
            if let Some(saved) = &context.resumed_workflow {
                anyhow::ensure!(name == Some(saved.as_str()), "Resume requires the saved workflow '{saved}'");
            }
            Ok(workflow)
        }) {
            Ok(workflow) => workflow,
            Err(error) => return RunOutcome {
                exit_code: 5,
                result: JsonRunResult::failure(prepared_session.session_id.clone(), "workflow".into(), error.to_string()),
            },
        };
        if let Some(message) = context.system_message(workflow.is_some()) {
            initial_messages.insert(0, message);
        }
        if let Some(instructions) = &self.acp_instructions {
            initial_messages.insert(
                0,
                Message {
                    role: MessageRole::System,
                    content: instructions.clone(),
                    name: None,
                    tool_calls: None,
                    tool_result: None,
                },
            );
        }
        if !context.skills.is_empty() || prepared_session.is_resume {
            let trace_result = (|| {
                let store = open_transcript_store(&prepared_session.transcript_path)?;
                append_session_start_if_needed(&store, &prepared_session)?;
                let name = workflow.as_ref().map(Workflow::name);
                store.append(&StoredTranscriptEvent::message(
                    "system",
                    &context.trace(name)?,
                ))?;
                Ok::<_, anyhow::Error>(())
            })();
            if let Err(error) = trace_result {
                return RunOutcome {
                    exit_code: 5,
                    result: JsonRunResult::failure(
                        prepared_session.session_id.clone(),
                        "state".into(),
                        error.to_string(),
                    ),
                };
            }
        }
        let mut tool_executor = ToolExecutor::with_context(ToolExecutionContext {
            workspace_root: workspace_root.clone(),
            permission_profile: self.config.safety.permission_profile.clone(),
            env_vars: std::collections::HashMap::new(),
        });
        if let Some(workflow) = workflow {
            let tools = workflow.tools();
            tool_executor = tool_executor.with_restricted_tools(Arc::new(workflow), tools);
        } else {
            let router = crate::mcp_tools::ConfiguredMcpTools::load(nanogpt).await;
            if nanogpt {
                let tools = router
                    .as_ref()
                    .map(crate::mcp_tools::ConfiguredMcpTools::tool_names)
                    .unwrap_or_default();
                let policy = nanogpt_search_policy(semble_available(), &tools);
                if let Some(message) = initial_messages
                    .first_mut()
                    .filter(|message| matches!(message.role, MessageRole::System))
                {
                    message.content.push_str("\n\n");
                    message.content.push_str(&policy);
                } else {
                    initial_messages.insert(
                        0,
                        Message {
                            role: MessageRole::System,
                            content: policy,
                            name: None,
                            tool_calls: None,
                            tool_result: None,
                        },
                    );
                }
            }
            if let Some(router) = router {
                tool_executor = tool_executor.with_mcp_router(Arc::new(router));
            }
        }
        let mut executor = RuntimeExecutor::new()
            .with_provider(std::sync::Arc::from(provider))
            .with_tool_executor(Arc::new(tool_executor));
        let live_error_emitted = Arc::new(AtomicBool::new(false));
        if let Some(observer) = event_observer.clone() {
            let working_directory = workspace_root;
            let fallback_session_id = prepared_session.session_id.clone();
            let live_error_flag = live_error_emitted.clone();
            executor.event_bus().on_event(move |event| {
                if let Some(transcript_event) = stream_json_event_from_runtime_event(
                    event,
                    &fallback_session_id,
                    &working_directory,
                ) {
                    if matches!(transcript_event, CoreEvent::Error { .. }) {
                        live_error_flag.store(true, Ordering::SeqCst);
                    }
                    observer(&transcript_event);
                }
            });
        }
        let run_result = executor
            .run(
                initial_messages,
                resolved.model.clone(),
                Some(prepared_session.session_id.clone()),
            )
            .await;

        let json_result = match run_result {
            Ok(agent_result) => {
                if let Err(e) = self.persist_agent_result(
                    &prepared_session,
                    &resolved.provider_name,
                    &resolved.model,
                    &agent_result,
                ) {
                    JsonRunResult::failure(
                        prepared_session.session_id.clone(),
                        "state".to_string(),
                        e.to_string(),
                    )
                } else {
                    JsonRunResult::from_agent_result(
                        prepared_session.session_id.clone(),
                        agent_result,
                    )
                }
            }
            Err(e) => {
                let (error_type, recoverable) = match &e {
                    ExecutorError::Agent(agent_error) => {
                        (agent_error_type(agent_error), agent_error.is_retryable())
                    }
                    ExecutorError::Provider(_) => ("provider", true),
                    ExecutorError::SessionNotFound(_) => ("session_not_found", false),
                    ExecutorError::SessionAlreadyExists(_) => ("session_exists", false),
                    ExecutorError::NoProvider => ("no_provider", false),
                    ExecutorError::State(_) => ("state", false),
                };

                let persist_error = self
                    .persist_failure(
                        &prepared_session,
                        &resolved.provider_name,
                        &resolved.model,
                        error_type,
                        &e.to_string(),
                        recoverable,
                    )
                    .err()
                    .map(|err| err.to_string());

                if let Some(observer) = event_observer.as_ref() {
                    if !live_error_emitted.load(Ordering::SeqCst) {
                        observer(&CoreEvent::Error {
                            timestamp: Utc::now().to_rfc3339(),
                            error_type: error_type.to_string(),
                            message: e.to_string(),
                            recoverable,
                        });
                    }
                }

                let message = match persist_error {
                    Some(persist_error) => {
                        format!("{e} (also failed to persist session: {persist_error})")
                    }
                    None => e.to_string(),
                };

                JsonRunResult::failure(
                    prepared_session.session_id.clone(),
                    error_type.to_string(),
                    message,
                )
            }
        };

        RunOutcome::from_result(json_result)
    }

    fn default_result_session_id(&self) -> &str {
        self.explicit_session_id
            .as_deref()
            .unwrap_or(self.session_id.as_str())
    }

    fn prepare_session(&self) -> Result<PreparedSession> {
        let app_dirs = AppDirs::new().context("resolve app directories")?;
        app_dirs.ensure_dirs().context("create app directories")?;

        let is_resume = self.resume || self.resume_last;
        let session_id = if is_resume {
            SessionResumer::new(self.explicit_session_id.clone(), self.resume_last)
                .map_err(|e| anyhow::anyhow!(e.to_string()))?
                .resume()
                .map_err(|e| anyhow::anyhow!(e.to_string()))?
                .session_id
        } else {
            self.explicit_session_id
                .clone()
                .unwrap_or_else(|| self.session_id.clone())
        };

        let transcript_path = app_dirs.session_path(&session_id);
        if !is_resume && transcript_path.exists() {
            anyhow::bail!(
                "Session '{}' already exists. Pass --resume to continue it.",
                session_id
            );
        }

        Ok(PreparedSession {
            app_dirs,
            session_id,
            transcript_path,
            is_resume,
        })
    }

    fn build_initial_messages(
        &self,
        prepared: &PreparedSession,
        workspace: &Path,
    ) -> Result<(Vec<Message>, RunContext)> {
        let mut messages = if prepared.is_resume {
            load_resumed_messages(&prepared.transcript_path)?
        } else {
            Vec::new()
        };
        if self.resume_recent_dialogue {
            retain_recent_dialogue(&mut messages);
        }
        let context = RunContext::load(workspace, &self.prompt, &self.skills, &mut messages)?;
        messages.push(Message {
            role: MessageRole::User,
            content: self.prompt.clone(),
            name: None,
            tool_calls: None,
            tool_result: None,
        });
        Ok((messages, context))
    }

    fn persist_agent_result(
        &self,
        prepared: &PreparedSession,
        provider_name: &str,
        model: &str,
        agent_result: &AgentResult,
    ) -> Result<()> {
        let store = open_transcript_store(&prepared.transcript_path)?;
        append_session_start_if_needed(&store, prepared)?;
        store
            .append(&StoredTranscriptEvent::message("user", &self.prompt))
            .context("append user message")?;
        append_core_events(&store, &agent_result.transcript_events)?;
        store
            .append(&StoredTranscriptEvent::message(
                "assistant",
                &agent_result.final_message,
            ))
            .context("append assistant message")?;
        store
            .append(&StoredTranscriptEvent::SessionEnd {
                timestamp: Utc::now().to_rfc3339(),
                session_id: prepared.session_id.clone(),
                reason: agent_result.end_reason().to_owned(),
            })
            .context("append session end")?;

        let status = if agent_result.workflow_blocked {
            SessionStatus::Idle
        } else {
            SessionStatus::Completed
        };
        self.update_session_index(prepared, provider_name, model, status)
    }

    fn persist_failure(
        &self,
        prepared: &PreparedSession,
        provider_name: &str,
        model: &str,
        error_type: &str,
        message: &str,
        recoverable: bool,
    ) -> Result<()> {
        let store = open_transcript_store(&prepared.transcript_path)?;
        append_session_start_if_needed(&store, prepared)?;
        store
            .append(&StoredTranscriptEvent::message("user", &self.prompt))
            .context("append user message")?;
        store
            .append(&StoredTranscriptEvent::error(
                error_type,
                message,
                recoverable,
            ))
            .context("append error event")?;
        store
            .append(&StoredTranscriptEvent::SessionEnd {
                timestamp: Utc::now().to_rfc3339(),
                session_id: prepared.session_id.clone(),
                reason: format!("error:{error_type}"),
            })
            .context("append session end")?;

        self.update_session_index(prepared, provider_name, model, SessionStatus::Idle)
    }

    fn update_session_index(
        &self,
        prepared: &PreparedSession,
        provider_name: &str,
        model: &str,
        status: SessionStatus,
    ) -> Result<()> {
        let conversation =
            replay_transcript(&prepared.transcript_path).context("replay transcript for index")?;
        let workspace = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let now = Utc::now();
        let index_dir = prepared.app_dirs.session_index_dir();
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(index_dir.join("session_index.lock"))
            .context("open session index lock")?;
        lock.lock().context("lock session index")?;
        let mut index = SessionIndex::new(index_dir);
        index.load().context("load session index")?;

        let existing_entry = index.get(&prepared.session_id).cloned();
        let entry = SessionIndexEntry {
            session_id: prepared.session_id.clone(),
            workspace: Some(workspace),
            title: existing_entry
                .as_ref()
                .map(|entry| entry.title.clone())
                .unwrap_or_else(|| SessionIndexEntry::title_from_prompt(&self.prompt)),
            timestamp: existing_entry
                .as_ref()
                .map(|entry| entry.timestamp)
                .unwrap_or(now),
            last_activity: now,
            model: Some(model.to_string()),
            provider: Some(provider_name.to_string()),
            status,
            tags: existing_entry
                .as_ref()
                .map(|entry| entry.tags.clone())
                .unwrap_or_default(),
            message_count: conversation.messages.len(),
            tool_call_count: conversation.tool_calls.len(),
        };
        index.upsert(entry);
        index.save().context("save session index")
    }

    fn check_prerequisites(&self) -> Result<()> {
        if self.config.providers.is_empty() {
            println!("Warning: No providers configured");
        }

        let policy = LicensePolicy::load();
        for name in self.config.providers.keys() {
            if !policy.is_crate_allowed(name) {
                return Err(anyhow::anyhow!("Provider '{}' not allowed", name));
            }
        }

        Ok(())
    }
}

fn semble_available() -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| {
            let program = dir.join(format!("semble{}", std::env::consts::EXE_SUFFIX));
            let Ok(metadata) = program.metadata() else {
                return false;
            };
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
            }
            #[cfg(not(unix))]
            metadata.is_file()
        })
    })
}

fn nanogpt_search_policy(semble: bool, fff_tools: &[&str]) -> String {
    let semantic = if semble {
        "For repository code discovery, first call Shell with `semble search \"<query>\" .`.
Read the results before issuing another search. The executable is already available.
When the result gives the location, your next action is a bounded read at that location.
Run a separate exact search only for an exhaustive request or a specific gap in the results."
    } else {
        "The semble executable is unavailable in this runtime. Proceed with scoped search and do not probe for it."
    };
    let exact = if fff_tools.is_empty() {
        "No fff MCP tool was discovered. When an exact match or file listing is needed,
use scoped `rg -n` or `rg --files` through Shell. Do not invoke fff in Shell."
            .to_owned()
    } else {
        format!(
            "For exact matches and file discovery use the advertised fff MCP tools ({}).
Fall back to scoped `rg -n` or `rg --files` only if the relevant MCP tool fails.",
            fff_tools.join(", ")
        )
    };
    format!(
        "{semantic}\n{exact}\nFor code inspection use `sed -n 'START,ENDp' file` or pass `line_range: [start, end]` to ReadFile."
    )
}

impl Default for HeadlessRunner {
    fn default() -> Self {
        let config = Config::default();
        Self {
            config: config.clone(),
            prompt: String::new(),
            output_format: "stream-json".to_string(),
            catalog: ProviderCatalog::from_config(&config),
            session_id: Uuid::new_v4().to_string(),
            explicit_session_id: None,
            resume: false,
            resume_last: false,
            skills: SkillOptions::default(),
            resume_recent_dialogue: false,
            acp_instructions: None,
        }
    }
}

#[derive(Debug, Clone)]
struct PreparedSession {
    app_dirs: AppDirs,
    session_id: String,
    transcript_path: PathBuf,
    is_resume: bool,
}

fn agent_error_type(error: &AgentError) -> &'static str {
    match error {
        AgentError::MaxIterationsExceeded => "max_iterations",
        AgentError::Provider(_) => "provider",
        AgentError::ToolNotFound(_) => "tool_not_found",
        AgentError::ToolExecution(_) => "tool_execution",
        AgentError::Context(_) => "context",
        AgentError::ShellCommandDenied(_) => "shell_denied",
        AgentError::ShellCwdOutsideWorkspace(_) => "cwd_outside_workspace",
        AgentError::ShellTimeout => "shell_timeout",
        _ => "unknown",
    }
}

pub fn execute_run(
    prompt: &str,
    output: Option<String>,
    session_id: Option<String>,
    model: Option<String>,
    resume: bool,
    resume_last: bool,
) -> i32 {
    execute_run_with_skills(
        prompt,
        output,
        session_id,
        model,
        resume,
        resume_last,
        SkillOptions::default(),
    )
}

pub(crate) fn execute_run_with_skills(
    prompt: &str,
    output: Option<String>,
    session_id: Option<String>,
    model: Option<String>,
    resume: bool,
    resume_last: bool,
    skills: SkillOptions,
) -> i32 {
    match HeadlessRunner::new(
        prompt.to_string(),
        output,
        session_id,
        model,
        resume,
        resume_last,
    ) {
        Ok(mut runner) => {
            runner.skills = skills;
            let rt = tokio::runtime::Runtime::new().expect("Failed to create runtime");
            rt.block_on(runner.run())
        }
        Err(e) => {
            eprintln!("Failed to initialize headless runner: {}", e);
            5
        }
    }
}

fn retain_recent_dialogue(messages: &mut Vec<Message>) {
    let latest_request = messages
        .iter()
        .rposition(|message| matches!(message.role, MessageRole::User));
    let mut index = 0;
    messages.retain(|message| {
        let retain = match message.role {
            MessageRole::System => true,
            MessageRole::User | MessageRole::Assistant => {
                latest_request.is_none_or(|start| index >= start)
            }
            MessageRole::Tool => false,
        };
        index += 1;
        retain
    });
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
