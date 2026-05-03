//! Session state management crate for chatbot.
//!
//! Owns: checkpoint index, session index, transcript storage.
//! Must NOT own: provider transport, runtime execution.

pub mod catalog_snapshot;
pub mod checkpoint_index;
pub mod cloud_backup;
pub mod concurrency;
pub mod crash_safety;
pub mod error;
pub mod import_export;
pub mod integration_tests;
pub mod maintenance;
pub mod message_index;
pub mod migration;
pub mod provider_handles;
pub mod replay;
pub mod repositories;
pub mod session_index;
pub mod transcript;
pub mod transcript_schema;

pub use catalog_snapshot::{CatalogSnapshot, CatalogSnapshotStore, ProviderCapabilities};
pub use checkpoint_index::{CheckpointIndex, CheckpointIndexEntry};
pub use concurrency::{
    FileLock, LockGuard, LockResult, RwLock, SessionLockManager, SyncTranscriptStore,
};
pub use crash_safety::{
    atomic_write_file, check_integrity, validate_transcript, AtomicAppender, IntegrityReport,
};
pub use error::{Error, Result};
pub use import_export::{
    delete_export, export_session, import_session, list_exports, ImportResult, SessionExport,
};
pub use maintenance::{
    check_integrity as check_sessions_integrity, prune_empty_transcripts, run_maintenance,
    IntegrityCheckReport, MaintenanceConfig, MaintenanceStats,
};
pub use message_index::{MessageIndex, MessageOffset};
pub use migration::{
    detect_legacy_format, migrate_batch, migrate_legacy_session, scan_legacy_sessions,
    validate_migration, LegacyChatSession, LegacyFormat, LegacySessionV1, MigrationResult,
};
pub use provider_handles::{ProviderHandle, ProviderHandleMap, ProviderHandleRepository};
pub use replay::{
    message_summary, replay_store, replay_transcript, tool_summary, ApprovalRecord, Conversation,
    ConversationMessage, ToolCallRecord,
};

pub use session_index::{SessionIndex, SessionIndexEntry, SessionStatus};
pub use transcript::{TranscriptEmitter, TranscriptEvent, TranscriptStore, UsageSummary};
pub use transcript_schema::{
    EventType, TranscriptHeader, TranscriptValidator, TRANSCRIPT_SCHEMA_VERSION,
};

pub use cloud_backup::{
    BackupConflict, BackupId, BackupMetadata, BackupPayload, CloudBackupProvider, ConflictStrategy,
    LocalBackupProvider, SessionBackupManager, SyncReport,
};
pub use repositories::{RunMetadata, RunRepository, RunStatus, SessionRepository};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crate_root_exports_transcript_event() {
        let event = TranscriptEvent::message("user", "Hello from root");
        let role = if let TranscriptEvent::Message { role, .. } = &event {
            role.clone()
        } else {
            panic!("expected Message variant");
        };
        let content = if let TranscriptEvent::Message { content, .. } = &event {
            content.clone()
        } else {
            panic!("expected Message variant");
        };
        assert_eq!(role, "user");
        assert_eq!(content, "Hello from root");
    }

    #[test]
    fn test_crate_root_exports_usage_summary() {
        let usage = UsageSummary {
            input_tokens: 100,
            output_tokens: 50,
            total_tokens: 150,
            tool_calls: 3,
        };
        let json = serde_json::to_string(&usage).unwrap();
        assert!(json.contains("100"));
        assert!(json.contains("3"));
    }

    #[test]
    fn test_crate_root_exports_session_status() {
        assert!(matches!(SessionStatus::Active, SessionStatus::Active));
        assert!(matches!(SessionStatus::Idle, SessionStatus::Idle));
        assert!(matches!(SessionStatus::Completed, SessionStatus::Completed));
        assert!(matches!(SessionStatus::Archived, SessionStatus::Archived));
    }

    #[test]
    fn test_crate_root_exports_transcript_emitter() {
        let mut emitter = TranscriptEmitter::new();
        emitter.emit(TranscriptEvent::message("user", "Test message"));
        assert_eq!(emitter.events().len(), 1);
        let drained = emitter.drain();
        assert_eq!(drained.len(), 1);
        assert_eq!(emitter.events().len(), 0);
    }

    #[test]
    fn test_crate_root_exports_session_index() {
        let temp_dir = tempfile::tempdir().unwrap();
        let mut index = SessionIndex::new(temp_dir.path().to_path_buf());
        let entry = SessionIndexEntry {
            session_id: "test-session".to_string(),
            workspace: Some(temp_dir.path().to_path_buf()),
            title: "Test Session".to_string(),
            timestamp: chrono::Utc::now(),
            last_activity: chrono::Utc::now(),
            model: Some("claude-sonnet-4-20250501".to_string()),
            provider: Some("anthropic".to_string()),
            status: SessionStatus::Active,
            tags: vec!["test".to_string()],
            message_count: 5,
            tool_call_count: 3,
        };
        index.upsert(entry);
        let retrieved = index.get("test-session").expect("session must exist");
        assert_eq!(retrieved.title, "Test Session");
        index.save().expect("save must succeed");
    }

    #[test]
    fn test_crate_root_transcript_store_lifecycle() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path: std::path::PathBuf = temp_dir.path().join("root_test_transcript.jsonl");
        let store = TranscriptStore::new(path.clone()).expect("store must be constructible");
        store.open().expect("store must open");
        let event = TranscriptEvent::message("assistant", "Response from root");
        store.append(&event).expect("append must succeed");
        drop(store);
        let store2 = TranscriptStore::new(path).expect("store must reopen");
        let events = store2.read_all().expect("read_all must succeed");
        assert_eq!(events.len(), 1);
        if let TranscriptEvent::Message { content, .. } = &events[0] {
            assert_eq!(content, "Response from root");
        }
    }

    #[test]
    fn test_crate_root_exports_checkpoint_index() {
        let temp_dir = tempfile::tempdir().unwrap();
        let index_path = temp_dir.path().join("checkpoint_index.json");
        let mut index = CheckpointIndex::new(index_path);
        let entry = CheckpointIndexEntry::new(
            "cp-root-1".to_string(),
            "session-root".to_string(),
            "write_file".to_string(),
            "Root test checkpoint".to_string(),
            vec!["test.rs".to_string()],
        );
        index.upsert(entry);
        assert_eq!(index.len(), 1);
        let retrieved = index.get("cp-root-1").expect("must exist");
        assert_eq!(retrieved.description, "Root test checkpoint");
        index.save().expect("save must succeed");
    }

    #[test]
    fn test_crate_root_checkpoint_index_filters() {
        let temp_dir = tempfile::tempdir().unwrap();
        let index_path = temp_dir.path().join("checkpoint_index.json");
        let mut index = CheckpointIndex::new(index_path);
        for (id, session, tool) in [
            ("cp-1", "sess-a", "write_file"),
            ("cp-2", "sess-b", "shell"),
            ("cp-3", "sess-a", "write_file"),
        ] {
            let entry = CheckpointIndexEntry::new(
                id.to_string(),
                session.to_string(),
                tool.to_string(),
                id.to_string(),
                vec![],
            );
            index.upsert(entry);
        }
        let sess_a = index.by_session("sess-a");
        assert_eq!(sess_a.len(), 2);
        let write_file = index.by_tool_call("write_file");
        assert_eq!(write_file.len(), 2);
        let shell = index.by_tool_call("shell");
        assert_eq!(shell.len(), 1);
    }

    #[test]
    fn test_crate_root_exports_message_index() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("msg_index_test.jsonl");
        std::fs::write(&path, "").ok();

        let index = MessageIndex::build(&path).expect("index must build from empty file");
        assert!(index.is_empty());
        assert_eq!(index.len(), 0);
    }

    #[test]
    fn test_crate_root_exports_message_offset() {
        let offset = MessageOffset {
            message_idx: 5,
            byte_offset: 1234,
            line_length: 56,
        };
        assert_eq!(offset.message_idx, 5);
        assert_eq!(offset.byte_offset, 1234);
        assert_eq!(offset.line_length, 56);
    }

    #[test]
    fn test_crate_root_exports_provider_handle_map() {
        let mut map = ProviderHandleMap::new();
        map.set("anthropic".to_string(), "sess_abc".to_string());
        assert!(map.has("anthropic"));
        assert_eq!(map.get("anthropic").unwrap().handle, "sess_abc");
    }

    #[test]
    fn test_crate_root_exports_provider_handle() {
        let handle = ProviderHandle {
            provider: "openai".to_string(),
            handle: "sess_xyz".to_string(),
            created_at: chrono::Utc::now(),
            metadata: std::collections::HashMap::new(),
        };
        assert_eq!(handle.provider, "openai");
        assert_eq!(handle.handle, "sess_xyz");
    }

    #[test]
    fn test_crate_root_provider_handle_repository() {
        let temp_dir = tempfile::tempdir().unwrap();
        let repo = ProviderHandleRepository::new(temp_dir.path().to_path_buf());

        let mut map = ProviderHandleMap::new();
        map.set("anthropic".to_string(), "sess_test".to_string());

        repo.save("test-session", &map).unwrap();
        assert!(repo.exists("test-session"));

        let loaded = repo.load("test-session").unwrap();
        assert!(loaded.has("anthropic"));
    }

    #[test]
    fn test_crate_root_checkpoint_index_restore_status_filter() {
        let temp_dir = tempfile::tempdir().unwrap();
        let index_path = temp_dir.path().join("checkpoint_index.json");
        let mut index = CheckpointIndex::new(index_path);
        for (id, status) in [
            ("cp-1", None),
            ("cp-2", Some("restored".to_string())),
            ("cp-3", None),
        ] {
            let mut entry = CheckpointIndexEntry::new(
                id.to_string(),
                "session-1".to_string(),
                "write_file".to_string(),
                id.to_string(),
                vec![],
            );
            entry.restore_status = status;
            index.upsert(entry);
        }
        let unrestored = index.by_restore_status(None);
        assert_eq!(unrestored.len(), 2);
        let restored = index.by_restore_status(Some("restored"));
        assert_eq!(restored.len(), 1);
    }

    #[test]
    fn test_crate_root_exports_import_export_types() {
        // SessionExport is exported
        let export = SessionExport {
            version: "1.0".to_string(),
            session: SessionIndexEntry {
                session_id: "test".to_string(),
                workspace: None,
                title: "Test".to_string(),
                timestamp: chrono::Utc::now(),
                last_activity: chrono::Utc::now(),
                model: None,
                provider: None,
                status: SessionStatus::Active,
                tags: vec![],
                message_count: 0,
                tool_call_count: 0,
            },
            transcript: vec![],
            handles: ProviderHandleMap::new(),
            message_index: vec![],
        };
        assert_eq!(export.version, "1.0");

        // ImportResult is exported
        let result = ImportResult {
            session_id: "test".to_string(),
            events_imported: 5,
            handles_imported: 2,
        };
        assert_eq!(result.session_id, "test");
        assert_eq!(result.events_imported, 5);
    }

    #[test]
    fn test_crate_root_exports_catalog_snapshot() {
        let snapshot = CatalogSnapshot {
            provider_id: "anthropic".to_string(),
            family: "claude".to_string(),
            model: "claude-sonnet-4-20250501".to_string(),
            base_url: None,
            auth_type: "api_key".to_string(),
            capabilities: ProviderCapabilities::default(),
            captured_at: chrono::Utc::now(),
        };
        assert_eq!(snapshot.provider_id, "anthropic");
        assert_eq!(snapshot.family, "claude");
    }

    #[test]
    fn test_crate_root_exports_catalog_snapshot_store() {
        let mut store = CatalogSnapshotStore::new();
        assert!(store.is_empty());

        store.store(
            "session-1",
            CatalogSnapshot {
                provider_id: "openai".to_string(),
                family: "openai".to_string(),
                model: "gpt-4".to_string(),
                base_url: None,
                auth_type: "api_key".to_string(),
                capabilities: ProviderCapabilities::default(),
                captured_at: chrono::Utc::now(),
            },
        );

        assert_eq!(store.len(), 1);
        assert!(store.get("session-1").is_some());
    }

    #[test]
    fn test_crate_root_exports_provider_capabilities() {
        let caps = ProviderCapabilities::default();
        assert!(caps.streaming);
        assert!(caps.tool_calls);
        assert!(!caps.oauth);
    }

    #[test]
    fn test_crate_root_exports_transcript_schema_types() {
        // EventType is exported
        assert_eq!(EventType::Message.name(), "message");
        assert_eq!(EventType::ToolUse.name(), "tool_use");

        // TranscriptHeader is exported
        let header = TranscriptHeader::new("test-session");
        assert_eq!(header.session_id, "test-session");
        assert_eq!(header.version, "1.0");

        // TranscriptValidator is exported
        let valid = r#"{"type":"message","timestamp":"2024-01-01T00:00:00Z","role":"user","content":"Hello"}"#;
        assert!(TranscriptValidator::validate_line(valid));

        // TRANSCRIPT_SCHEMA_VERSION is exported
        assert_eq!(TRANSCRIPT_SCHEMA_VERSION, "1.0");
    }

    #[test]
    fn test_crate_root_exports_replay_types() {
        // Conversation is exported
        let conv = Conversation {
            session_id: "test".to_string(),
            messages: vec![ConversationMessage {
                index: 0,
                role: "user".to_string(),
                content: "Hello".to_string(),
                timestamp: "2024-01-01T00:00:00Z".to_string(),
            }],
            tool_calls: vec![],
            approvals: vec![],
            total_usage: None,
        };
        assert_eq!(conv.messages.len(), 1);
        assert_eq!(conv.session_id, "test");

        // ToolCallRecord
        let record = ToolCallRecord {
            index: 0,
            tool_name: "Read".to_string(),
            call_id: "call1".to_string(),
            arguments: serde_json::json!({}),
            output: Some("result".to_string()),
            success: Some(true),
            timestamp: "2024-01-01T00:00:00Z".to_string(),
        };
        assert_eq!(record.tool_name, "Read");

        // ApprovalRecord
        let approval = ApprovalRecord {
            index: 0,
            tool_name: "Write".to_string(),
            approved: true,
            reason: Some("OK".to_string()),
            timestamp: "2024-01-01T00:00:00Z".to_string(),
        };
        assert!(approval.approved);
    }

    #[test]
    fn test_crate_root_exports_crash_safety() {
        // AtomicAppender is exported
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("crash_safety_test.jsonl");
        std::fs::write(&path, "").ok();
        let _appender = AtomicAppender::new(path).unwrap();

        // IntegrityReport is exported
        let report = IntegrityReport {
            line_count: 0,
            valid_events: 0,
            corrupt_lines: vec![],
        };
        assert!(report.is_clean());

        // atomic_write_file is exported
        let data_path = temp_dir.path().join("atomic_test.txt");
        atomic_write_file(&data_path, b"test data").unwrap();
        let content = std::fs::read_to_string(&data_path).unwrap();
        assert_eq!(content, "test data");
    }

    #[test]
    fn test_crate_root_exports_concurrency() {
        // FileLock is exported
        let temp_dir = tempfile::tempdir().unwrap();
        let lock_path = temp_dir.path().join("test.lock");
        std::fs::write(&lock_path, "").ok();
        let mut lock = FileLock::open(&lock_path).unwrap();
        lock.lock_exclusive().unwrap();
        assert!(lock.is_locked());
        lock.unlock().unwrap();

        // SessionLockManager is exported
        let manager = SessionLockManager::new(temp_dir.path().join("locks")).unwrap();
        assert!(manager.locks_dir().exists());

        // RwLock is exported
        let rw_lock = RwLock::new(42i32);
        let val = rw_lock.read(|v| *v);
        assert_eq!(val, 42);

        // SyncTranscriptStore is exported
        let transcript_path = temp_dir.path().join("transcript.jsonl");
        std::fs::write(&transcript_path, "").ok();
        let sync_store = SyncTranscriptStore::new(transcript_path).unwrap();
        assert!(sync_store.path().exists());
    }

    #[test]
    fn test_crate_root_exports_maintenance() {
        // MaintenanceConfig is exported
        let config = MaintenanceConfig::default();
        assert_eq!(config.stale_age_days, 90);
        assert!(config.vacuum_indexes);

        // MaintenanceStats is exported
        let stats = MaintenanceStats::default();
        assert_eq!(stats.indexes_vacuumed, 0);

        // IntegrityCheckReport is exported
        let report = IntegrityCheckReport::default();
        assert!(report.is_healthy());
    }

    #[test]
    fn test_crate_root_exports_migration() {
        // LegacyFormat is exported
        let fmt = LegacyFormat::FormatV1;
        assert!(matches!(fmt, LegacyFormat::FormatV1));
        let fmt2 = LegacyFormat::Unknown;
        assert!(matches!(fmt2, LegacyFormat::Unknown));

        // MigrationResult is exported
        let result = MigrationResult {
            session_id: "test".to_string(),
            migrated: true,
            events_migrated: 5,
            handles_migrated: 2,
            errors: vec![],
        };
        assert_eq!(result.session_id, "test");
        assert!(result.migrated);

        // LegacySessionV1 and LegacyChatSession are exported
        let _v1 = LegacySessionV1 {
            session_id: "test".to_string(),
            title: "Test".to_string(),
            created: "2024-01-01T00:00:00Z".to_string(),
            messages: vec![],
            provider: None,
            model: None,
        };
        let _v2 = LegacyChatSession {
            session_id: "test".to_string(),
            workspace: None,
            title: "Test".to_string(),
            created_timestamp: "2024-01-01T00:00:00Z".to_string(),
            last_activity: "2024-01-01T00:00:00Z".to_string(),
            status: "active".to_string(),
            anthropic_session: None,
            openai_session: None,
            cohere_session: None,
            messages: vec![],
            tags: vec![],
        };
    }
}
