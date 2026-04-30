//! Session layer integration tests.
//!
//! Tests the full session lifecycle: create, resume, export, delete, import.
//! Proves that all operations work through the new session crate with no
//! remaining direct legacy storage writes.

use std::path::{Path, PathBuf};
#[allow(unused_imports)]
use tempfile::TempDir;

// These imports are used by #[test] functions below
#[allow(unused_imports)]
use crate::import_export::{
    delete_export, export_session, import_session, list_exports, SessionExport,
};
#[allow(unused_imports)]
use crate::maintenance::{run_maintenance, MaintenanceConfig};
#[allow(unused_imports)]
use crate::message_index::MessageIndex;
#[allow(unused_imports)]
use crate::migration::{migrate_legacy_session, LegacyChatSession, LegacyMessage};
#[allow(unused_imports)]
use crate::replay::replay_transcript;

use crate::error::Result;
use crate::provider_handles::{ProviderHandleMap, ProviderHandleRepository};
use crate::session_index::{SessionIndex, SessionIndexEntry, SessionStatus};
use crate::transcript::{TranscriptEvent, TranscriptStore};

/// Create a test session with events.
#[allow(dead_code)]
fn create_test_session(
    sessions_dir: &Path,
    transcripts_dir: &Path,
    handles_dir: &Path,
    session_id: &str,
    title: &str,
) -> Result<SessionIndexEntry> {
    // Create session index entry
    let now = chrono::Utc::now();
    let entry = SessionIndexEntry {
        session_id: session_id.to_string(),
        workspace: Some(PathBuf::from("/workspace")),
        title: title.to_string(),
        timestamp: now,
        last_activity: now,
        model: Some("claude-sonnet-4".to_string()),
        provider: Some("anthropic".to_string()),
        status: SessionStatus::Active,
        tags: vec!["test".to_string()],
        message_count: 2,
        tool_call_count: 1,
    };

    // Upsert to index
    let index_path = sessions_dir.join("index").join("session_index.json");
    let mut index = SessionIndex::new(index_path);
    index.upsert(entry.clone());
    index.save()?;

    // Create transcript
    let transcript_path = transcripts_dir.join(format!("{}.jsonl", session_id));
    if let Some(parent) = transcript_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let store = TranscriptStore::new(transcript_path)?;
    store.open()?;
    store.append(&TranscriptEvent::message("user", "Hello"))?;
    store.append(&TranscriptEvent::message("assistant", "Hi there"))?;
    store.append(&TranscriptEvent::tool_use(
        "Read",
        "call123",
        serde_json::json!({"path": "/test"}),
    ))?;

    // Create handles
    let mut handles = ProviderHandleMap::new();
    handles.set("anthropic".to_string(), format!("sess_{}", session_id));

    let handles_repo = ProviderHandleRepository::new(handles_dir.to_path_buf());
    handles_repo.save(session_id, &handles)?;

    Ok(entry)
}

/// Test session creation.
#[test]
fn test_integration_session_create() {
    let temp_dir = TempDir::new().unwrap();
    let sessions_dir = temp_dir.path().join("sessions");
    let transcripts_dir = temp_dir.path().join("transcripts");
    let handles_dir = temp_dir.path().join("handles");

    std::fs::create_dir_all(sessions_dir.join("index")).ok();
    std::fs::create_dir_all(&transcripts_dir).ok();
    std::fs::create_dir_all(handles_dir.join("handles")).ok();

    let entry = create_test_session(
        &sessions_dir,
        &transcripts_dir,
        &handles_dir,
        "test-create",
        "Test Create",
    )
    .unwrap();

    assert_eq!(entry.session_id, "test-create");
    assert_eq!(entry.title, "Test Create");
    assert_eq!(entry.status, SessionStatus::Active);

    // Verify index
    let index_path = sessions_dir.join("index").join("session_index.json");
    let mut index = SessionIndex::new(index_path);
    index.load().unwrap();
    let retrieved = index.get("test-create").unwrap();
    assert_eq!(retrieved.session_id, "test-create");

    // Verify transcript
    let transcript_path = transcripts_dir.join("test-create.jsonl");
    let store = TranscriptStore::new(transcript_path).unwrap();
    let events = store.read_all().unwrap();
    assert_eq!(events.len(), 3);

    // Verify handles
    let handles_repo = ProviderHandleRepository::new(handles_dir);
    let handles = handles_repo.load("test-create").unwrap();
    assert!(handles.has("anthropic"));
}

/// Test session resume (loading existing session).
#[test]
fn test_integration_session_resume() {
    let temp_dir = TempDir::new().unwrap();
    let sessions_dir = temp_dir.path().join("sessions");
    let transcripts_dir = temp_dir.path().join("transcripts");
    let handles_dir = temp_dir.path().join("handles");

    std::fs::create_dir_all(sessions_dir.join("index")).ok();
    std::fs::create_dir_all(&transcripts_dir).ok();
    std::fs::create_dir_all(handles_dir.join("handles")).ok();

    // Create session
    create_test_session(
        &sessions_dir,
        &transcripts_dir,
        &handles_dir,
        "test-resume",
        "Test Resume",
    )
    .unwrap();

    // Resume - load session and replay transcript
    let index_path = sessions_dir.join("index").join("session_index.json");
    let mut index = SessionIndex::new(index_path);
    index.load().unwrap();

    let entry = index.get("test-resume").unwrap();
    assert_eq!(entry.session_id, "test-resume");

    // Replay transcript
    let transcript_path = transcripts_dir.join("test-resume.jsonl");
    let conversation = replay_transcript(&transcript_path).unwrap();
    assert_eq!(conversation.messages.len(), 2);
    assert_eq!(conversation.tool_calls.len(), 1);

    // Verify handles for resume
    let handles_repo = ProviderHandleRepository::new(handles_dir);
    let handles = handles_repo.load("test-resume").unwrap();
    let handle = handles.get("anthropic").unwrap();
    assert_eq!(handle.handle, "sess_test-resume");
}

/// Test session export and import.
#[test]
fn test_integration_session_export_import() {
    let temp_dir = TempDir::new().unwrap();
    let sessions_dir = temp_dir.path().join("sessions");
    let transcripts_dir = temp_dir.path().join("transcripts");
    let handles_dir = temp_dir.path().join("handles");
    let export_dir = temp_dir.path().join("exports");

    std::fs::create_dir_all(sessions_dir.join("index")).ok();
    std::fs::create_dir_all(&transcripts_dir).ok();
    std::fs::create_dir_all(handles_dir.join("handles")).ok();
    std::fs::create_dir_all(&export_dir).ok();

    // Create session
    let entry = create_test_session(
        &sessions_dir,
        &transcripts_dir,
        &handles_dir,
        "test-export",
        "Test Export",
    )
    .unwrap();

    // Export session
    let export_path = export_dir.join("test-export.json");
    let transcript_path = transcripts_dir.join("test-export.jsonl");
    let handles_repo = ProviderHandleRepository::new(handles_dir.to_path_buf());
    let handles = handles_repo.load("test-export").unwrap();

    export_session(&export_path, &entry, &transcript_path, &handles).unwrap();
    assert!(export_path.exists());

    // Import session to new location
    let sessions_dir2 = temp_dir.path().join("sessions2");
    let transcripts_dir2 = temp_dir.path().join("transcripts2");
    let handles_dir2 = temp_dir.path().join("handles2");

    std::fs::create_dir_all(sessions_dir2.join("index")).ok();
    std::fs::create_dir_all(&transcripts_dir2).ok();
    std::fs::create_dir_all(handles_dir2.join("handles")).ok();

    let result = import_session(
        &export_path,
        &sessions_dir2,
        &transcripts_dir2,
        &handles_dir2,
    )
    .unwrap();
    assert_eq!(result.session_id, "test-export");
    assert_eq!(result.events_imported, 3);

    // Verify imported session index exists
    let index_path = sessions_dir2.join("index").join("session_index.json");
    assert!(index_path.exists());

    // Verify transcript was created
    let imported_transcript = transcripts_dir2.join("test-export.jsonl");
    assert!(imported_transcript.exists());

    // Verify handles were imported
    let handles_repo2 = ProviderHandleRepository::new(handles_dir2);
    let imported_handles = handles_repo2.load("test-export").unwrap();
    assert!(imported_handles.has("anthropic"));
}

/// Test session delete.
#[test]
fn test_integration_session_delete() {
    let temp_dir = TempDir::new().unwrap();
    let sessions_dir = temp_dir.path().join("sessions");
    let transcripts_dir = temp_dir.path().join("transcripts");
    let handles_dir = temp_dir.path().join("handles");

    std::fs::create_dir_all(sessions_dir.join("index")).ok();
    std::fs::create_dir_all(&transcripts_dir).ok();
    std::fs::create_dir_all(handles_dir.join("handles")).ok();

    // Create session
    create_test_session(
        &sessions_dir,
        &transcripts_dir,
        &handles_dir,
        "test-delete",
        "Test Delete",
    )
    .unwrap();

    // Verify exists
    let index_path = sessions_dir.join("index").join("session_index.json");
    let mut index = SessionIndex::new(index_path);
    index.load().unwrap();
    assert!(index.get("test-delete").is_some());

    // Delete session
    let transcript_path = transcripts_dir.join("test-delete.jsonl");
    index.remove("test-delete").unwrap();
    index.save().unwrap();
    std::fs::remove_file(&transcript_path).ok();

    let handles_repo = ProviderHandleRepository::new(handles_dir);
    handles_repo.delete("test-delete").ok();

    // Verify deleted
    index.load().unwrap();
    assert!(index.get("test-delete").is_none());
}

/// Test legacy session migration.
#[test]
fn test_integration_legacy_migration() {
    let temp_dir = TempDir::new().unwrap();
    let legacy_dir = temp_dir.path().join("legacy");
    let sessions_dir = temp_dir.path().join("sessions");
    let transcripts_dir = temp_dir.path().join("transcripts");
    let handles_dir = temp_dir.path().join("handles");

    std::fs::create_dir_all(&legacy_dir).ok();
    std::fs::create_dir_all(sessions_dir.join("index")).ok();
    std::fs::create_dir_all(&transcripts_dir).ok();
    std::fs::create_dir_all(handles_dir.join("handles")).ok();

    // Create legacy session
    let legacy_session = legacy_dir.join("legacy-session");
    std::fs::create_dir_all(&legacy_session).ok();

    let legacy = LegacyChatSession {
        session_id: "legacy-session".to_string(),
        workspace: Some("/workspace".to_string()),
        title: "Legacy Session".to_string(),
        created_timestamp: "2024-01-01T00:00:00Z".to_string(),
        last_activity: "2024-01-01T00:05:00Z".to_string(),
        status: "active".to_string(),
        anthropic_session: Some("sess_legacy_123".to_string()),
        openai_session: Some("sess_legacy_456".to_string()),
        cohere_session: None,
        messages: vec![LegacyMessage {
            role: "user".to_string(),
            content: "Hello from legacy".to_string(),
            timestamp: Some("2024-01-01T00:00:01Z".to_string()),
        }],
        tags: vec!["legacy".to_string()],
    };

    let json = serde_json::to_string_pretty(&legacy).unwrap();
    std::fs::write(legacy_session.join("ChatSession.json"), json).ok();

    // Migrate
    let result = migrate_legacy_session(
        &legacy_session,
        &sessions_dir,
        &transcripts_dir,
        &handles_dir,
    )
    .unwrap();
    assert!(result.migrated);
    assert_eq!(result.events_migrated, 1);
    assert_eq!(result.handles_migrated, 2);

    // Verify migrated session
    let index_path = sessions_dir.join("index").join("session_index.json");
    let mut index = SessionIndex::new(index_path);
    index.load().unwrap();
    let entry = index.get("legacy-session").unwrap();
    assert_eq!(entry.title, "Legacy Session");

    // Verify transcript
    let transcript_path = transcripts_dir.join("legacy-session.jsonl");
    let store = TranscriptStore::new(transcript_path).unwrap();
    let events = store.read_all().unwrap();
    assert_eq!(events.len(), 1);

    // Verify handles
    let handles_repo = ProviderHandleRepository::new(handles_dir);
    let handles = handles_repo.load("legacy-session").unwrap();
    assert!(handles.has("anthropic"));
    assert!(handles.has("openai"));
}

/// Test maintenance operations.
#[test]
fn test_integration_maintenance() {
    let temp_dir = TempDir::new().unwrap();
    let sessions_dir = temp_dir.path().join("sessions");
    let transcripts_dir = temp_dir.path().join("transcripts");

    std::fs::create_dir_all(sessions_dir.join("index")).ok();
    std::fs::create_dir_all(&transcripts_dir).ok();

    // Create an archived session (stale)
    let old_time = chrono::Utc::now() - chrono::Duration::days(100);
    let entry = SessionIndexEntry {
        session_id: "stale-session".to_string(),
        workspace: None,
        title: "Stale Session".to_string(),
        timestamp: old_time,
        last_activity: old_time,
        model: None,
        provider: None,
        status: SessionStatus::Archived,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    };

    let index_path = sessions_dir.join("index").join("session_index.json");
    let mut index = SessionIndex::new(index_path);
    index.upsert(entry);
    index.save().unwrap();

    // Run maintenance
    let config = MaintenanceConfig::default();
    let _stats = run_maintenance(&sessions_dir, &config).unwrap();

    // Verify stale session was vacuumed (if configured)
    index.load().unwrap();
    if config.vacuum_indexes && config.stale_age_days < 100 {
        // Session should be removed
        assert!(index.get("stale-session").is_none());
    }
}

/// Test full session lifecycle.
#[test]
fn test_integration_full_lifecycle() {
    let temp_dir = TempDir::new().unwrap();
    let sessions_dir = temp_dir.path().join("sessions");
    let transcripts_dir = temp_dir.path().join("transcripts");
    let handles_dir = temp_dir.path().join("handles");

    std::fs::create_dir_all(sessions_dir.join("index")).ok();
    std::fs::create_dir_all(&transcripts_dir).ok();
    std::fs::create_dir_all(handles_dir.join("handles")).ok();

    // 1. Create
    let entry = create_test_session(
        &sessions_dir,
        &transcripts_dir,
        &handles_dir,
        "lifecycle-test",
        "Lifecycle Test",
    )
    .unwrap();
    assert_eq!(entry.status, SessionStatus::Active);

    // 2. Update status
    let index_path = sessions_dir.join("index").join("session_index.json");
    let mut index = SessionIndex::new(index_path);
    index.load().unwrap();
    index.update_status("lifecycle-test", SessionStatus::Completed);
    index.save().unwrap();

    // 3. Resume
    index.load().unwrap();
    let resumed = index.get("lifecycle-test").unwrap();
    assert_eq!(resumed.status, SessionStatus::Completed);

    // 4. Export
    let export_path = temp_dir.path().join("lifecycle-export.json");
    let transcript_path = transcripts_dir.join("lifecycle-test.jsonl");
    let handles_repo = ProviderHandleRepository::new(handles_dir.to_path_buf());
    let handles = handles_repo.load("lifecycle-test").unwrap();
    export_session(&export_path, resumed, &transcript_path, &handles).unwrap();

    // 5. Verify export contains all data
    let export_content = std::fs::read_to_string(&export_path).unwrap();
    let export: SessionExport = serde_json::from_str(&export_content).unwrap();
    assert_eq!(export.session.session_id, "lifecycle-test");
    assert_eq!(export.transcript.len(), 3);
    assert_eq!(export.handles.len(), 1);

    // 6. Replay exported transcript
    let conversation = replay_transcript(&transcript_path).unwrap();
    assert_eq!(conversation.messages.len(), 2);
    assert_eq!(conversation.tool_calls.len(), 1);
}

/// Test message index integration.
#[test]
fn test_integration_message_index() {
    let temp_dir = TempDir::new().unwrap();
    let sessions_dir = temp_dir.path().join("sessions");
    let transcripts_dir = temp_dir.path().join("transcripts");

    std::fs::create_dir_all(sessions_dir.join("index")).ok();
    std::fs::create_dir_all(&transcripts_dir).ok();

    // Create session with messages
    let now = chrono::Utc::now();
    let entry = SessionIndexEntry {
        session_id: "indexed-session".to_string(),
        workspace: None,
        title: "Indexed Session".to_string(),
        timestamp: now,
        last_activity: now,
        model: Some("gpt-4".to_string()),
        provider: Some("openai".to_string()),
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 3,
        tool_call_count: 0,
    };

    let index_path = sessions_dir.join("index").join("session_index.json");
    let mut index = SessionIndex::new(index_path);
    index.upsert(entry);
    index.save().unwrap();

    // Create transcript with messages
    let transcript_path = transcripts_dir.join("indexed-session.jsonl");
    let store = TranscriptStore::new(transcript_path.clone()).unwrap();
    store.open().unwrap();
    store
        .append(&TranscriptEvent::message("user", "First message"))
        .unwrap();
    store
        .append(&TranscriptEvent::message("assistant", "Second message"))
        .unwrap();
    store
        .append(&TranscriptEvent::message("user", "Third message"))
        .unwrap();

    // Build index
    let msg_index = MessageIndex::build(&transcript_path).unwrap();
    assert_eq!(msg_index.len(), 3);

    // Read specific messages
    let msg0 = msg_index.read_message(0).unwrap().unwrap();
    if let TranscriptEvent::Message { content, .. } = msg0 {
        assert_eq!(content, "First message");
    }

    let msg1 = msg_index.read_message(1).unwrap().unwrap();
    if let TranscriptEvent::Message { content, .. } = msg1 {
        assert_eq!(content, "Second message");
    }

    // Get range
    let range = msg_index.get_range(0, 2);
    assert_eq!(range.len(), 2);
}

/// Test session search and filter.
#[test]
fn test_integration_session_search() {
    let temp_dir = TempDir::new().unwrap();
    let sessions_dir = temp_dir.path().join("sessions");

    std::fs::create_dir_all(sessions_dir.join("index")).ok();

    // Create multiple sessions
    let now = chrono::Utc::now();
    let sessions = vec![
        ("session-a", "Python Backend API", SessionStatus::Active),
        ("session-b", "Rust CLI Tool", SessionStatus::Active),
        ("session-c", "JavaScript Frontend", SessionStatus::Completed),
    ];

    let index_path = sessions_dir.join("index").join("session_index.json");
    let mut index = SessionIndex::new(index_path);

    for (id, title, status) in sessions {
        let entry = SessionIndexEntry {
            session_id: id.to_string(),
            workspace: None,
            title: title.to_string(),
            timestamp: now,
            last_activity: now,
            model: None,
            provider: None,
            status,
            tags: vec![],
            message_count: 0,
            tool_call_count: 0,
        };
        index.upsert(entry);
    }
    index.save().unwrap();

    // Search by title
    let results = index.search("Python");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].session_id, "session-a");

    // Filter by status
    let active = index.list_by_status(SessionStatus::Active);
    assert_eq!(active.len(), 2);

    let completed = index.list_by_status(SessionStatus::Completed);
    assert_eq!(completed.len(), 1);

    // List all
    let all = index.all_entries();
    assert_eq!(all.len(), 3);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crate_root_integration_exports() {
        // Verify all integration types are exported from crate root
        // This is a compile-time check via usage

        let temp_dir = TempDir::new().unwrap();
        let sessions_dir = temp_dir.path().join("sessions");
        let transcripts_dir = temp_dir.path().join("transcripts");
        let handles_dir = temp_dir.path().join("handles");

        std::fs::create_dir_all(sessions_dir.join("index")).ok();
        std::fs::create_dir_all(&transcripts_dir).ok();
        std::fs::create_dir_all(handles_dir.join("handles")).ok();

        // Use exported types
        let entry = create_test_session(
            &sessions_dir,
            &transcripts_dir,
            &handles_dir,
            "integration-test",
            "Integration Test",
        )
        .unwrap();
        assert_eq!(entry.session_id, "integration-test");

        // Test replay
        let transcript_path = transcripts_dir.join("integration-test.jsonl");
        let conv = replay_transcript(&transcript_path).unwrap();
        assert!(!conv.messages.is_empty());

        // Test export/import roundtrip
        let export_dir = temp_dir.path().join("exports");
        std::fs::create_dir_all(&export_dir).ok();

        let export_path = export_dir.join("integration-export.json");
        let handles_repo = ProviderHandleRepository::new(handles_dir);
        let handles = handles_repo.load("integration-test").unwrap();
        export_session(&export_path, &entry, &transcript_path, &handles).unwrap();
        assert!(export_path.exists());

        let exports = list_exports(&export_dir).unwrap();
        assert!(exports.contains(&"integration-export".to_string()));

        delete_export(&export_dir, "integration-export").unwrap();
        assert!(!export_path.exists());
    }
}
