use super::PreparedSession;
use anyhow::{Context, Result};
use chatbot_core::transcript::TranscriptEvent as CoreEvent;
use chatbot_runtime::event::{Event, EventType};
use chatbot_state::{TranscriptEvent as StoredTranscriptEvent, TranscriptStore};
use chrono::Utc;
use std::path::{Path, PathBuf};

pub(super) fn open_transcript_store(path: &Path) -> Result<TranscriptStore> {
    let store = TranscriptStore::new(path.to_path_buf()).context("create transcript store")?;
    store.open().context("open transcript store")?;
    Ok(store)
}

pub(super) fn append_session_start_if_needed(
    store: &TranscriptStore,
    prepared: &PreparedSession,
) -> Result<()> {
    let has_existing_events = prepared
        .transcript_path
        .metadata()
        .map(|metadata| metadata.len() > 0)
        .unwrap_or(false);
    if has_existing_events {
        return Ok(());
    }

    store
        .append(&StoredTranscriptEvent::SessionStart {
            timestamp: Utc::now().to_rfc3339(),
            session_id: prepared.session_id.clone(),
            working_directory: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        })
        .context("append session start")
}

pub(super) fn append_core_events(store: &TranscriptStore, events: &[CoreEvent]) -> Result<()> {
    for event in events {
        store
            .append(&stored_event_from_core(event)?)
            .context("append transcript event")?;
    }
    Ok(())
}

#[doc(hidden)]
pub fn stream_json_event_from_runtime_event(
    event: &Event,
    fallback_session_id: &str,
    working_directory: &Path,
) -> Option<CoreEvent> {
    if let Some(kind) = event.data.get("type").and_then(|value| value.as_str()) {
        return match kind {
            "message" | "model_request" | "tool_use" | "tool_result" | "approval" | "usage"
            | "checkpoint" | "error" | "final_result" | "session_start" | "session_end"
            | "shell_command" | "approval_required" => {
                serde_json::from_value(event.data.clone()).ok()
            }
            _ => None,
        };
    }

    match event.event_type {
        EventType::SessionStart => Some(CoreEvent::SessionStart {
            timestamp: event.timestamp.to_rfc3339(),
            session_id: event
                .session_id
                .clone()
                .unwrap_or_else(|| fallback_session_id.to_string()),
            working_directory: working_directory.to_path_buf(),
        }),
        EventType::SessionEnd => Some(CoreEvent::SessionEnd {
            timestamp: event.timestamp.to_rfc3339(),
            session_id: event
                .session_id
                .clone()
                .unwrap_or_else(|| fallback_session_id.to_string()),
            reason: event
                .data
                .get("status")
                .and_then(|value| value.as_str())
                .unwrap_or("completed")
                .to_string(),
        }),
        _ => None,
    }
}

fn stored_event_from_core(event: &CoreEvent) -> Result<StoredTranscriptEvent> {
    serde_json::from_value(serde_json::to_value(event).context("serialize transcript event")?)
        .context("convert transcript event")
}
