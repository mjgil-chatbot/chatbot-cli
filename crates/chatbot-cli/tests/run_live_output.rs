use chatbot_cli::run::stream_json_event_from_runtime_event;
use chatbot_core::TranscriptEvent;
use chatbot_runtime::event::{Event, EventType};
use chrono::Utc;
use std::path::Path;

#[test]
fn stream_json_event_from_runtime_event_passes_through_tool_use() {
    let event = Event {
        event_type: EventType::ToolInvocation,
        provider_id: Some("minimax".to_string()),
        session_id: Some("sess-1".to_string()),
        data: serde_json::json!({
            "type": "tool_use",
            "timestamp": "2024-01-01T00:00:00Z",
            "tool_name": "ReadFile",
            "tool_call_id": "call_123",
            "arguments": {"path": "/tmp/demo.txt"}
        }),
        timestamp: Utc::now(),
    };

    let translated =
        stream_json_event_from_runtime_event(&event, "fallback-session", Path::new("/tmp"))
            .expect("tool_use event should translate");

    match translated {
        TranscriptEvent::ToolUse {
            tool_name,
            tool_call_id,
            arguments,
            ..
        } => {
            assert_eq!(tool_name, "ReadFile");
            assert_eq!(tool_call_id, "call_123");
            assert_eq!(arguments["path"], "/tmp/demo.txt");
        }
        other => panic!("expected tool_use event, got {other:?}"),
    }
}

#[test]
fn stream_json_event_from_runtime_event_builds_session_boundary_events() {
    let start = Event {
        event_type: EventType::SessionStart,
        provider_id: Some("minimax".to_string()),
        session_id: Some("sess-2".to_string()),
        data: serde_json::json!({"model": "MiniMax-M2.7"}),
        timestamp: Utc::now(),
    };
    let end = Event {
        event_type: EventType::SessionEnd,
        provider_id: Some("minimax".to_string()),
        session_id: Some("sess-2".to_string()),
        data: serde_json::json!({"status": "completed"}),
        timestamp: Utc::now(),
    };

    let start_event =
        stream_json_event_from_runtime_event(&start, "fallback-session", Path::new("/workspace"))
            .expect("session_start should translate");
    let end_event =
        stream_json_event_from_runtime_event(&end, "fallback-session", Path::new("/workspace"))
            .expect("session_end should translate");

    match start_event {
        TranscriptEvent::SessionStart {
            session_id,
            working_directory,
            ..
        } => {
            assert_eq!(session_id, "sess-2");
            assert_eq!(working_directory, std::path::PathBuf::from("/workspace"));
        }
        other => panic!("expected session_start event, got {other:?}"),
    }

    match end_event {
        TranscriptEvent::SessionEnd {
            session_id, reason, ..
        } => {
            assert_eq!(session_id, "sess-2");
            assert_eq!(reason, "completed");
        }
        other => panic!("expected session_end event, got {other:?}"),
    }
}
