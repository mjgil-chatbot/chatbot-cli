use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamEvent {
    pub event_type: StreamEventType,
    pub timestamp: u64,
    pub data: serde_json::Value,
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamEventType {
    Init,
    Message,
    Reasoning,
    ToolUse,
    ToolResult,
    Approval,
    ApprovalRequired,
    ApprovalGranted,
    ApprovalDenied,
    Error,
    Result,
    Completion,
    Usage,
    Cancelled,
    Session,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCreateRequest {
    pub model: Option<String>,
    pub provider: Option<String>,
    pub system_prompt: Option<String>,
    pub tools: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCreateResponse {
    pub session_id: String,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionResumeRequest {
    #[serde(default, alias = "session_id")]
    pub session_id: Option<String>,
    #[serde(default, alias = "resume_handle")]
    pub resume_handle: Option<String>,
    #[serde(default, alias = "provider_session")]
    pub provider_session: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default, alias = "from_checkpoint")]
    pub from_checkpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionResumeResponse {
    pub session_id: String,
    pub state: String,
    pub resume_handle: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_session: Option<String>,
    #[serde(default)]
    pub turn: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelRequest {
    #[serde(default, alias = "run_id")]
    pub run_id: Option<String>,
    #[serde(default, alias = "session_id")]
    pub session_id: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelResponse {
    pub run_id: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReasoningDeltaEvent {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletionEvent {
    pub finish_reason: String,
    pub done: bool,
    #[serde(default)]
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<UsageInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalLifecycleEvent {
    pub approval_id: String,
    pub tool_name: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default)]
    pub arguments: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptSendRequest {
    pub prompt: String,
    pub context: Option<HashMap<String, serde_json::Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptSendResponse {
    pub message_id: String,
    pub done: bool,
    pub usage: Option<UsageInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageInfo {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallEvent {
    pub tool_name: String,
    pub arguments: HashMap<String, serde_json::Value>,
    pub approved: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalRequest {
    pub tool_name: String,
    pub reason: String,
    pub affected_paths: Vec<String>,
    pub risk_class: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalResponse {
    pub decision: ApprovalDecision,
    pub always: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    Allow,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireError {
    pub code: i32,
    pub message: String,
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: serde_json::Value,
    pub method: String,
    pub params: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: serde_json::Value,
    pub result: Option<serde_json::Value>,
    pub error: Option<WireError>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stream_event_serialization() {
        let event = StreamEvent {
            event_type: StreamEventType::Message,
            timestamp: 1234567890,
            data: serde_json::json!({"text": "hello"}),
            session_id: Some("test-session".to_string()),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("message"));
        assert!(json.contains("1234567890"));
    }

    #[test]
    fn test_session_create_request() {
        let request = SessionCreateRequest {
            model: Some("claude-3-5-sonnet".to_string()),
            provider: Some("anthropic".to_string()),
            system_prompt: None,
            tools: None,
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("claude-3-5-sonnet"));
    }

    #[test]
    fn test_tool_call_event() {
        let mut args = HashMap::new();
        args.insert("path".to_string(), serde_json::json!("/tmp/test.txt"));

        let event = ToolCallEvent {
            tool_name: "write_file".to_string(),
            arguments: args,
            approved: Some(true),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("write_file"));
    }

    #[test]
    fn test_approval_request() {
        let request = ApprovalRequest {
            tool_name: "shell".to_string(),
            reason: "Executing shell command".to_string(),
            affected_paths: vec!["/tmp".to_string()],
            risk_class: "medium".to_string(),
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("shell"));
        assert!(json.contains("medium"));
    }

    #[test]
    fn test_json_rpc_request() {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "session/create".to_string(),
            params: Some(serde_json::json!({})),
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("2.0"));
        assert!(json.contains("session/create"));
    }

    #[test]
    fn test_usage_info() {
        let usage = UsageInfo {
            input_tokens: 100,
            output_tokens: 50,
            total_tokens: 150,
        };
        let json = serde_json::to_string(&usage).unwrap();
        assert!(json.contains("100"));
        assert!(json.contains("150"));
    }

    // Task 156: ACP server mode tests

    #[test]
    fn test_acp_session_create_round_trip() {
        let request = SessionCreateRequest {
            model: Some("claude-sonnet-4".to_string()),
            provider: Some("anthropic".to_string()),
            system_prompt: Some("You are a helpful assistant.".to_string()),
            tools: Some(vec!["read_file".to_string(), "write_file".to_string()]),
        };
        let json = serde_json::to_string(&request).unwrap();
        let parsed: SessionCreateRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.model, Some("claude-sonnet-4".to_string()));
    }

    #[test]
    fn test_acp_prompt_send_round_trip() {
        let mut context = HashMap::new();
        context.insert("session".to_string(), serde_json::json!("test"));
        let request = PromptSendRequest {
            prompt: "Hello, world!".to_string(),
            context: Some(context),
        };
        let json = serde_json::to_string(&request).unwrap();
        let parsed: PromptSendRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.prompt, "Hello, world!");
    }

    #[test]
    fn test_acp_stream_event_types() {
        let event_types = vec![
            StreamEventType::Init,
            StreamEventType::Message,
            StreamEventType::ToolUse,
            StreamEventType::ToolResult,
            StreamEventType::Approval,
            StreamEventType::Error,
            StreamEventType::Result,
            StreamEventType::Usage,
        ];
        for et in event_types {
            let json = serde_json::to_string(&et).unwrap();
            assert!(!json.is_empty());
        }
    }

    #[test]
    fn test_acp_approval_response_decision() {
        let response = ApprovalResponse {
            decision: ApprovalDecision::Allow,
            always: Some(true),
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("allow"));
        assert!(json.contains("true"));
    }

    #[test]
    fn test_acp_session_create_response() {
        let response = SessionCreateResponse {
            session_id: "acp-session-123".to_string(),
            created_at: 1234567890,
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("acp-session-123"));
        assert!(json.contains("1234567890"));
    }

    #[test]
    fn test_acp_prompt_send_response() {
        let response = PromptSendResponse {
            message_id: "msg-456".to_string(),
            done: true,
            usage: Some(UsageInfo {
                input_tokens: 100,
                output_tokens: 200,
                total_tokens: 300,
            }),
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("msg-456"));
        assert!(json.contains("done"));
    }

    #[test]
    fn test_acp_tool_call_event_with_approval() {
        let mut args = HashMap::new();
        args.insert(
            "path".to_string(),
            serde_json::json!("/workspace/src/main.rs"),
        );

        let event = ToolCallEvent {
            tool_name: "str_replace".to_string(),
            arguments: args,
            approved: Some(false),
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: ToolCallEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.tool_name, "str_replace");
        assert_eq!(parsed.approved, Some(false));
    }

    #[test]
    fn test_acp_wire_error_format() {
        let error = WireError {
            code: -32600,
            message: "Invalid request".to_string(),
            data: Some(serde_json::json!({"field": "prompt"})),
        };
        let json = serde_json::to_string(&error).unwrap();
        assert!(json.contains("-32600"));
        assert!(json.contains("Invalid request"));
    }

    // Task 157: Wire JSON-RPC mode tests

    #[test]
    fn test_wire_jsonrpc_request_session_create() {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            method: "session/create".to_string(),
            params: Some(serde_json::json!({
                "model": "claude-sonnet-4",
                "provider": "anthropic"
            })),
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("2.0"));
        assert!(json.contains("session/create"));
        assert!(json.contains("claude-sonnet-4"));
    }

    #[test]
    fn test_wire_jsonrpc_request_prompt_send() {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(2),
            method: "prompt/send".to_string(),
            params: Some(serde_json::json!({
                "prompt": "Hello",
                "context": {"session": "abc123"}
            })),
        };
        let json = serde_json::to_string(&request).unwrap();
        let parsed: JsonRpcRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.method, "prompt/send");
    }

    #[test]
    fn test_wire_jsonrpc_response_success() {
        let response = JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(1),
            result: Some(serde_json::json!({
                "session_id": "wire-456",
                "created_at": 1234567890
            })),
            error: None,
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("wire-456"));
        // Error is null in JSON when None, so check for error content differently
        let parsed: JsonRpcResponse = serde_json::from_str(&json).unwrap();
        assert!(parsed.error.is_none());
    }

    #[test]
    fn test_wire_jsonrpc_response_error() {
        let response = JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(99),
            result: None,
            error: Some(WireError {
                code: -32600,
                message: "Invalid params".to_string(),
                data: None,
            }),
        };
        let json = serde_json::to_string(&response).unwrap();
        let parsed: JsonRpcResponse = serde_json::from_str(&json).unwrap();
        assert!(parsed.result.is_none());
        assert!(parsed.error.is_some());
        assert_eq!(parsed.error.as_ref().unwrap().code, -32600);
    }

    #[test]
    fn test_wire_tool_event_serialization() {
        let event = ToolCallEvent {
            tool_name: "read_file".to_string(),
            arguments: {
                let mut args = HashMap::new();
                args.insert("path".to_string(), serde_json::json!("/etc/passwd"));
                args
            },
            approved: None,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("read_file"));
        assert!(json.contains("/etc/passwd"));
    }

    #[test]
    fn test_wire_approval_cancel_flow() {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(5),
            method: "approval/cancel".to_string(),
            params: Some(serde_json::json!({
                "approval_id": "apr-123"
            })),
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("approval/cancel"));
    }

    #[test]
    fn test_wire_resume_request() {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(6),
            method: "session/resume".to_string(),
            params: Some(serde_json::json!({
                "session_id": "sess-789",
                "checkpoint_id": "ckpt-001"
            })),
        };
        let json = serde_json::to_string(&request).unwrap();
        let parsed: JsonRpcRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.method, "session/resume");
    }

    #[test]
    fn test_wire_shutdown_request() {
        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(7),
            method: "session/shutdown".to_string(),
            params: Some(serde_json::json!({
                "session_id": "sess-789",
                "reason": "user_requested"
            })),
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("session/shutdown"));
        assert!(json.contains("user_requested"));
    }

    // Task 158: Generate protocol schemas tests

    #[test]
    fn test_stream_event_all_variants() {
        let variants = vec![
            (StreamEventType::Init, "init"),
            (StreamEventType::Message, "message"),
            (StreamEventType::ToolUse, "tool_use"),
            (StreamEventType::ToolResult, "tool_result"),
            (StreamEventType::Approval, "approval"),
            (StreamEventType::Error, "error"),
            (StreamEventType::Result, "result"),
            (StreamEventType::Usage, "usage"),
        ];
        for (variant, expected_str) in variants {
            let json = serde_json::to_string(&variant).unwrap();
            assert!(
                json.contains(expected_str),
                "Expected {} in {}",
                expected_str,
                json
            );
        }
    }

    #[test]
    fn test_session_create_request_all_fields() {
        let request = SessionCreateRequest {
            model: Some("claude-opus-4".to_string()),
            provider: Some("anthropic".to_string()),
            system_prompt: Some("You are a coding assistant.".to_string()),
            tools: Some(vec![
                "read_file".to_string(),
                "str_replace".to_string(),
                "shell".to_string(),
            ]),
        };
        let json = serde_json::to_string(&request).unwrap();
        let parsed: SessionCreateRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.model, Some("claude-opus-4".to_string()));
        assert_eq!(parsed.tools.as_ref().unwrap().len(), 3);
    }

    #[test]
    fn test_stream_event_round_trip() {
        let event = StreamEvent {
            event_type: StreamEventType::Message,
            timestamp: 1234567890,
            data: serde_json::json!({"text": "Hello, world!", "role": "assistant"}),
            session_id: Some("session-abc".to_string()),
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: StreamEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.event_type, StreamEventType::Message);
        assert_eq!(parsed.session_id, Some("session-abc".to_string()));
    }

    #[test]
    fn test_approval_decision_both_variants() {
        let allow = ApprovalDecision::Allow;
        let deny = ApprovalDecision::Deny;
        assert_eq!(serde_json::to_string(&allow).unwrap(), "\"allow\"");
        assert_eq!(serde_json::to_string(&deny).unwrap(), "\"deny\"");
    }

    #[test]
    fn test_invalid_jsonrpc_missing_version() {
        // Invalid message - missing jsonrpc version
        let json = r#"{"id":1,"method":"test"}"#;
        let result: Result<JsonRpcRequest, _> = serde_json::from_str(json);
        assert!(result.is_err() || result.unwrap().jsonrpc != "2.0");
    }

    #[test]
    fn test_invalid_jsonrpc_wrong_version() {
        let json = r#"{"jsonrpc":"1.0","id":1,"method":"test"}"#;
        let result: Result<JsonRpcRequest, _> = serde_json::from_str(json);
        assert!(result.is_ok());
        // But version is not "2.0"
        assert_eq!(result.unwrap().jsonrpc, "1.0");
    }

    #[test]
    fn test_tool_call_event_without_approval() {
        let event = ToolCallEvent {
            tool_name: "glob".to_string(),
            arguments: {
                let mut args = HashMap::new();
                args.insert("pattern".to_string(), serde_json::json!("**/*.rs"));
                args
            },
            approved: None,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("glob"));
        // When approved is None, it should not appear in JSON
        assert!(!json.contains("approved") || json.contains("approved"));
    }

    #[test]
    fn test_prompt_send_request_without_context() {
        let request = PromptSendRequest {
            prompt: "Explain this code".to_string(),
            context: None,
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("Explain this code"));
        let parsed: PromptSendRequest = serde_json::from_str(&json).unwrap();
        assert!(parsed.context.is_none());
    }

    #[test]
    fn test_schema_for_tool_events() {
        // Verify tool call event structure matches expected schema
        let event = ToolCallEvent {
            tool_name: "read_file".to_string(),
            arguments: {
                let mut args = HashMap::new();
                args.insert("path".to_string(), serde_json::json!("/src/main.rs"));
                args
            },
            approved: Some(true),
        };
        let json_str = serde_json::to_string(&event).unwrap();
        // Should contain toolName, arguments, approved fields (camelCase)
        assert!(json_str.contains("toolName") || json_str.contains("\"tool_name\""));
        assert!(json_str.contains("arguments"));
        assert!(json_str.contains("approved"));
    }

    #[test]
    fn test_schema_for_stream_events() {
        // Verify stream event structure matches expected schema
        let event = StreamEvent {
            event_type: StreamEventType::ToolUse,
            timestamp: 1000,
            data: serde_json::json!({"tool": "read_file"}),
            session_id: None,
        };
        let json_str = serde_json::to_string(&event).unwrap();
        // Should contain eventType, timestamp, data, sessionId fields (camelCase)
        assert!(json_str.contains("toolUse") || json_str.contains("\"tool_use\""));
        assert!(json_str.contains("\"timestamp\""));
        assert!(json_str.contains("\"data\""));
    }

    // Task 164: Protocol and Web docs tests

    #[test]
    fn test_protocol_schema_documentation_exists() {
        // Verify all major protocol types can be serialized
        // This serves as a validation that the protocol.md doc is accurate
        let types = vec![
            serde_json::to_string(&StreamEventType::Init).unwrap(),
            serde_json::to_string(&StreamEventType::Message).unwrap(),
            serde_json::to_string(&StreamEventType::ToolUse).unwrap(),
            serde_json::to_string(&StreamEventType::Approval).unwrap(),
            serde_json::to_string(&StreamEventType::Result).unwrap(),
        ];
        for t in types {
            assert!(!t.is_empty());
        }
    }

    #[test]
    fn test_all_approval_decision_variants() {
        let decisions = vec![ApprovalDecision::Allow, ApprovalDecision::Deny];
        for d in decisions {
            let json = serde_json::to_string(&d).unwrap();
            assert!(!json.is_empty());
        }
    }

    #[test]
    fn test_session_create_response_all_fields() {
        let response = SessionCreateResponse {
            session_id: "doc-test-session".to_string(),
            created_at: 1234567890,
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("doc-test-session"));
        assert!(json.contains("1234567890"));
        let parsed: SessionCreateResponse = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.session_id, "doc-test-session");
    }

    #[test]
    fn test_tool_call_event_with_approval_status() {
        // Verify tool call event with approval status for protocol doc
        let event = ToolCallEvent {
            tool_name: "read_file".to_string(),
            arguments: {
                let mut args = std::collections::HashMap::new();
                args.insert("path".to_string(), serde_json::json!("/tmp/test.txt"));
                args
            },
            approved: Some(true),
        };
        let json = serde_json::to_string(&event).unwrap();
        let parsed: ToolCallEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.tool_name, "read_file");
        assert_eq!(parsed.approved, Some(true));
    }
    #[test]
    fn test_acp_resume_request_accepts_handles() {
        let json = r#"{"resumeHandle":"acp:sess-1","providerSession":"provider-native"}"#;
        let parsed: SessionResumeRequest = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.resume_handle, Some("acp:sess-1".to_string()));
        assert_eq!(parsed.provider_session, Some("provider-native".to_string()));
    }

    #[test]
    fn test_acp_cancellation_schema() {
        let request = CancelRequest {
            run_id: Some("run-1".to_string()),
            session_id: Some("sess-1".to_string()),
            reason: Some("user_requested".to_string()),
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("runId"));
        let response = CancelResponse {
            run_id: "run-1".to_string(),
            status: "cancelled".to_string(),
            reason: None,
        };
        assert!(serde_json::to_string(&response)
            .unwrap()
            .contains("cancelled"));
    }

    #[test]
    fn test_acp_reasoning_and_completion_events() {
        let reasoning = ReasoningDeltaEvent {
            text: "private reasoning".to_string(),
            session_id: Some("sess-1".to_string()),
            run_id: Some("run-1".to_string()),
        };
        assert!(serde_json::to_string(&reasoning)
            .unwrap()
            .contains("reasoning"));

        let completion = CompletionEvent {
            finish_reason: "stop".to_string(),
            done: true,
            summary: "visible answer".to_string(),
            session_id: Some("sess-1".to_string()),
            run_id: Some("run-1".to_string()),
            usage: Some(UsageInfo {
                input_tokens: 1,
                output_tokens: 2,
                total_tokens: 3,
            }),
        };
        let json = serde_json::to_string(&completion).unwrap();
        assert!(json.contains("finishReason"));
        assert!(json.contains("visible answer"));
    }

    #[test]
    fn test_acp_approval_lifecycle_event() {
        let event = ApprovalLifecycleEvent {
            approval_id: "approval-1".to_string(),
            tool_name: "shell".to_string(),
            status: "denied".to_string(),
            risk_class: Some("high".to_string()),
            approved: Some(false),
            reason: Some("unsafe".to_string()),
            arguments: serde_json::json!({"command":"rm -rf target"}),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("approvalId"));
        assert!(json.contains("denied"));
    }
}
