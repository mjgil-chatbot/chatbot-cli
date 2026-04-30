use chatbot_cli::acp::{
    acp_notification_for_event, acp_notifications_for_event, resolve_resume_session_id,
    split_reasoning_tags, AcpTextPart,
};
use chatbot_core::transcript::{TranscriptEvent, UsageSummary};
use serde_json::json;

#[test]
fn resolve_resume_session_id_accepts_camel_snake_and_resume_handles() {
    assert_eq!(
        resolve_resume_session_id(Some(&json!({"sessionId":"abc"}))),
        Some("abc".to_string())
    );
    assert_eq!(
        resolve_resume_session_id(Some(&json!({"session_id":"def"}))),
        Some("def".to_string())
    );
    assert_eq!(
        resolve_resume_session_id(Some(&json!({"resumeHandle":"acp:ghi"}))),
        Some("acp:ghi".to_string())
    );
}

#[test]
fn acp_notification_maps_tool_use() {
    let event = TranscriptEvent::ToolUse {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        tool_name: "ReadFile".to_string(),
        tool_call_id: "call-1".to_string(),
        arguments: json!({"path":"README.md"}),
    };

    let (method, params) = acp_notification_for_event(&event).expect("tool_use should map");
    assert_eq!(method, "tool_call_started");
    assert_eq!(params["id"], "call-1");
    assert_eq!(params["name"], "ReadFile");
    assert_eq!(params["status"], "started");
}

#[test]
fn acp_notification_maps_final_result_to_text_delta_and_completion() {
    let event = TranscriptEvent::FinalResult {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        summary: "done".to_string(),
        tool_count: 1,
        total_usage: UsageSummary {
            input_tokens: 1,
            output_tokens: 2,
            total_tokens: 3,
            tool_calls: 1,
        },
    };

    let notifications = acp_notifications_for_event(&event);
    assert_eq!(notifications[0].0, "text_delta");
    assert_eq!(notifications[0].1["text"], "done");
    assert!(notifications.iter().any(|(method, params)| {
        *method == "completion" && params["finishReason"] == "stop" && params["done"] == true
    }));
}

#[test]
fn reasoning_tags_are_not_sent_as_visible_text() {
    let parts = split_reasoning_tags("<think>chain</think>answer");
    assert_eq!(
        parts,
        vec![
            AcpTextPart::Reasoning("chain".to_string()),
            AcpTextPart::Text("answer".to_string())
        ]
    );

    let event = TranscriptEvent::FinalResult {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        summary: "<think>chain</think>answer".to_string(),
        tool_count: 0,
        total_usage: UsageSummary {
            input_tokens: 1,
            output_tokens: 1,
            total_tokens: 2,
            tool_calls: 0,
        },
    };
    let notifications = acp_notifications_for_event(&event);
    assert_eq!(notifications[0].0, "reasoning_delta");
    assert_eq!(notifications[0].1["text"], "chain");
    assert_eq!(notifications[1].0, "text_delta");
    assert_eq!(notifications[1].1["text"], "answer");
    let completion = notifications
        .iter()
        .find(|(method, _)| *method == "completion")
        .unwrap();
    assert_eq!(completion.1["summary"], "answer");
}

#[test]
fn approval_lifecycle_events_are_exposed() {
    let request = TranscriptEvent::ApprovalRequired {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        tool_name: "Shell".to_string(),
        risk_class: "high".to_string(),
        arguments: json!({"command":"rm -rf target"}),
    };
    let (method, params) = acp_notification_for_event(&request).unwrap();
    assert_eq!(method, "approval_requested");
    assert_eq!(params["toolName"], "Shell");
    assert_eq!(params["status"], "pending");

    let denied = TranscriptEvent::Approval {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        tool_name: "Shell".to_string(),
        approved: false,
        reason: Some("denied by user".to_string()),
    };
    let (method, params) = acp_notification_for_event(&denied).unwrap();
    assert_eq!(method, "approval_denied");
    assert_eq!(params["approved"], false);
    assert_eq!(params["reason"], "denied by user");
}

#[test]
fn acp_notifications_strip_terminal_escapes_from_previews_and_messages() {
    let tool_result = TranscriptEvent::ToolResult {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        tool_call_id: "call-1".to_string(),
        success: true,
        output: "\x1b[32mok\x1b[0m \x1b]0;spoof\x07done".to_string(),
    };
    let (_, params) = acp_notification_for_event(&tool_result).unwrap();
    assert_eq!(params["output"], "ok done");

    let message = TranscriptEvent::Message {
        timestamp: "2024-01-01T00:00:00Z".to_string(),
        role: "assistant".to_string(),
        content: "\x1b[1mhello\x1b[0m".to_string(),
    };
    let (_, params) = acp_notification_for_event(&message).unwrap();
    assert_eq!(params["text"], "hello");
}

#[test]
fn acp_usage_value_uses_new_cached_and_thought_field_names() {
    use chatbot_cli::acp::acp_usage_value;
    use chatbot_provider_api::Usage;

    let usage = Usage {
        input_tokens: 100,
        output_tokens: 40,
        cached_tokens: Some(25),
        total_tokens: Some(140),
    };
    let value = acp_usage_value(&usage);
    assert_eq!(value["inputTokens"], 100);
    assert_eq!(value["outputTokens"], 40);
    assert_eq!(value["cachedReadTokens"], 25);
    assert_eq!(value["totalTokens"], 140);
    assert!(value.get("cacheReadTokens").is_none());
    assert!(value.get("cached_tokens").is_none());
}

#[test]
fn acp_usage_object_omits_usage_when_input_or_output_missing() {
    use chatbot_cli::acp::acp_usage_object;

    assert!(acp_usage_object(None, Some(10), None, None, None, None).is_none());
    assert!(acp_usage_object(Some(10), None, None, None, None, None).is_none());

    let value = acp_usage_object(Some(10), Some(20), Some(5), Some(3), Some(7), Some(30))
        .expect("usage should be present when input and output exist");
    assert_eq!(value["inputTokens"], 10);
    assert_eq!(value["outputTokens"], 20);
    assert_eq!(value["cachedReadTokens"], 5);
    assert_eq!(value["cachedWriteTokens"], 3);
    assert_eq!(value["thoughtTokens"], 7);
    assert_eq!(value["totalTokens"], 30);
    assert!(value.get("cacheReadTokens").is_none());
    assert!(value.get("cacheWriteTokens").is_none());
    assert!(value.get("reasoningTokens").is_none());
}
