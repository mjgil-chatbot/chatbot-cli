use chatbot_core::transcript::TranscriptEvent as CoreEvent;
use chatbot_provider_api::Usage;
use chatbot_safety::secret_scanner::strip_terminal_escapes;
use serde_json::{json, Map, Value};

#[derive(Debug, Clone)]
pub struct AcpEventContext {
    pub session_id: String,
    pub run_id: String,
    pub turn_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcpTextPart {
    Text(String),
    Reasoning(String),
}

#[doc(hidden)]
pub fn acp_notification_for_event(event: &CoreEvent) -> Option<(&'static str, Value)> {
    acp_notifications_for_event(event).into_iter().next()
}

#[doc(hidden)]
pub fn acp_notifications_for_event(event: &CoreEvent) -> Vec<(&'static str, Value)> {
    match event {
        CoreEvent::Message { role, content, .. } if role == "assistant" => {
            text_notifications_from_content(content)
        }
        CoreEvent::ToolUse {
            tool_call_id,
            tool_name,
            arguments,
            ..
        } => vec![(
            "tool_call_started",
            json!({
                "id": tool_call_id,
                "name": tool_name,
                "input": arguments,
                "status": "started",
            }),
        )],
        CoreEvent::ToolResult {
            tool_call_id,
            success,
            output,
            ..
        } => {
            let safe_output = strip_terminal_escapes(output);
            vec![(
                "tool_call_finished",
                if *success {
                    json!({
                        "id": tool_call_id,
                        "status": "completed",
                        "output": safe_output,
                    })
                } else {
                    json!({
                        "id": tool_call_id,
                        "status": "failed",
                        "error": safe_output,
                    })
                },
            )]
        }
        CoreEvent::ApprovalRequired {
            timestamp,
            tool_name,
            risk_class,
            arguments,
        } => vec![(
            "approval_requested",
            json!({
                "approvalId": approval_id(timestamp, tool_name),
                "toolName": tool_name,
                "riskClass": risk_class,
                "arguments": arguments,
                "status": "pending",
            }),
        )],
        CoreEvent::Approval {
            timestamp,
            tool_name,
            approved,
            reason,
        } => vec![(
            if *approved {
                "approval_granted"
            } else {
                "approval_denied"
            },
            json!({
                "approvalId": approval_id(timestamp, tool_name),
                "toolName": tool_name,
                "approved": approved,
                "reason": reason,
                "status": if *approved { "approved" } else { "denied" },
            }),
        )],
        CoreEvent::Usage {
            input_tokens,
            output_tokens,
            total_tokens,
            ..
        } => acp_usage_object(
            Some(*input_tokens),
            Some(*output_tokens),
            None,
            None,
            None,
            Some(*total_tokens),
        )
        .map(|usage| vec![("usage", usage)])
        .unwrap_or_default(),
        CoreEvent::Checkpoint {
            checkpoint_id,
            description,
            files_changed,
            ..
        } => vec![(
            "checkpoint",
            json!({
                "checkpointId": checkpoint_id,
                "description": description,
                "filesChanged": files_changed,
            }),
        )],
        CoreEvent::FinalResult {
            summary,
            tool_count,
            total_usage,
            ..
        } => {
            let mut notifications = text_notifications_from_content(summary);
            let visible_summary = strip_terminal_escapes(&visible_text_without_reasoning(summary));
            let mut completion = json!({
                "finishReason": "stop",
                "done": true,
                "summary": visible_summary.trim(),
                "toolCount": tool_count,
            });
            if let Some(mut usage) = acp_usage_object(
                Some(total_usage.input_tokens),
                Some(total_usage.output_tokens),
                None,
                None,
                None,
                Some(total_usage.total_tokens),
            ) {
                merge_object_fields(&mut usage, json!({ "toolCalls": total_usage.tool_calls }));
                merge_object_fields(&mut completion, json!({ "usage": usage }));
            }
            notifications.push(("completion", completion));
            notifications
        }
        CoreEvent::Error {
            error_type,
            message,
            recoverable,
            ..
        } => {
            let safe_message = strip_terminal_escapes(message);
            vec![
                (
                    "log",
                    json!({
                        "level": "error",
                        "message": format!("{error_type}: {safe_message}"),
                        "recoverable": recoverable,
                    }),
                ),
                (
                    "completion",
                    json!({
                        "finishReason": "error",
                        "done": true,
                        "error": {
                            "type": error_type,
                            "message": safe_message,
                            "recoverable": recoverable,
                        }
                    }),
                ),
            ]
        }
        CoreEvent::SessionStart { session_id, .. } => vec![(
            "session_updated",
            json!({"sessionId": session_id, "status": "started"}),
        )],
        CoreEvent::SessionEnd {
            session_id, reason, ..
        } => vec![(
            "session_updated",
            json!({"sessionId": session_id, "status": "ended", "reason": reason}),
        )],
        CoreEvent::ShellCommand {
            command,
            cwd,
            exit_code,
            ..
        } => vec![(
            "shell_command",
            json!({
                "command": strip_terminal_escapes(command),
                "cwd": cwd,
                "exitCode": exit_code,
            }),
        )],
        _ => Vec::new(),
    }
}

pub fn split_reasoning_tags(input: &str) -> Vec<AcpTextPart> {
    let lower = input.to_lowercase();
    let mut cursor = 0;
    let mut parts = Vec::new();

    while let Some(start_rel) = lower[cursor..].find("<think>") {
        let start = cursor + start_rel;
        if start > cursor {
            parts.push(AcpTextPart::Text(input[cursor..start].to_string()));
        }
        let content_start = start + "<think>".len();
        if let Some(end_rel) = lower[content_start..].find("</think>") {
            let end = content_start + end_rel;
            parts.push(AcpTextPart::Reasoning(
                input[content_start..end].to_string(),
            ));
            cursor = end + "</think>".len();
        } else {
            parts.push(AcpTextPart::Reasoning(input[content_start..].to_string()));
            cursor = input.len();
            break;
        }
    }

    if cursor < input.len() {
        parts.push(AcpTextPart::Text(input[cursor..].to_string()));
    }

    parts
}

pub(crate) fn visible_text_without_reasoning(input: &str) -> String {
    split_reasoning_tags(input)
        .into_iter()
        .filter_map(|part| match part {
            AcpTextPart::Text(text) => Some(text),
            AcpTextPart::Reasoning(_) => None,
        })
        .collect::<Vec<_>>()
        .join("")
}

pub(crate) fn text_notifications_from_content(content: &str) -> Vec<(&'static str, Value)> {
    split_reasoning_tags(content)
        .into_iter()
        .filter_map(|part| match part {
            AcpTextPart::Text(text) => {
                let clean = strip_terminal_escapes(&text);
                (!clean.trim().is_empty()).then(|| ("text_delta", json!({"text": clean})))
            }
            AcpTextPart::Reasoning(text) => {
                let clean = strip_terminal_escapes(&text);
                (!clean.trim().is_empty()).then(|| ("reasoning_delta", json!({"text": clean})))
            }
        })
        .collect()
}

/// Build an ACP usage object using `cachedReadTokens`, `cachedWriteTokens`, and
/// `thoughtTokens`. Returns `None` when either `input_tokens` or `output_tokens`
/// is missing so callers omit `usage` instead of emitting incomplete counts.
pub fn acp_usage_object(
    input_tokens: Option<usize>,
    output_tokens: Option<usize>,
    cached_read_tokens: Option<usize>,
    cached_write_tokens: Option<usize>,
    thought_tokens: Option<usize>,
    total_tokens: Option<usize>,
) -> Option<Value> {
    let (Some(input), Some(output)) = (input_tokens, output_tokens) else {
        return None;
    };
    let mut map = Map::new();
    map.insert("inputTokens".to_string(), json!(input));
    map.insert("outputTokens".to_string(), json!(output));
    if let Some(value) = cached_read_tokens {
        map.insert("cachedReadTokens".to_string(), json!(value));
    }
    if let Some(value) = cached_write_tokens {
        map.insert("cachedWriteTokens".to_string(), json!(value));
    }
    if let Some(value) = thought_tokens {
        map.insert("thoughtTokens".to_string(), json!(value));
    }
    if let Some(value) = total_tokens {
        map.insert("totalTokens".to_string(), json!(value));
    }
    Some(Value::Object(map))
}

/// Convert provider `Usage` to the camelCase ACP usage object.
pub fn acp_usage_value(usage: &Usage) -> Value {
    acp_usage_object(
        Some(usage.input_tokens),
        Some(usage.output_tokens),
        usage.cached_tokens,
        None,
        None,
        usage.total_tokens,
    )
    .expect("Usage always carries input_tokens and output_tokens")
}

pub(crate) fn with_context(mut params: Value, context: &AcpEventContext) -> Value {
    merge_object_fields(
        &mut params,
        json!({
            "sessionId": context.session_id.clone(),
            "runId": context.run_id.clone(),
            "turn": context.turn_index,
        }),
    );
    params
}

pub(crate) fn merge_object_fields(target: &mut Value, additions: Value) {
    let Value::Object(target_object) = target else {
        return;
    };
    let Value::Object(additions_object) = additions else {
        return;
    };
    for (key, value) in additions_object {
        target_object.insert(key, value);
    }
}

fn approval_id(timestamp: &str, tool_name: &str) -> String {
    let safe_tool = tool_name
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect::<String>();
    format!("approval-{safe_tool}-{timestamp}")
}
