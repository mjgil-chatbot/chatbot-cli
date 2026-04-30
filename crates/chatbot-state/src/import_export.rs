//! Session import/export functionality.
//!
//! Provides serialization and deserialization of session data for backup,
//! migration, and transfer purposes.

use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::message_index::MessageIndex;
use crate::provider_handles::ProviderHandleMap;
use crate::session_index::SessionIndexEntry;
use crate::transcript::{TranscriptEvent, TranscriptStore};

/// Exported session bundle containing all session data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionExport {
    /// Version of the export format.
    pub version: String,
    /// Session index entry.
    pub session: SessionIndexEntry,
    /// Transcript events.
    pub transcript: Vec<TranscriptEvent>,
    /// Provider handle map.
    pub handles: ProviderHandleMap,
    /// Message index for the transcript.
    pub message_index: Vec<(usize, u64, u64)>, // (message_idx, byte_offset, line_length)
}

/// Result of an import operation.
#[derive(Debug)]
pub struct ImportResult {
    pub session_id: String,
    pub events_imported: usize,
    pub handles_imported: usize,
}

/// Export a session to a portable file format.
pub fn export_session(
    export_path: &PathBuf,
    session_entry: &SessionIndexEntry,
    transcript_path: &PathBuf,
    handles: &ProviderHandleMap,
) -> Result<()> {
    // Load transcript events
    let store = TranscriptStore::new(transcript_path.clone())?;
    let events = store.read_all()?;

    // Build message index
    let index = MessageIndex::build(transcript_path)?;
    let index_data = index.index_data();

    // Create export bundle
    let export = SessionExport {
        version: "1.0".to_string(),
        session: session_entry.clone(),
        transcript: events,
        handles: handles.clone(),
        message_index: index_data,
    };

    // Write to file
    let file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(export_path)
        .map_err(|e| Error::State(format!("Failed to create export file: {}", e)))?;
    let mut writer = BufWriter::new(file);
    let json = serde_json::to_string_pretty(&export)
        .map_err(|e| Error::State(format!("Failed to serialize export: {}", e)))?;
    writer
        .write_all(json.as_bytes())
        .map_err(|e| Error::State(format!("Failed to write export: {}", e)))?;
    writer
        .flush()
        .map_err(|e| Error::State(format!("Failed to flush export: {}", e)))?;

    Ok(())
}

/// Import a session from an exported file.
pub fn import_session(
    export_path: &Path,
    sessions_dir: &Path,
    transcript_dir: &Path,
    handles_dir: &Path,
) -> Result<ImportResult> {
    // Read export file
    let file = File::open(export_path)
        .map_err(|e| Error::State(format!("Failed to open export file: {}", e)))?;
    let mut reader = BufReader::new(file);
    let mut content = String::new();
    reader
        .read_to_string(&mut content)
        .map_err(|e| Error::State(format!("Failed to read export: {}", e)))?;

    // Parse export bundle
    let export: SessionExport = serde_json::from_str(&content)
        .map_err(|e| Error::State(format!("Failed to parse export: {}", e)))?;

    let session_id = export.session.session_id.clone();

    // Create session index entry
    let index_path = sessions_dir.join("index");
    let mut index = crate::session_index::SessionIndex::new(index_path);
    index.upsert(export.session.clone());
    index.save()?;

    // Write transcript
    let transcript_path = transcript_dir.join(format!("{}.jsonl", session_id));
    if let Some(parent) = transcript_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let store = TranscriptStore::new(transcript_path)?;
    store.open()?;
    for event in &export.transcript {
        store.append(event)?;
    }

    // Save handles
    let handles_path = handles_dir
        .join("handles")
        .join(format!("{}.json", session_id));
    if let Some(parent) = handles_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let json = serde_json::to_string_pretty(&export.handles)
        .map_err(|e| Error::State(format!("Failed to serialize handles: {}", e)))?;
    std::fs::write(&handles_path, json)
        .map_err(|e| Error::State(format!("Failed to write handles: {}", e)))?;

    Ok(ImportResult {
        session_id,
        events_imported: export.transcript.len(),
        handles_imported: export.handles.len(),
    })
}

/// List sessions available for export in a directory.
pub fn list_exports(export_dir: &PathBuf) -> Result<Vec<String>> {
    if !export_dir.exists() {
        return Ok(Vec::new());
    }
    let mut exports = Vec::new();
    for entry in std::fs::read_dir(export_dir)
        .map_err(|e| Error::State(format!("Failed to read export dir: {}", e)))?
    {
        let entry =
            entry.map_err(|e| Error::State(format!("Failed to read export entry: {}", e)))?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("json") {
            if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                exports.push(name.to_string());
            }
        }
    }
    exports.sort();
    Ok(exports)
}

/// Delete an exported session file.
pub fn delete_export(export_dir: &Path, session_id: &str) -> Result<()> {
    let path = export_dir.join(format!("{}.json", session_id));
    if path.exists() {
        std::fs::remove_file(&path)
            .map_err(|e| Error::State(format!("Failed to delete export: {}", e)))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SessionStatus;
    use std::fs::OpenOptions;
    use std::path::Path;

    fn create_test_transcript(dir: &Path, session_id: &str, events: &[TranscriptEvent]) {
        let path = dir.join(format!("{}.jsonl", session_id));
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&path)
            .unwrap();
        let mut writer = std::io::BufWriter::new(file);
        for event in events {
            let json = serde_json::to_string(event).unwrap();
            writeln!(writer, "{}", json).unwrap();
        }
    }

    fn make_entry(session_id: &str) -> SessionIndexEntry {
        SessionIndexEntry {
            session_id: session_id.to_string(),
            workspace: Some(PathBuf::from("/workspace")),
            title: format!("Test Session {}", session_id),
            timestamp: chrono::Utc::now(),
            last_activity: chrono::Utc::now(),
            model: Some("gpt-4".to_string()),
            provider: Some("openai".to_string()),
            status: SessionStatus::Active,
            tags: vec!["test".to_string()],
            message_count: 2,
            tool_call_count: 0,
        }
    }

    #[test]
    fn test_export_import_roundtrip() {
        let temp_dir = tempfile::tempdir().unwrap();
        let sessions_dir = temp_dir.path().join("sessions");
        let transcript_dir = temp_dir.path().join("transcripts");
        let handles_dir = temp_dir.path().join("handles");
        let export_dir = temp_dir.path().join("exports");

        std::fs::create_dir_all(sessions_dir.join("index")).ok();
        std::fs::create_dir_all(&transcript_dir).ok();
        std::fs::create_dir_all(handles_dir.join("handles")).ok();
        std::fs::create_dir_all(&export_dir).ok();

        // Create test data
        let session_id = "test-session";
        let entry = make_entry(session_id);
        let events = vec![
            TranscriptEvent::message("user", "Hello"),
            TranscriptEvent::message("assistant", "Hi there"),
        ];
        create_test_transcript(&transcript_dir, session_id, &events);

        let mut handles = ProviderHandleMap::new();
        handles.set("openai".to_string(), "sess_abc".to_string());

        // Export
        let export_path = export_dir.join(format!("{}.json", session_id));
        export_session(
            &export_path,
            &entry,
            &transcript_dir.join(format!("{}.jsonl", session_id)),
            &handles,
        )
        .unwrap();

        // Verify export file exists
        assert!(export_path.exists());

        // Import to new location
        let sessions_dir2 = temp_dir.path().join("sessions2");
        let transcript_dir2 = temp_dir.path().join("transcripts2");
        let handles_dir2 = temp_dir.path().join("handles2");
        std::fs::create_dir_all(sessions_dir2.join("index")).ok();
        std::fs::create_dir_all(&transcript_dir2).ok();
        std::fs::create_dir_all(handles_dir2.join("handles")).ok();

        let result = import_session(
            &export_path,
            &sessions_dir2,
            &transcript_dir2,
            &handles_dir2,
        )
        .unwrap();

        assert_eq!(result.session_id, session_id);
        assert_eq!(result.events_imported, 2);
        assert_eq!(result.handles_imported, 1);

        // Verify imported session
        let index_path = sessions_dir2.join("index").join("session_index.json");
        let content = std::fs::read_to_string(&index_path).unwrap();
        assert!(content.contains(session_id));

        // Verify imported transcript
        let imported_transcript = transcript_dir2.join(format!("{}.jsonl", session_id));
        let store = TranscriptStore::new(imported_transcript).unwrap();
        let imported_events = store.read_all().unwrap();
        assert_eq!(imported_events.len(), 2);
    }

    #[test]
    fn test_list_exports() {
        let temp_dir = tempfile::tempdir().unwrap();
        let export_dir = temp_dir.path().join("exports");
        std::fs::create_dir_all(&export_dir).ok();

        // No exports yet
        assert!(list_exports(&export_dir).unwrap().is_empty());

        // Create some export files
        std::fs::write(export_dir.join("session-1.json"), "{}").unwrap();
        std::fs::write(export_dir.join("session-2.json"), "{}").unwrap();

        let exports = list_exports(&export_dir).unwrap();
        assert_eq!(exports.len(), 2);
        assert!(exports.contains(&"session-1".to_string()));
        assert!(exports.contains(&"session-2".to_string()));
    }

    #[test]
    fn test_delete_export() {
        let temp_dir = tempfile::tempdir().unwrap();
        let export_dir = temp_dir.path().join("exports");
        std::fs::create_dir_all(&export_dir).ok();

        std::fs::write(export_dir.join("session-1.json"), "{}").unwrap();
        assert!(export_dir.join("session-1.json").exists());

        delete_export(&export_dir, "session-1").unwrap();
        assert!(!export_dir.join("session-1.json").exists());
    }

    #[test]
    fn test_delete_export_nonexistent() {
        let temp_dir = tempfile::tempdir().unwrap();
        let export_dir = temp_dir.path().join("exports");
        std::fs::create_dir_all(&export_dir).ok();

        // Deleting non-existent should not error
        delete_export(&export_dir, "nonexistent").unwrap();
    }
}
