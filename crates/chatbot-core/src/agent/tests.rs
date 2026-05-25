use super::*;
use async_trait::async_trait;
use chatbot_provider_api::{ChatMessage, Choice, ToolCallSpec};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[allow(dead_code)]
struct DummyProvider;

#[async_trait]
impl ModelProvider for DummyProvider {
    async fn chat(&self, _request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        Err(ProviderError::Capability("dummy".to_string()))
    }

    async fn streaming_chat(
        &self,
        _request: ChatRequest,
    ) -> Result<StreamingResponse, ProviderError> {
        Err(ProviderError::Capability("dummy".to_string()))
    }

    async fn count_tokens(&self, _text: &str) -> Result<usize, ProviderError> {
        Ok(0)
    }

    fn provider_name(&self) -> &str {
        "dummy"
    }

    fn supports_structured_output(&self) -> bool {
        false
    }

    fn supports_streaming(&self) -> bool {
        false
    }

    fn supports_tool_calls(&self) -> bool {
        false
    }
}

#[test]
fn test_agent_config_default() {
    let config = AgentConfig::default();
    assert_eq!(config.mode, AgentMode::Interactive);
    assert_eq!(config.max_iterations, usize::MAX);
    assert_eq!(config.timeout_secs, 300);
}

#[test]
fn test_agent_error_exit_codes() {
    assert_eq!(AgentError::MaxIterationsExceeded.exit_code(), 7);
    assert_eq!(AgentError::ToolNotFound("foo".into()).exit_code(), 10);
    assert_eq!(AgentError::ToolExecution("foo".into()).exit_code(), 3);
    assert_eq!(AgentError::Context("foo".into()).exit_code(), 9);
    assert_eq!(AgentError::Provider("foo".into()).exit_code(), 2);
    assert_eq!(AgentError::ShellCommandDenied("foo".into()).exit_code(), 5);
    assert_eq!(AgentError::SafetyPolicy("foo".into()).exit_code(), 5);
    assert_eq!(AgentError::Config("foo".into()).exit_code(), 6);
    assert_eq!(AgentError::Ui("foo".into()).exit_code(), 1);
}

#[test]
fn test_agent_error_user_messages() {
    assert_eq!(
        AgentError::ToolNotFound("test_tool".into()).user_message(),
        "Tool 'test_tool' was not found in the registry."
    );
    assert_eq!(
        AgentError::MaxIterationsExceeded.user_message(),
        "Maximum iterations reached. The task may require too many steps."
    );
}

#[test]
fn test_tool_failure_message_is_not_prefixed_twice() {
    assert_eq!(
        super::format_tool_failure(&AgentError::ToolExecution("invalid type: string".into())),
        "Tool execution failed: invalid type: string"
    );
    assert_eq!(
        super::format_tool_failure(&AgentError::ToolNotFound("test_tool".into())),
        "Tool execution failed: Tool 'test_tool' was not found in the registry."
    );
}

#[test]
fn test_agent_error_retryable() {
    assert!(AgentError::Provider("err".into()).is_retryable());
    assert!(AgentError::ShellTimeout.is_retryable());
    assert!(AgentError::State("err".into()).is_retryable());
    assert!(!AgentError::MaxIterationsExceeded.is_retryable());
    assert!(!AgentError::ToolNotFound("x".into()).is_retryable());
}

#[test]
fn test_agent_scheduler_builder() {
    let config = AgentConfig::default();
    let mut agent = Agent::new(config.clone())
        .with_scheduler(ToolScheduler::new().with_max_concurrent(4))
        .with_max_concurrent(2);

    let metadata = ToolMetadata {
        name: "test_tool".to_string(),
        can_parallelize: true,
        retry_count: 3,
        retry_backoff_ms: 100,
        dependencies: vec![],
    };
    agent.register_tool_metadata(metadata);

    assert_eq!(agent.scheduler.get_pending_count(), 0);
}

struct NoToolProvider;

#[async_trait]
impl ModelProvider for NoToolProvider {
    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        assert!(
            request.tools.is_none(),
            "Should not include tools when provider doesn't support them"
        );
        Ok(ChatResponse {
            id: "no-tools-1".to_string(),
            model: request.model,
            choices: vec![Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".to_string(),
                    content: "Hello".to_string(),
                    name: None,
                    tool_calls: None,
                    tool_result: None,
                },
                finish_reason: Some("stop".to_string()),
            }],
            usage: Some(Usage {
                input_tokens: 5,
                output_tokens: 10,
                cached_tokens: None,
                total_tokens: Some(15),
            }),
        })
    }

    async fn streaming_chat(
        &self,
        _request: ChatRequest,
    ) -> Result<StreamingResponse, ProviderError> {
        Err(ProviderError::Capability("streaming".to_string()))
    }

    async fn count_tokens(&self, _text: &str) -> Result<usize, ProviderError> {
        Ok(5)
    }

    fn provider_name(&self) -> &str {
        "no_tool_provider"
    }

    fn supports_structured_output(&self) -> bool {
        false
    }

    fn supports_streaming(&self) -> bool {
        false
    }

    fn supports_tool_calls(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn test_agent_run_no_tools() {
    let provider = NoToolProvider;
    let mut agent = Agent::new(AgentConfig::default());

    let result = agent.run(&provider, vec![], "test-model".to_string()).await;
    assert!(result.is_ok());
}

struct SequentialToolProvider {
    calls: AtomicUsize,
    file_path: String,
}

#[async_trait]
impl ModelProvider for SequentialToolProvider {
    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        let call_index = self.calls.fetch_add(1, Ordering::SeqCst);

        if call_index == 0 {
            assert!(
                request.tools.is_some(),
                "Tool-capable providers should receive tool definitions"
            );
            return Ok(ChatResponse {
                id: "sequential-1".to_string(),
                model: request.model,
                choices: vec![Choice {
                    index: 0,
                    message: ChatMessage {
                        role: "assistant".to_string(),
                        content: String::new(),
                        name: None,
                        tool_calls: Some(vec![ToolCallSpec {
                            id: "tool-1".to_string(),
                            name: "ReadFile".to_string(),
                            arguments: serde_json::json!({
                                "path": self.file_path,
                            }),
                        }]),
                        tool_result: None,
                    },
                    finish_reason: Some("tool_calls".to_string()),
                }],
                usage: Some(Usage {
                    input_tokens: 10,
                    output_tokens: 5,
                    cached_tokens: None,
                    total_tokens: Some(15),
                }),
            });
        }

        assert!(
            request.messages.iter().any(|message| {
                message.role == "tool"
                    && message.content.contains("sequential tool content")
                    && message
                        .tool_result
                        .as_ref()
                        .map(|tool_result| {
                            tool_result.tool_call_id == "tool-1"
                                && tool_result.content.contains("sequential tool content")
                                && tool_result.is_error == Some(false)
                        })
                        .unwrap_or(false)
            }),
            "Follow-up request should include the sequential tool result"
        );

        Ok(ChatResponse {
            id: "sequential-2".to_string(),
            model: request.model,
            choices: vec![Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".to_string(),
                    content: "done".to_string(),
                    name: None,
                    tool_calls: None,
                    tool_result: None,
                },
                finish_reason: Some("stop".to_string()),
            }],
            usage: Some(Usage {
                input_tokens: 15,
                output_tokens: 5,
                cached_tokens: None,
                total_tokens: Some(20),
            }),
        })
    }

    async fn streaming_chat(
        &self,
        _request: ChatRequest,
    ) -> Result<StreamingResponse, ProviderError> {
        Err(ProviderError::Capability("streaming".to_string()))
    }

    async fn count_tokens(&self, _text: &str) -> Result<usize, ProviderError> {
        Ok(5)
    }

    fn provider_name(&self) -> &str {
        "sequential_tool_provider"
    }

    fn supports_structured_output(&self) -> bool {
        false
    }

    fn supports_streaming(&self) -> bool {
        false
    }

    fn supports_tool_calls(&self) -> bool {
        true
    }
}

#[tokio::test]
async fn test_agent_finishes_when_restricted_workflow_reports_a_blocker() {
    struct BlockedWorkflow;

    #[async_trait]
    impl crate::McpRouter for BlockedWorkflow {
        async fn route(
            &self,
            _tool_name: &str,
            _arguments: serde_json::Value,
        ) -> Result<String, AgentError> {
            Ok(r#"{"ok":false,"blocker":"HUD is hidden"}"#.into())
        }

        async fn workflow_stop_reason(&self) -> Option<String> {
            Some("Workflow paused. HUD is hidden".into())
        }
    }

    let provider = SequentialToolProvider {
        calls: AtomicUsize::new(0),
        file_path: "fixture".into(),
    };
    let executor = ToolExecutor::new().with_restricted_tools(
        Arc::new(BlockedWorkflow),
        vec![chatbot_provider_api::ToolDefinition {
            name: "ReadFile".into(),
            description: "Fixture workflow".into(),
            parameters: serde_json::json!({}),
        }],
    );
    let result = Agent::new(AgentConfig::default())
        .with_tool_executor(Arc::new(executor))
        .run(&provider, vec![], "test-model".into())
        .await
        .unwrap();
    assert_eq!(provider.calls.load(Ordering::SeqCst), 1);
    assert_eq!(result.tool_results.len(), 1);
    assert_eq!(result.final_message, "Workflow paused. HUD is hidden");
    assert!(result.workflow_blocked);
    assert!(result.transcript_events.iter().any(|event| matches!(
        event,
        TranscriptEvent::Error { error_type, message, recoverable: true, .. }
            if error_type == WORKFLOW_BLOCKED && message == &result.final_message
    )));
    assert!(!result
        .transcript_events
        .iter()
        .any(|event| matches!(event, TranscriptEvent::FinalResult { .. })));
}

#[tokio::test]
async fn test_agent_run_completes_sequential_tool_calls() {
    let workspace = tempfile::tempdir().unwrap();
    let workspace_root = workspace.path().canonicalize().unwrap();
    let file_name = "sequential.txt";
    std::fs::write(workspace_root.join(file_name), "sequential tool content")
        .expect("write temp file");

    let provider = SequentialToolProvider {
        calls: AtomicUsize::new(0),
        file_path: file_name.into(),
    };
    let context = crate::tool_executor::ToolExecutionContext {
        workspace_root,
        ..Default::default()
    };
    let mut agent = Agent::new(AgentConfig::default())
        .with_tool_executor(Arc::new(ToolExecutor::with_context(context)));

    let result = agent
        .run(&provider, vec![], "test-model".to_string())
        .await
        .expect("sequential tool call should complete");

    assert_eq!(result.final_message, "done");
    assert_eq!(result.tool_results.len(), 1);
    assert_eq!(result.tool_results[0].tool_name, "ReadFile");
    assert!(agent.scheduler.is_idle());
    assert_eq!(provider.calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn test_agent_emits_tool_use_before_executing_tool() {
    for can_parallelize in [false, true] {
        let workspace = tempfile::tempdir().unwrap();
        let path = workspace.path().join("tool-input.txt");
        let context = crate::tool_executor::ToolExecutionContext {
            workspace_root: workspace.path().canonicalize().unwrap(),
            ..Default::default()
        };
        let mut agent = Agent::new(AgentConfig::default())
            .with_tool_executor(Arc::new(ToolExecutor::with_context(context)));
        agent.register_tool_metadata(ToolMetadata {
            name: "ReadFile".to_string(),
            can_parallelize,
            ..Default::default()
        });
        agent.set_transcript_listener(Some(Arc::new(move |event| {
            if matches!(event, TranscriptEvent::ToolUse { tool_call_id, .. } if tool_call_id == "tool-1") {
                assert!(!path.exists());
                std::fs::write(&path, "sequential tool content").unwrap();
            }
        })));
        let provider = SequentialToolProvider {
            calls: AtomicUsize::new(0),
            file_path: "tool-input.txt".to_string(),
        };
        let result = agent
            .run(&provider, vec![], "test-model".to_string())
            .await
            .unwrap();
        assert_eq!(result.final_message, "done");
    }
}

struct ParallelFailingToolProvider {
    calls: AtomicUsize,
    missing_path: String,
}

#[async_trait]
impl ModelProvider for ParallelFailingToolProvider {
    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        let call_index = self.calls.fetch_add(1, Ordering::SeqCst);

        if call_index == 0 {
            return Ok(ChatResponse {
                id: "parallel-fail-1".to_string(),
                model: request.model,
                choices: vec![Choice {
                    index: 0,
                    message: ChatMessage {
                        role: "assistant".to_string(),
                        content: String::new(),
                        name: None,
                        tool_calls: Some(vec![ToolCallSpec {
                            id: "parallel-tool-1".to_string(),
                            name: "ReadFile".to_string(),
                            arguments: serde_json::json!({
                                "path": self.missing_path,
                            }),
                        }]),
                        tool_result: None,
                    },
                    finish_reason: Some("tool_calls".to_string()),
                }],
                usage: Some(Usage {
                    input_tokens: 8,
                    output_tokens: 4,
                    cached_tokens: None,
                    total_tokens: Some(12),
                }),
            });
        }

        assert!(
            request.messages.iter().any(|message| {
                message.role == "tool"
                    && message.content.contains("Tool execution failed:")
                    && message
                        .tool_result
                        .as_ref()
                        .map(|tool_result| {
                            tool_result.tool_call_id == "parallel-tool-1"
                                && tool_result.content.contains("Tool execution failed:")
                                && tool_result.is_error == Some(true)
                        })
                        .unwrap_or(false)
            }),
            "Follow-up request should include the failed parallel tool result"
        );

        Ok(ChatResponse {
            id: "parallel-fail-2".to_string(),
            model: request.model,
            choices: vec![Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".to_string(),
                    content: "parallel failure handled".to_string(),
                    name: None,
                    tool_calls: None,
                    tool_result: None,
                },
                finish_reason: Some("stop".to_string()),
            }],
            usage: Some(Usage {
                input_tokens: 10,
                output_tokens: 3,
                cached_tokens: None,
                total_tokens: Some(13),
            }),
        })
    }

    async fn streaming_chat(
        &self,
        _request: ChatRequest,
    ) -> Result<StreamingResponse, ProviderError> {
        Err(ProviderError::Capability("streaming".to_string()))
    }

    async fn count_tokens(&self, _text: &str) -> Result<usize, ProviderError> {
        Ok(5)
    }

    fn provider_name(&self) -> &str {
        "parallel_failing_tool_provider"
    }

    fn supports_structured_output(&self) -> bool {
        false
    }

    fn supports_streaming(&self) -> bool {
        false
    }

    fn supports_tool_calls(&self) -> bool {
        true
    }
}

#[tokio::test]
async fn test_agent_run_marks_failed_parallel_tool_calls_failed() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let missing_path = std::env::temp_dir()
        .join(format!("chatbot-agent-missing-{unique}.txt"))
        .to_string_lossy()
        .into_owned();

    let provider = ParallelFailingToolProvider {
        calls: AtomicUsize::new(0),
        missing_path,
    };
    let mut agent = Agent::new(AgentConfig::default()).with_max_concurrent(2);
    agent.register_tool_metadata(ToolMetadata {
        name: "ReadFile".to_string(),
        can_parallelize: true,
        retry_count: 3,
        retry_backoff_ms: 100,
        dependencies: vec![],
    });

    let result = agent
        .run(&provider, vec![], "test-model".to_string())
        .await
        .expect("parallel tool failure should still complete the run");

    assert_eq!(result.final_message, "parallel failure handled");
    assert_eq!(result.tool_results.len(), 1);
    assert_eq!(result.tool_results[0].tool_name, "ReadFile");
    assert!(agent.scheduler_mut().retry("parallel-tool-1"));
    assert_eq!(agent.scheduler().get_pending_count(), 1);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 2);
}

struct MaxTokensSequenceProvider {
    calls: AtomicUsize,
    responses: Vec<(&'static str, Option<&'static str>, bool)>,
}

#[async_trait]
impl ModelProvider for MaxTokensSequenceProvider {
    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        let idx = self.calls.fetch_add(1, Ordering::SeqCst);
        let (content, finish_reason, call_read_tool) = self
            .responses
            .get(idx)
            .copied()
            .unwrap_or_else(|| *self.responses.last().unwrap());
        let tool_calls = call_read_tool.then(|| {
            vec![ToolCallSpec {
                id: format!("tool-max-{idx}"),
                name: "FileSize".to_string(),
                arguments: serde_json::json!({"path": "Cargo.toml"}),
            }]
        });
        Ok(ChatResponse {
            id: format!("max-tokens-{idx}"),
            model: request.model,
            choices: vec![Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".to_string(),
                    content: content.to_string(),
                    name: None,
                    tool_calls,
                    tool_result: None,
                },
                finish_reason: finish_reason.map(str::to_string),
            }],
            usage: Some(Usage {
                input_tokens: 100,
                output_tokens: 4096,
                cached_tokens: None,
                total_tokens: Some(4196),
            }),
        })
    }

    async fn streaming_chat(
        &self,
        _request: ChatRequest,
    ) -> Result<StreamingResponse, ProviderError> {
        Err(ProviderError::Capability("streaming".to_string()))
    }

    async fn count_tokens(&self, _text: &str) -> Result<usize, ProviderError> {
        Ok(0)
    }

    fn provider_name(&self) -> &str {
        "max_tokens_sequence_provider"
    }

    fn supports_structured_output(&self) -> bool {
        false
    }

    fn supports_streaming(&self) -> bool {
        false
    }

    fn supports_tool_calls(&self) -> bool {
        true
    }
}

#[tokio::test]
async fn test_agent_errors_when_max_tokens_exhausted_with_empty_response() {
    let provider = MaxTokensSequenceProvider {
        calls: AtomicUsize::new(0),
        responses: vec![("", Some("max_tokens"), false)],
    };
    let mut agent = Agent::new(AgentConfig::default());
    let err = agent
        .run(&provider, vec![], "MiniMax-M4".to_string())
        .await
        .expect_err("empty max_tokens response should fail rather than return blank success");
    assert!(matches!(err, AgentError::Provider(_)), "{err:?}");
    assert!(err.to_string().contains("max_tokens"), "{err}");
}

#[tokio::test]
async fn test_agent_auto_continues_when_max_tokens_stops_before_tool_call() {
    let provider = MaxTokensSequenceProvider {
        calls: AtomicUsize::new(0),
        responses: vec![
            (
                "The code is here and the run is straightforward to prepare. Let me build the run directory.",
                Some("max_tokens"),
                false,
            ),
            ("", Some("tool_calls"), true),
            ("Run directory prepared.", Some("stop"), false),
        ],
    };
    let mut agent = Agent::new(AgentConfig::default());
    let result = agent
        .run(&provider, vec![], "MiniMax-M4".to_string())
        .await
        .expect("agent should continue after max_tokens before tool call");
    assert_eq!(result.final_message, "Run directory prepared.");
    assert_eq!(result.tool_results.len(), 1);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn test_agent_auto_continues_truncated_prose_and_joins_final_reply() {
    let provider = MaxTokensSequenceProvider {
        calls: AtomicUsize::new(0),
        responses: vec![
            ("Part 1.", Some("max_tokens"), false),
            ("Part 2.", Some("stop"), false),
        ],
    };
    let mut agent = Agent::new(AgentConfig::default());
    let result = agent
        .run(&provider, vec![], "MiniMax-M4".to_string())
        .await
        .expect("agent should auto-continue truncated prose");
    assert_eq!(result.final_message, "Part 1.\n\nPart 2.");
    assert_eq!(provider.calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn test_agent_caps_max_tokens_continuations_and_preserves_partial_text() {
    let provider = MaxTokensSequenceProvider {
        calls: AtomicUsize::new(0),
        responses: vec![("partial reply", Some("max_tokens"), false)],
    };
    let mut agent = Agent::new(AgentConfig::default());
    let result = agent
        .run(&provider, vec![], "MiniMax-M4".to_string())
        .await
        .expect("bounded continuations should return accumulated partial text");
    assert!(result.final_message.contains("partial reply"));
    assert_eq!(provider.calls.load(Ordering::SeqCst), 3);
}
