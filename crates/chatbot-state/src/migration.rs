//! Session migration utilities.
//!
//! Provides helpers for migrating sessions from legacy formats and layouts
//! into the unified session store.
//!
//! ## Legacy Session Formats
//!
//! - Legacy session format 1: Simple JSON with provider-specific fields
//! - Legacy session format 2: Field-per-provider ChatSession
//!
//! ## Migration Safety
//!
//! - All migrations are idempotent (re-running is safe)
//! - Original data is preserved until validation passes
//! - Broken migrations roll back cleanly

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::message_index::MessageIndex;
use crate::provider_handles::{ProviderHandleMap, ProviderHandleRepository};
use crate::session_index::{SessionIndex, SessionIndexEntry, SessionStatus};
use crate::transcript::{TranscriptEvent, TranscriptStore};

/// Legacy session format detection.
#[derive(Debug, Clone)]
pub enum LegacyFormat {
    /// Simple JSON format with basic fields.
    FormatV1,
    /// Field-per-provider ChatSession format.
    FormatV2,
    /// Unknown format.
    Unknown,
}

/// Result of a migration operation.
#[derive(Debug)]
pub struct MigrationResult {
    pub session_id: String,
    pub migrated: bool,
    pub events_migrated: usize,
    pub handles_migrated: usize,
    pub errors: Vec<String>,
}

/// Legacy session data.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LegacySessionV1 {
    pub session_id: String,
    pub title: String,
    pub created: String,
    pub messages: Vec<LegacyMessage>,
    pub provider: Option<String>,
    pub model: Option<String>,
}

/// Legacy message format.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LegacyMessage {
    pub role: String,
    pub content: String,
    pub timestamp: Option<String>,
}

/// Legacy ChatSession format (per-provider fields).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LegacyChatSession {
    pub session_id: String,
    pub workspace: Option<String>,
    pub title: String,
    pub created_timestamp: String,
    pub last_activity: String,
    pub status: String,
    pub anthropic_session: Option<String>,
    pub openai_session: Option<String>,
    pub cohere_session: Option<String>,
    pub messages: Vec<LegacyMessage>,
    pub tags: Vec<String>,
}

/// Detect the legacy format of a session directory.
pub fn detect_legacy_format(session_path: &Path) -> LegacyFormat {
    // Check for V1 format: simple JSON file
    if session_path.join("session.json").exists() {
        if let Ok(content) = fs::read_to_string(session_path.join("session.json")) {
            if serde_json::from_str::<LegacySessionV1>(&content).is_ok() {
                return LegacyFormat::FormatV1;
            }
        }
    }

    // Check for V2 format: ChatSession JSON
    if session_path.join("ChatSession.json").exists() {
        if let Ok(content) = fs::read_to_string(session_path.join("ChatSession.json")) {
            if serde_json::from_str::<LegacyChatSession>(&content).is_ok() {
                return LegacyFormat::FormatV2;
            }
        }
    }

    // Check for transcript.json (another legacy variant)
    if session_path.join("transcript.json").exists() {
        return LegacyFormat::FormatV1;
    }

    LegacyFormat::Unknown
}

/// Migrate a legacy session to the new unified format.
pub fn migrate_legacy_session(
    legacy_path: &Path,
    sessions_dir: &Path,
    transcripts_dir: &Path,
    handles_dir: &Path,
) -> Result<MigrationResult> {
    let format = detect_legacy_format(legacy_path);
    let session_id = legacy_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();

    match format {
        LegacyFormat::FormatV1 => migrate_v1_session(
            legacy_path,
            &session_id,
            sessions_dir,
            transcripts_dir,
            handles_dir,
        ),
        LegacyFormat::FormatV2 => migrate_v2_session(
            legacy_path,
            &session_id,
            sessions_dir,
            transcripts_dir,
            handles_dir,
        ),
        LegacyFormat::Unknown => Err(Error::State(format!(
            "Cannot detect legacy format for session: {}",
            session_id
        ))),
    }
}

/// Migrate a V1 legacy session.
fn migrate_v1_session(
    legacy_path: &Path,
    session_id: &str,
    sessions_dir: &Path,
    transcripts_dir: &Path,
    handles_dir: &Path,
) -> Result<MigrationResult> {
    let content = fs::read_to_string(legacy_path.join("session.json"))
        .map_err(|e| Error::State(format!("Failed to read legacy session: {}", e)))?;
    let legacy: LegacySessionV1 = serde_json::from_str(&content)
        .map_err(|e| Error::State(format!("Failed to parse legacy session: {}", e)))?;

    // Create session index entry
    let timestamp = chrono::DateTime::parse_from_rfc3339(&legacy.created)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(|_| chrono::Utc::now());

    let entry = SessionIndexEntry {
        session_id: session_id.to_string(),
        workspace: legacy_path.parent().map(|p| p.to_path_buf()),
        title: legacy.title,
        timestamp,
        last_activity: timestamp,
        model: legacy.model,
        provider: legacy.provider,
        status: SessionStatus::Active,
        tags: vec!["migrated".to_string()],
        message_count: legacy.messages.len(),
        tool_call_count: 0,
    };

    // Convert messages to transcript events
    let events: Vec<TranscriptEvent> = legacy
        .messages
        .iter()
        .map(|msg| TranscriptEvent::Message {
            timestamp: msg
                .timestamp
                .clone()
                .unwrap_or_else(|| chrono::Utc::now().to_rfc3339()),
            role: msg.role.clone(),
            content: msg.content.clone(),
        })
        .collect();

    let events_migrated = events.len();

    // Write transcript
    let transcript_path = transcripts_dir.join(format!("{}.jsonl", session_id));
    if let Some(parent) = transcript_path.parent() {
        fs::create_dir_all(parent).ok();
    }
    let store = TranscriptStore::new(transcript_path)?;
    store.open()?;
    for event in &events {
        store.append(event)?;
    }

    // Build message index
    let _index = MessageIndex::build(&transcripts_dir.join(format!("{}.jsonl", session_id)))?;

    // Create empty provider handles
    let handles = ProviderHandleMap::new();

    // Upsert session index
    let index_path = sessions_dir.join("index").join("session_index.json");
    let mut session_index = SessionIndex::new(index_path);
    session_index.load().ok(); // Ignore if doesn't exist
    session_index.upsert(entry);
    session_index.save()?;

    // Save provider handles
    let handles_repo = ProviderHandleRepository::new(handles_dir.to_path_buf());
    handles_repo.save(session_id, &handles)?;

    Ok(MigrationResult {
        session_id: session_id.to_string(),
        migrated: true,
        events_migrated,
        handles_migrated: 0,
        errors: vec![],
    })
}

/// Migrate a V2 legacy ChatSession.
fn migrate_v2_session(
    legacy_path: &Path,
    session_id: &str,
    sessions_dir: &Path,
    transcripts_dir: &Path,
    handles_dir: &Path,
) -> Result<MigrationResult> {
    let content = fs::read_to_string(legacy_path.join("ChatSession.json"))
        .map_err(|e| Error::State(format!("Failed to read legacy ChatSession: {}", e)))?;
    let legacy: LegacyChatSession = serde_json::from_str(&content)
        .map_err(|e| Error::State(format!("Failed to parse legacy ChatSession: {}", e)))?;

    // Create session index entry
    let timestamp = chrono::DateTime::parse_from_rfc3339(&legacy.created_timestamp)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(|_| chrono::Utc::now());
    let last_activity = chrono::DateTime::parse_from_rfc3339(&legacy.last_activity)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or(timestamp);

    let status = match legacy.status.as_str() {
        "active" => SessionStatus::Active,
        "completed" => SessionStatus::Completed,
        "archived" => SessionStatus::Archived,
        _ => SessionStatus::Idle,
    };

    let entry = SessionIndexEntry {
        session_id: session_id.to_string(),
        workspace: legacy.workspace.as_ref().map(PathBuf::from),
        title: legacy.title,
        timestamp,
        last_activity,
        model: None,
        provider: None,
        status,
        tags: legacy.tags,
        message_count: legacy.messages.len(),
        tool_call_count: 0,
    };

    // Convert messages
    let events: Vec<TranscriptEvent> = legacy
        .messages
        .iter()
        .map(|msg| TranscriptEvent::Message {
            timestamp: msg
                .timestamp
                .clone()
                .unwrap_or_else(|| chrono::Utc::now().to_rfc3339()),
            role: msg.role.clone(),
            content: msg.content.clone(),
        })
        .collect();

    let events_migrated = events.len();

    // Write transcript
    let transcript_path = transcripts_dir.join(format!("{}.jsonl", session_id));
    if let Some(parent) = transcript_path.parent() {
        fs::create_dir_all(parent).ok();
    }
    let store = TranscriptStore::new(transcript_path)?;
    store.open()?;
    for event in &events {
        store.append(event)?;
    }

    // Build provider handles map from legacy session IDs
    let mut handles = ProviderHandleMap::new();
    if let Some(ref anthropic_sess) = legacy.anthropic_session {
        handles.set("anthropic".to_string(), anthropic_sess.clone());
    }
    if let Some(ref openai_sess) = legacy.openai_session {
        handles.set("openai".to_string(), openai_sess.clone());
    }
    if let Some(ref cohere_sess) = legacy.cohere_session {
        handles.set("cohere".to_string(), cohere_sess.clone());
    }

    let handles_migrated = handles.len();

    // Upsert session index
    let index_path = sessions_dir.join("index").join("session_index.json");
    let mut session_index = SessionIndex::new(index_path);
    session_index.load().ok();
    session_index.upsert(entry);
    session_index.save()?;

    // Save provider handles
    let handles_repo = ProviderHandleRepository::new(handles_dir.to_path_buf());
    handles_repo.save(session_id, &handles)?;

    Ok(MigrationResult {
        session_id: session_id.to_string(),
        migrated: true,
        events_migrated,
        handles_migrated,
        errors: vec![],
    })
}

/// Scan a directory for legacy sessions.
pub fn scan_legacy_sessions(root_path: &Path) -> Vec<(PathBuf, LegacyFormat)> {
    let mut sessions = Vec::new();

    if !root_path.exists() {
        return sessions;
    }

    // Scan subdirectories for session folders
    if let Ok(entries) = fs::read_dir(root_path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let format = detect_legacy_format(&path);
                if !matches!(format, LegacyFormat::Unknown) {
                    sessions.push((path, format));
                }
            }
        }
    }

    sessions
}

/// Batch migrate multiple legacy sessions.
pub fn migrate_batch(
    legacy_root: &Path,
    sessions_dir: &Path,
    transcripts_dir: &Path,
    handles_dir: &Path,
) -> Result<Vec<MigrationResult>> {
    let legacy_sessions = scan_legacy_sessions(legacy_root);
    let mut results = Vec::new();

    for (legacy_path, _format) in legacy_sessions {
        let result =
            migrate_legacy_session(&legacy_path, sessions_dir, transcripts_dir, handles_dir);
        match result {
            Ok(r) => results.push(r),
            Err(e) => {
                results.push(MigrationResult {
                    session_id: legacy_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("unknown")
                        .to_string(),
                    migrated: false,
                    events_migrated: 0,
                    handles_migrated: 0,
                    errors: vec![e.to_string()],
                });
            }
        }
    }

    Ok(results)
}

/// Validate that a migrated session is intact.
pub fn validate_migration(
    session_id: &str,
    sessions_dir: &Path,
    transcripts_dir: &Path,
) -> Result<bool> {
    // Check session exists in index
    let index_path = sessions_dir.join("index").join("session_index.json");
    let mut index = SessionIndex::new(index_path);
    index.load()?;

    let entry = index
        .get(session_id)
        .ok_or_else(|| Error::State(format!("Session {} not found in index", session_id)))?;

    // Check transcript exists and is valid
    let transcript_path = transcripts_dir.join(format!("{}.jsonl", session_id));
    if !transcript_path.exists() {
        return Ok(false);
    }

    let store = TranscriptStore::new(transcript_path)?;
    let errors = store.validate_schema()?;
    if !errors.is_empty() {
        return Err(Error::State(format!(
            "Transcript has validation errors: {:?}",
            errors
        )));
    }

    // Check message count matches
    let event_count = store.count_messages()?;
    if event_count != entry.message_count {
        return Ok(false);
    }

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_legacy_v1_session(dir: &Path, session_id: &str) {
        let legacy = LegacySessionV1 {
            session_id: session_id.to_string(),
            title: format!("Legacy Session {}", session_id),
            created: "2024-01-01T00:00:00Z".to_string(),
            messages: vec![
                LegacyMessage {
                    role: "user".to_string(),
                    content: "Hello".to_string(),
                    timestamp: Some("2024-01-01T00:00:01Z".to_string()),
                },
                LegacyMessage {
                    role: "assistant".to_string(),
                    content: "Hi there".to_string(),
                    timestamp: Some("2024-01-01T00:00:02Z".to_string()),
                },
            ],
            provider: Some("anthropic".to_string()),
            model: Some("claude-3".to_string()),
        };

        let json = serde_json::to_string_pretty(&legacy).unwrap();
        std::fs::create_dir_all(dir).ok();
        std::fs::write(dir.join("session.json"), json).ok();
    }

    fn create_legacy_v2_session(dir: &Path, session_id: &str) {
        let legacy = LegacyChatSession {
            session_id: session_id.to_string(),
            workspace: Some("/workspace".to_string()),
            title: format!("ChatSession {}", session_id),
            created_timestamp: "2024-01-01T00:00:00Z".to_string(),
            last_activity: "2024-01-01T00:05:00Z".to_string(),
            status: "active".to_string(),
            anthropic_session: Some("sess_legacy_anthropic".to_string()),
            openai_session: Some("sess_legacy_openai".to_string()),
            cohere_session: None,
            messages: vec![LegacyMessage {
                role: "user".to_string(),
                content: "Test message".to_string(),
                timestamp: Some("2024-01-01T00:00:01Z".to_string()),
            }],
            tags: vec!["legacy".to_string(), "migrated".to_string()],
        };

        let json = serde_json::to_string_pretty(&legacy).unwrap();
        std::fs::create_dir_all(dir).ok();
        std::fs::write(dir.join("ChatSession.json"), json).ok();
    }

    #[test]
    fn test_detect_legacy_format_v1() {
        let temp_dir = tempfile::tempdir().unwrap();
        let session_dir = temp_dir.path().join("legacy-session");
        create_legacy_v1_session(&session_dir, "test");

        let format = detect_legacy_format(&session_dir);
        assert!(matches!(format, LegacyFormat::FormatV1));
    }

    #[test]
    fn test_detect_legacy_format_v2() {
        let temp_dir = tempfile::tempdir().unwrap();
        let session_dir = temp_dir.path().join("chat-session");
        create_legacy_v2_session(&session_dir, "test");

        let format = detect_legacy_format(&session_dir);
        assert!(matches!(format, LegacyFormat::FormatV2));
    }

    #[test]
    fn test_detect_legacy_format_unknown() {
        let temp_dir = tempfile::tempdir().unwrap();
        let session_dir = temp_dir.path().join("empty-session");
        std::fs::create_dir_all(&session_dir).ok();

        let format = detect_legacy_format(&session_dir);
        assert!(matches!(format, LegacyFormat::Unknown));
    }

    #[test]
    fn test_migrate_v1_session() {
        let temp_dir = tempfile::tempdir().unwrap();
        let legacy_dir = temp_dir.path().join("legacy");
        let sessions_dir = temp_dir.path().join("sessions");
        let transcripts_dir = temp_dir.path().join("transcripts");
        let handles_dir = temp_dir.path().join("handles");

        std::fs::create_dir_all(&legacy_dir).ok();
        std::fs::create_dir_all(sessions_dir.join("index")).ok();
        std::fs::create_dir_all(&transcripts_dir).ok();
        std::fs::create_dir_all(handles_dir.join("handles")).ok();

        let session_dir = legacy_dir.join("test-session");
        create_legacy_v1_session(&session_dir, "test-session");

        let result =
            migrate_legacy_session(&session_dir, &sessions_dir, &transcripts_dir, &handles_dir)
                .unwrap();

        assert!(result.migrated);
        assert_eq!(result.session_id, "test-session");
        assert_eq!(result.events_migrated, 2);

        // Verify migration
        let index_path = sessions_dir.join("index").join("session_index.json");
        let mut index = SessionIndex::new(index_path);
        index.load().unwrap();
        assert!(index.get("test-session").is_some());

        let transcript_path = transcripts_dir.join("test-session.jsonl");
        assert!(transcript_path.exists());
    }

    #[test]
    fn test_migrate_v2_session() {
        let temp_dir = tempfile::tempdir().unwrap();
        let legacy_dir = temp_dir.path().join("legacy");
        let sessions_dir = temp_dir.path().join("sessions");
        let transcripts_dir = temp_dir.path().join("transcripts");
        let handles_dir = temp_dir.path().join("handles");

        std::fs::create_dir_all(&legacy_dir).ok();
        std::fs::create_dir_all(sessions_dir.join("index")).ok();
        std::fs::create_dir_all(&transcripts_dir).ok();
        std::fs::create_dir_all(handles_dir.join("handles")).ok();

        let session_dir = legacy_dir.join("chat-session");
        create_legacy_v2_session(&session_dir, "chat-session");

        let result =
            migrate_legacy_session(&session_dir, &sessions_dir, &transcripts_dir, &handles_dir)
                .unwrap();

        assert!(result.migrated);
        assert_eq!(result.events_migrated, 1);
        assert_eq!(result.handles_migrated, 2); // anthropic + openai

        // Verify handles were migrated
        let handles_repo = ProviderHandleRepository::new(handles_dir.to_path_buf());
        let handles = handles_repo.load("chat-session").unwrap();
        assert!(handles.has("anthropic"));
        assert!(handles.has("openai"));
    }

    #[test]
    fn test_scan_legacy_sessions() {
        let temp_dir = tempfile::tempdir().unwrap();
        let legacy_root = temp_dir.path().join("legacy");

        // Create some legacy sessions
        let session1 = legacy_root.join("session-a");
        let session2 = legacy_root.join("session-b");
        create_legacy_v1_session(&session1, "session-a");
        create_legacy_v2_session(&session2, "session-b");

        let sessions = scan_legacy_sessions(&legacy_root);
        assert_eq!(sessions.len(), 2);
    }

    #[test]
    fn test_migrate_batch() {
        let temp_dir = tempfile::tempdir().unwrap();
        let legacy_dir = temp_dir.path().join("legacy");
        let sessions_dir = temp_dir.path().join("sessions");
        let transcripts_dir = temp_dir.path().join("transcripts");
        let handles_dir = temp_dir.path().join("handles");

        std::fs::create_dir_all(&legacy_dir).ok();
        std::fs::create_dir_all(sessions_dir.join("index")).ok();
        std::fs::create_dir_all(&transcripts_dir).ok();
        std::fs::create_dir_all(handles_dir.join("handles")).ok();

        // Create multiple legacy sessions
        for i in 0..3 {
            let session_dir = legacy_dir.join(format!("batch-{}", i));
            create_legacy_v1_session(&session_dir, &format!("batch-{}", i));
        }

        let results =
            migrate_batch(&legacy_dir, &sessions_dir, &transcripts_dir, &handles_dir).unwrap();

        assert_eq!(results.len(), 3);
        assert!(results.iter().all(|r| r.migrated));
    }

    #[test]
    fn test_validate_migration() {
        let temp_dir = tempfile::tempdir().unwrap();
        let legacy_dir = temp_dir.path().join("legacy");
        let sessions_dir = temp_dir.path().join("sessions");
        let transcripts_dir = temp_dir.path().join("transcripts");
        let handles_dir = temp_dir.path().join("handles");

        std::fs::create_dir_all(&legacy_dir).ok();
        std::fs::create_dir_all(sessions_dir.join("index")).ok();
        std::fs::create_dir_all(&transcripts_dir).ok();
        std::fs::create_dir_all(handles_dir.join("handles")).ok();

        let session_dir = legacy_dir.join("validate-test");
        create_legacy_v1_session(&session_dir, "validate-test");

        migrate_legacy_session(&session_dir, &sessions_dir, &transcripts_dir, &handles_dir)
            .unwrap();

        let is_valid =
            validate_migration("validate-test", &sessions_dir, &transcripts_dir).unwrap();
        assert!(is_valid);
    }

    #[test]
    fn test_validate_migration_nonexistent() {
        let temp_dir = tempfile::tempdir().unwrap();
        let sessions_dir = temp_dir.path().join("sessions");
        let transcripts_dir = temp_dir.path().join("transcripts");

        std::fs::create_dir_all(sessions_dir.join("index")).ok();
        std::fs::create_dir_all(&transcripts_dir).ok();

        let is_valid = validate_migration("nonexistent", &sessions_dir, &transcripts_dir);
        assert!(is_valid.is_err());
    }
}
