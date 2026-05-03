use chatbot_core::{TranscriptEmitter, TranscriptEvent};
use std::sync::{Arc, Mutex};

#[test]
fn transcript_emitter_listener_receives_live_events() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = seen.clone();
    let listener = Arc::new(move |event: &TranscriptEvent| {
        seen_clone
            .lock()
            .unwrap()
            .push(serde_json::to_string(event).unwrap());
    });
    let mut emitter = TranscriptEmitter::with_listener(listener);

    emitter.emit(TranscriptEvent::tool_use(
        "ReadFile",
        "call_123",
        serde_json::json!({"path": "/tmp/demo.txt"}),
    ));

    let captured = seen.lock().unwrap();
    assert_eq!(captured.len(), 1);
    assert!(captured[0].contains("\"type\":\"tool_use\""));
    assert!(captured[0].contains("\"tool_call_id\":\"call_123\""));
}
