use super::*;
use chatbot_core::TranscriptEvent;
use chatbot_provider_api::Usage;
use chatbot_state::TranscriptStore;

#[test]
fn nanogpt_search_policy_tracks_the_available_tools() {
    let with_search_tools = nanogpt_search_policy(true, &["mcp__fff__grep"]);
    assert!(with_search_tools.contains("semble search"));
    assert!(with_search_tools.contains("mcp__fff__grep"));
    assert!(with_search_tools.contains("sed -n 'START,ENDp'"));

    let without_search_tools = nanogpt_search_policy(false, &[]);
    assert!(!without_search_tools.contains("semble search"));
    assert!(without_search_tools.contains("rg --files"));
    assert!(!without_search_tools.contains("mcp__fff__"));
}

#[test]
fn test_headless_runner_default() {
    let runner = HeadlessRunner::default();
    assert_eq!(runner.output_format, "stream-json");
}

#[test]
fn test_load_resumed_messages_replays_transcript_messages() {
    let temp_dir = tempfile::tempdir().unwrap();
    let transcript_path = temp_dir.path().join("session.jsonl");
    let store = TranscriptStore::new(transcript_path.clone()).unwrap();
    store.open().unwrap();
    store
        .append(&chatbot_state::TranscriptEvent::message("user", "hello"))
        .unwrap();
    store
        .append(&chatbot_state::TranscriptEvent::message("assistant", "hi"))
        .unwrap();

    let messages = load_resumed_messages(&transcript_path).unwrap();
    assert_eq!(messages.len(), 2);
    assert!(matches!(
        messages[0].role,
        chatbot_provider_api::adapter::MessageRole::User
    ));
    assert_eq!(messages[0].content, "hello");
    assert!(matches!(
        messages[1].role,
        chatbot_provider_api::adapter::MessageRole::Assistant
    ));
    assert_eq!(messages[1].content, "hi");
}

#[test]
fn test_session_title_truncates_long_first_line() {
    let title = SessionIndexEntry::title_from_prompt(
        "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz",
    );
    assert!(title.ends_with("..."));
    assert!(title.len() <= 63);
}

#[test]
fn test_json_run_result_success_serialization() {
    let result = JsonRunResult::success(
        "test-session-123".to_string(),
        "Task completed successfully".to_string(),
        Usage {
            input_tokens: 100,
            output_tokens: 50,
            cached_tokens: None,
            total_tokens: Some(150),
        },
        vec![ToolResultJson {
            tool_name: "ReadFile".to_string(),
            tool_call_id: "call_abc123".to_string(),
            output: "file contents here".to_string(),
        }],
    );

    let json = result.to_json();
    assert!(json.contains("test-session-123"));
    assert!(json.contains("Task completed successfully"));
    assert!(json.contains("100"));
    assert!(json.contains("ReadFile"));
    assert!(json.contains("call_abc123"));
}

#[test]
fn test_json_run_result_failure_serialization() {
    let result = JsonRunResult::failure(
        "test-session-456".to_string(),
        "provider_error".to_string(),
        "Authentication failed: invalid API key".to_string(),
    );

    let json = result.to_json();
    assert!(json.contains("test-session-456"));
    assert!(json.contains("provider_error"));
    assert!(json.contains("Authentication failed"));
}

#[test]
fn test_json_run_result_has_all_required_fields() {
    let result = JsonRunResult::success(
        "session-789".to_string(),
        "Final response text".to_string(),
        Usage {
            input_tokens: 200,
            output_tokens: 100,
            cached_tokens: None,
            total_tokens: Some(300),
        },
        vec![
            ToolResultJson {
                tool_name: "ReadFile".to_string(),
                tool_call_id: "call_1".to_string(),
                output: "output 1".to_string(),
            },
            ToolResultJson {
                tool_name: "WriteFile".to_string(),
                tool_call_id: "call_2".to_string(),
                output: "output 2".to_string(),
            },
        ],
    );

    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("Must be valid JSON");
    assert_eq!(parsed["session_id"], "session-789");
    assert_eq!(parsed["result"], "Final response text");
    assert_eq!(parsed["usage"]["input_tokens"], 200);
    assert_eq!(parsed["usage"]["output_tokens"], 100);
    assert_eq!(parsed["usage"]["total_tokens"], 300);
    assert_eq!(parsed["tool_results"].as_array().unwrap().len(), 2);
    assert!(parsed["error"].is_null());
}

#[test]
fn test_json_run_result_failure_has_error_details() {
    let result = JsonRunResult::failure(
        "session-err".to_string(),
        "max_iterations".to_string(),
        "Agent reached maximum iterations".to_string(),
    );

    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("Must be valid JSON");
    assert_eq!(parsed["session_id"], "session-err");
    assert!(parsed["result"].is_null());
    assert!(parsed["usage"].is_null());
    assert!(parsed["tool_results"].as_array().unwrap().is_empty());
    assert_eq!(parsed["error"]["error_type"], "max_iterations");
    assert_eq!(
        parsed["error"]["message"],
        "Agent reached maximum iterations"
    );
}

#[test]
fn test_json_run_result_error_types() {
    let test_cases = vec![
        ("prerequisites", "Configuration missing"),
        ("no_providers", "No providers configured"),
        ("provider_not_configured", "Provider not found"),
        ("unknown_model", "Model alias unknown"),
        ("max_iterations", "Iterations exceeded"),
        ("provider", "API error occurred"),
        ("tool_execution", "Tool failed"),
    ];

    for (error_type, message) in test_cases {
        let result = JsonRunResult::failure(
            "session-test".to_string(),
            error_type.to_string(),
            message.to_string(),
        );
        let json = result.to_json();
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("Must be valid JSON");
        assert_eq!(
            parsed["error"]["error_type"], error_type,
            "Error type {} should serialize correctly",
            error_type
        );
    }
}

#[test]
fn test_stream_json_event_ordering_success() {
    let events = [
        TranscriptEvent::SessionStart {
            timestamp: "2024-01-01T00:00:00Z".to_string(),
            session_id: "test-session".to_string(),
            working_directory: std::path::PathBuf::from("/test"),
        },
        TranscriptEvent::Message {
            timestamp: "2024-01-01T00:00:01Z".to_string(),
            role: "user".to_string(),
            content: "Test prompt".to_string(),
        },
        TranscriptEvent::Message {
            timestamp: "2024-01-01T00:00:02Z".to_string(),
            role: "assistant".to_string(),
            content: "Test response".to_string(),
        },
        TranscriptEvent::Usage {
            timestamp: "2024-01-01T00:00:03Z".to_string(),
            input_tokens: 10,
            output_tokens: 20,
            total_tokens: 30,
        },
        TranscriptEvent::FinalResult {
            timestamp: "2024-01-01T00:00:04Z".to_string(),
            summary: "Test response".to_string(),
            tool_count: 0,
            total_usage: chatbot_core::UsageSummary {
                input_tokens: 10,
                output_tokens: 20,
                total_tokens: 30,
                tool_calls: 0,
            },
        },
        TranscriptEvent::SessionEnd {
            timestamp: "2024-01-01T00:00:05Z".to_string(),
            session_id: "test-session".to_string(),
            reason: "completed".to_string(),
        },
    ];

    let jsonl_lines: Vec<String> = events
        .iter()
        .map(|event| serde_json::to_string(event).expect("Should serialize"))
        .collect();

    assert!(jsonl_lines[0].contains("\"type\":\"session_start\""));
    assert!(jsonl_lines[1].contains("\"type\":\"message\""));
    assert!(jsonl_lines[2].contains("\"type\":\"message\""));
    assert!(jsonl_lines[3].contains("\"type\":\"usage\""));
    assert!(jsonl_lines[4].contains("\"type\":\"final_result\""));
    assert!(jsonl_lines
        .last()
        .expect("Should have session_end")
        .contains("\"type\":\"session_end\""));
}

#[test]
fn test_stream_json_event_ordering_failure() {
    let events = [
        TranscriptEvent::SessionStart {
            timestamp: "2024-01-01T00:00:00Z".to_string(),
            session_id: "test-session".to_string(),
            working_directory: std::path::PathBuf::from("/test"),
        },
        TranscriptEvent::Error {
            timestamp: "2024-01-01T00:00:01Z".to_string(),
            error_type: "provider".to_string(),
            message: "Connection failed".to_string(),
            recoverable: true,
        },
        TranscriptEvent::SessionEnd {
            timestamp: "2024-01-01T00:00:02Z".to_string(),
            session_id: "test-session".to_string(),
            reason: "error:provider".to_string(),
        },
    ];

    let jsonl_lines: Vec<String> = events
        .iter()
        .map(|event| serde_json::to_string(event).expect("Should serialize"))
        .collect();

    assert!(jsonl_lines[0].contains("\"type\":\"session_start\""));
    assert!(jsonl_lines[1].contains("\"type\":\"error\""));
    assert!(jsonl_lines[1].contains("provider"));
    assert!(jsonl_lines
        .last()
        .expect("Should have session_end")
        .contains("\"type\":\"session_end\""));
    assert!(jsonl_lines
        .last()
        .expect("Should have session_end")
        .contains("error:provider"));
}

#[test]
fn test_stream_json_event_ordering_with_tool_calls() {
    let events = [
        TranscriptEvent::SessionStart {
            timestamp: "2024-01-01T00:00:00Z".to_string(),
            session_id: "test-session".to_string(),
            working_directory: std::path::PathBuf::from("/test"),
        },
        TranscriptEvent::Message {
            timestamp: "2024-01-01T00:00:01Z".to_string(),
            role: "user".to_string(),
            content: "Read the file".to_string(),
        },
        TranscriptEvent::ToolUse {
            timestamp: "2024-01-01T00:00:02Z".to_string(),
            tool_name: "ReadFile".to_string(),
            tool_call_id: "call_123".to_string(),
            arguments: serde_json::json!({"path": "/src/main.rs"}),
        },
        TranscriptEvent::ToolResult {
            timestamp: "2024-01-01T00:00:03Z".to_string(),
            tool_call_id: "call_123".to_string(),
            success: true,
            output: "file contents".to_string(),
        },
        TranscriptEvent::Message {
            timestamp: "2024-01-01T00:00:04Z".to_string(),
            role: "assistant".to_string(),
            content: "I read the file".to_string(),
        },
        TranscriptEvent::Usage {
            timestamp: "2024-01-01T00:00:05Z".to_string(),
            input_tokens: 50,
            output_tokens: 30,
            total_tokens: 80,
        },
        TranscriptEvent::FinalResult {
            timestamp: "2024-01-01T00:00:06Z".to_string(),
            summary: "I read the file".to_string(),
            tool_count: 1,
            total_usage: chatbot_core::UsageSummary {
                input_tokens: 50,
                output_tokens: 30,
                total_tokens: 80,
                tool_calls: 1,
            },
        },
        TranscriptEvent::SessionEnd {
            timestamp: "2024-01-01T00:00:07Z".to_string(),
            session_id: "test-session".to_string(),
            reason: "completed".to_string(),
        },
    ];

    let jsonl_lines: Vec<String> = events
        .iter()
        .map(|event| serde_json::to_string(event).expect("Should serialize"))
        .collect();

    let tool_use_idx = jsonl_lines
        .iter()
        .position(|line| line.contains("\"type\":\"tool_use\""))
        .expect("Should have tool_use");
    let tool_result_idx = jsonl_lines
        .iter()
        .position(|line| line.contains("\"type\":\"tool_result\""))
        .expect("Should have tool_result");
    let final_result_idx = jsonl_lines
        .iter()
        .position(|line| line.contains("\"type\":\"final_result\""))
        .expect("Should have final_result");
    let session_end_idx = jsonl_lines.len() - 1;

    assert!(
        tool_use_idx < tool_result_idx,
        "tool_use should come before tool_result"
    );
    assert!(
        tool_result_idx < final_result_idx,
        "tool_result should come before final_result"
    );
    assert!(
        final_result_idx < session_end_idx,
        "final_result should come before session_end"
    );
    assert!(jsonl_lines
        .last()
        .expect("Should have session_end")
        .contains("\"type\":\"session_end\""));
}

#[test]
fn test_stream_json_final_result_has_required_fields() {
    let final_result = TranscriptEvent::FinalResult {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        summary: "Task completed successfully".to_string(),
        tool_count: 3,
        total_usage: chatbot_core::UsageSummary {
            input_tokens: 100,
            output_tokens: 50,
            total_tokens: 150,
            tool_calls: 3,
        },
    };

    let json = serde_json::to_string(&final_result).expect("Should serialize");
    assert!(json.contains("\"type\":\"final_result\""));
    assert!(json.contains("Task completed successfully"));
    assert!(json.contains("\"tool_count\":3"));
    assert!(json.contains("\"input_tokens\":100"));
    assert!(json.contains("\"output_tokens\":50"));
    assert!(json.contains("\"total_tokens\":150"));
    assert!(json.contains("\"tool_calls\":3"));
}

#[test]
fn test_stream_json_error_event_has_required_fields() {
    let error_event = TranscriptEvent::Error {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        error_type: "max_iterations".to_string(),
        message: "Maximum iterations exceeded".to_string(),
        recoverable: false,
    };

    let json = serde_json::to_string(&error_event).expect("Should serialize");
    assert!(json.contains("\"type\":\"error\""));
    assert!(json.contains("max_iterations"));
    assert!(json.contains("Maximum iterations exceeded"));
    assert!(json.contains("\"recoverable\":false"));
}

#[test]
fn test_stream_json_session_end_has_required_fields() {
    let session_end = TranscriptEvent::SessionEnd {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        session_id: "sess-123".to_string(),
        reason: "completed".to_string(),
    };

    let json = serde_json::to_string(&session_end).expect("Should serialize");
    assert!(json.contains("\"type\":\"session_end\""));
    assert!(json.contains("sess-123"));
    assert!(json.contains("completed"));
}

#[test]
fn test_stream_json_tool_use_has_required_fields() {
    let tool_use = TranscriptEvent::ToolUse {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        tool_name: "ReadFile".to_string(),
        tool_call_id: "call_abc".to_string(),
        arguments: serde_json::json!({"path": "/src/main.rs"}),
    };

    let json = serde_json::to_string(&tool_use).expect("Should serialize");
    assert!(json.contains("\"type\":\"tool_use\""));
    assert!(json.contains("ReadFile"));
    assert!(json.contains("call_abc"));
}

#[test]
fn test_stream_json_tool_result_has_required_fields() {
    let tool_result = TranscriptEvent::ToolResult {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        tool_call_id: "call_abc".to_string(),
        success: true,
        output: "file contents here".to_string(),
    };

    let json = serde_json::to_string(&tool_result).expect("Should serialize");
    assert!(json.contains("\"type\":\"tool_result\""));
    assert!(json.contains("call_abc"));
    assert!(json.contains("\"success\":true"));
    assert!(json.contains("file contents here"));
}

#[test]
fn test_stream_json_usage_has_required_fields() {
    let usage = TranscriptEvent::Usage {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        input_tokens: 100,
        output_tokens: 50,
        total_tokens: 150,
    };

    let json = serde_json::to_string(&usage).expect("Should serialize");
    assert!(json.contains("\"type\":\"usage\""));
    assert!(json.contains("\"input_tokens\":100"));
    assert!(json.contains("\"output_tokens\":50"));
    assert!(json.contains("\"total_tokens\":150"));
}

#[test]
fn test_stream_json_init_event_has_required_fields() {
    let init = TranscriptEvent::SessionStart {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        session_id: "sess-init".to_string(),
        working_directory: std::path::PathBuf::from("/workspace"),
    };

    let json = serde_json::to_string(&init).expect("Should serialize");
    assert!(json.contains("\"type\":\"session_start\""));
    assert!(json.contains("sess-init"));
    assert!(json.contains("/workspace"));
}

#[test]
fn test_resolve_model_via_alias_resolution() {
    let mut config = Config::default();
    config.providers.insert(
        "openai".to_string(),
        crate::config::ProviderConfig {
            r#type: "openai".to_string(),
            api_key: Some("sk-test".to_string()),
            ..Default::default()
        },
    );
    config
        .model
        .aliases
        .insert("fast".to_string(), "openai:gpt-5.3".to_string());
    let catalog = ProviderCatalog::from_config(&config);

    let resolved = catalog.resolve_model("fast").expect("Alias should resolve");
    assert_eq!(resolved.provider_name, "openai");
    assert_eq!(resolved.model, "gpt-5.3");
}

#[test]
fn test_resolve_model_direct_provider_model() {
    let mut config = Config::default();
    config.providers.insert(
        "openai".to_string(),
        crate::config::ProviderConfig {
            r#type: "openai".to_string(),
            api_key: Some("sk-test".to_string()),
            ..Default::default()
        },
    );
    let catalog = ProviderCatalog::from_config(&config);

    let resolved = catalog
        .resolve_model("openai:gpt-5.5")
        .expect("Direct spec should resolve");
    assert_eq!(resolved.provider_name, "openai");
    assert_eq!(resolved.model, "gpt-5.5");
}

#[test]
fn test_resolve_model_unknown_alias_returns_error() {
    let config = Config::default();
    let catalog = ProviderCatalog::from_config(&config);

    let result = catalog.resolve_model("nonexistent-alias");
    assert!(matches!(
        result,
        Err(crate::provider_catalog::ModelResolveError::UnknownModel { .. })
    ));
}

#[test]
fn test_resolve_model_missing_provider_returns_error() {
    let config = Config::default();
    let catalog = ProviderCatalog::from_config(&config);

    let result = catalog.resolve_model("openai:gpt-5.5");
    assert!(matches!(
        result,
        Err(crate::provider_catalog::ModelResolveError::ProviderNotConfigured { .. })
    ));
}

#[test]
fn test_resolve_provider_uses_catalog_alias() {
    let config = {
        let mut c = Config::default();
        c.model.default = "fast".to_string();
        c.providers.insert(
            "openai".to_string(),
            crate::config::ProviderConfig {
                r#type: "openai".to_string(),
                api_key: Some("sk-test-key".to_string()),
                ..Default::default()
            },
        );
        c.model
            .aliases
            .insert("fast".to_string(), "openai:gpt-5.3".to_string());
        c
    };
    let catalog = ProviderCatalog::from_config(&config);
    let resolved = catalog
        .resolve_model("fast")
        .expect("Alias should resolve via catalog");
    let provider =
        catalog.build_provider(&resolved.provider_name, &resolved.model, resolved.streaming);
    assert!(
        provider.is_some(),
        "Alias 'fast' should resolve via catalog"
    );
    assert_eq!(provider.unwrap().provider_name(), "openai");
}

#[test]
fn test_resolve_provider_unconfigured_provider_returns_error() {
    let mut config = Config::default();
    config.model.default = "openai:gpt-5.5".to_string();

    let catalog = ProviderCatalog::from_config(&config);
    let result = catalog.resolve_model("openai:gpt-5.5");
    assert!(matches!(
        result,
        Err(crate::provider_catalog::ModelResolveError::ProviderNotConfigured { .. })
    ));
}

#[test]
fn test_resolve_provider_missing_api_key_returns_none() {
    let mut config = Config::default();
    config.model.default = "openai:gpt-5.5".to_string();
    config.providers.insert(
        "openai".to_string(),
        crate::config::ProviderConfig {
            r#type: "openai".to_string(),
            api_key: None,
            env_key: None,
            ..Default::default()
        },
    );

    let catalog = ProviderCatalog::from_config(&config);
    let resolved = catalog.resolve_model("openai:gpt-5.5").unwrap();
    let provider =
        catalog.build_provider(&resolved.provider_name, &resolved.model, resolved.streaming);
    assert!(
        provider.is_none(),
        "Should return None when API key is missing"
    );
}

#[test]
fn test_resolve_provider_local_with_base_url() {
    let mut config = Config::default();
    config.model.default = "local:llama-3".to_string();
    config.providers.insert(
        "local".to_string(),
        crate::config::ProviderConfig {
            r#type: "local".to_string(),
            base_url: Some("http://localhost:11434".to_string()),
            api_key: Some("sk-local".to_string()),
            ..Default::default()
        },
    );

    let catalog = ProviderCatalog::from_config(&config);
    let resolved = catalog.resolve_model("local:llama-3").unwrap();
    let provider =
        catalog.build_provider(&resolved.provider_name, &resolved.model, resolved.streaming);
    assert!(provider.is_some());
    assert_eq!(provider.unwrap().provider_name(), "local");
}

#[test]
fn test_resolve_provider_anthropic_alias() {
    let mut config = Config::default();
    config.model.default = "claude".to_string();
    config.providers.insert(
        "anthropic".to_string(),
        crate::config::ProviderConfig {
            r#type: "anthropic".to_string(),
            api_key: Some("sk-ant-test03".to_string()),
            ..Default::default()
        },
    );
    config.model.aliases.insert(
        "claude".to_string(),
        "anthropic:claude-sonnet-4-5".to_string(),
    );

    let catalog = ProviderCatalog::from_config(&config);
    let resolved = catalog
        .resolve_model("claude")
        .expect("Alias 'claude' should resolve to anthropic");
    assert_eq!(resolved.provider_name, "anthropic");
    assert_eq!(resolved.model, "claude-sonnet-4-5");
}

#[test]
fn test_event_bus_closure_listener() {
    use chatbot_runtime::event::{Event, EventBus, EventType};
    use std::sync::atomic::AtomicUsize;

    let counter = std::sync::Arc::new(AtomicUsize::new(0));
    let bus = EventBus::new();
    let c = counter.clone();
    bus.on_event(move |_event| {
        c.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    let event = Event {
        event_type: EventType::SessionStart,
        provider_id: None,
        session_id: Some("test".to_string()),
        data: serde_json::json!({}),
        timestamp: chrono::Utc::now(),
    };
    bus.publish(event);
    assert_eq!(counter.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[test]
fn test_runtime_executor_creation() {
    use chatbot_runtime::RuntimeExecutor;
    let executor = RuntimeExecutor::new();
    let _bus = executor.event_bus();
    let _manager = executor.session_manager();
}

#[test]
fn test_runtime_executor_accepts_session_id() {
    use chatbot_runtime::RuntimeExecutor;
    let mut executor = RuntimeExecutor::new();

    // Verify the executor can be called with a custom session_id
    // (will fail at provider stage, but proves the API accepts it)
    let rt = tokio::runtime::Runtime::new().unwrap();
    let result = rt.block_on(async {
        executor
            .run(
                vec![],
                "test-model".to_string(),
                Some("custom-session-42".to_string()),
            )
            .await
    });
    // Should fail because no provider is set, but session_id should be accepted
    assert!(result.is_err());
}

#[test]
fn test_provider_catalog_build_provider_public() {
    let config = Config::default();
    let catalog = ProviderCatalog::from_config(&config);

    // Verify resolve_api_key is accessible within the crate.
    let _ = ProviderCatalog::resolve_api_key("test", &crate::config::ProviderConfig::default());

    // Verify build_provider is accessible as an instance method
    let _ = catalog.build_provider("openai", "gpt-5.5", false);
}
#[test]
fn status_resume_retains_recent_dialogue_and_skill_metadata() {
    use chatbot_provider_api::adapter::{Message, MessageRole};
    let message = |role, content: &str| Message {
        role,
        content: content.to_owned(),
        name: None,
        tool_calls: None,
        tool_result: None,
    };
    let mut messages = vec![
        message(MessageRole::User, "old request"),
        message(MessageRole::Assistant, "old answer"),
        message(MessageRole::System, "skill selection"),
        message(MessageRole::User, "check status"),
        message(MessageRole::Tool, "long tool output"),
        message(MessageRole::Assistant, "task on hold"),
    ];
    super::retain_recent_dialogue(&mut messages);
    let contents: Vec<_> = messages.iter().map(|item| item.content.as_str()).collect();
    assert_eq!(
        contents,
        ["skill selection", "check status", "task on hold"]
    );
}
