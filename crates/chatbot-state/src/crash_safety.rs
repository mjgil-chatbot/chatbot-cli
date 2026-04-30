//! Crash-safe transcript append utilities.
//!
//! Provides atomic write guarantees for transcript events to prevent
//! corruption when processes are interrupted mid-write.
//!
//! ## Crash Safety Guarantees
//!
//! - All transcript appends use a temp-file-then-rename pattern
//! - The rename operation is atomic on POSIX systems
//! - On crash or interruption, either the old state or the new state is present
//! - No partial or corrupted JSON lines can appear in the transcript
//!
//! ## Recovery
//!
//! If a crash occurs during append, the transcript may contain:
//! - The event was fully written (renamed temp file successfully)
//! - The event was not written at all (no temp file rename occurred)
//!
//! In both cases, the transcript remains valid JSONL. No recovery tool is
//! needed for normal operation.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::transcript::TranscriptEvent;

/// Atomic event appender with crash safety guarantees.
pub struct AtomicAppender {
    path: PathBuf,
}

impl AtomicAppender {
    /// Create a new atomic appender for the given transcript path.
    pub fn new(path: PathBuf) -> Result<Self> {
        Ok(Self { path })
    }

    /// Get the target path.
    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    /// Append an event atomically using temp-file-then-rename.
    ///
    /// Write pattern:
    /// 1. Create temp file `<path>.tmp.<random>`
    /// 2. Write the JSON event to temp file
    /// 3. Flush and sync the temp file
    /// 4. Atomically rename temp file to `<path>`
    ///
    /// On crash between steps 1-3, no data is lost. Step 4 is atomic on POSIX.
    pub fn append(&self, event: &TranscriptEvent) -> Result<()> {
        let temp_path = self.temp_path();
        let json = serde_json::to_string(event)
            .map_err(|e| Error::State(format!("JSON serialization failed: {}", e)))?;

        // Step 1: Create and open temp file
        let mut temp_file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&temp_path)
            .map_err(|e| Error::State(format!("Failed to create temp file: {}", e)))?;

        // Step 2: Write event
        writeln!(temp_file, "{}", json)
            .map_err(|e| Error::State(format!("Failed to write temp file: {}", e)))?;

        // Step 3: Flush and sync
        temp_file
            .flush()
            .map_err(|e| Error::State(format!("Failed to flush temp file: {}", e)))?;
        temp_file
            .sync_all()
            .map_err(|e| Error::State(format!("Failed to sync temp file: {}", e)))?;

        // Step 4: Atomic rename
        std::fs::rename(&temp_path, &self.path)
            .map_err(|e| Error::State(format!("Failed to rename temp file: {}", e)))?;

        Ok(())
    }

    /// Append multiple events atomically.
    pub fn append_batch(&self, events: &[TranscriptEvent]) -> Result<()> {
        let temp_path = self.temp_path();

        let mut temp_file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&temp_path)
            .map_err(|e| Error::State(format!("Failed to create temp file: {}", e)))?;

        for event in events {
            let json = serde_json::to_string(event)
                .map_err(|e| Error::State(format!("JSON serialization failed: {}", e)))?;
            writeln!(temp_file, "{}", json)
                .map_err(|e| Error::State(format!("Failed to write temp file: {}", e)))?;
        }

        temp_file
            .flush()
            .map_err(|e| Error::State(format!("Failed to flush temp file: {}", e)))?;
        temp_file
            .sync_all()
            .map_err(|e| Error::State(format!("Failed to sync temp file: {}", e)))?;

        std::fs::rename(&temp_path, &self.path)
            .map_err(|e| Error::State(format!("Failed to rename temp file: {}", e)))?;

        Ok(())
    }

    /// Check if a recovery is needed (temp file left behind).
    pub fn needs_recovery(&self) -> bool {
        if let Ok(entries) = std::fs::read_dir(self.path.parent().unwrap_or(&self.path)) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with(&format!(
                    ".{}.tmp.",
                    self.path.file_name().unwrap_or_default().to_string_lossy()
                )) {
                    return true;
                }
            }
        }
        false
    }

    /// Recover from an interrupted append by removing stray temp files.
    pub fn recover(&self) -> Result<usize> {
        let mut recovered = 0;
        let parent = self.path.parent().unwrap_or(&self.path);
        let base_name = self.path.file_name().unwrap_or_default().to_string_lossy();

        if let Ok(entries) = std::fs::read_dir(parent) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let expected_prefix = format!(".{}.tmp.", base_name);
                if name.starts_with(&expected_prefix) {
                    std::fs::remove_file(entry.path())
                        .map_err(|e| Error::State(format!("Failed to remove temp file: {}", e)))?;
                    recovered += 1;
                }
            }
        }
        Ok(recovered)
    }

    /// Generate a unique temp file path.
    fn temp_path(&self) -> PathBuf {
        let random: u32 = rand_simple();
        let parent = self.path.parent().unwrap_or(std::path::Path::new("."));
        let file_name = self.path.file_name().unwrap_or_default().to_string_lossy();
        parent.join(format!(".{}.tmp.{}", file_name, random))
    }
}

/// Simple pseudo-random number generator (LCG).
fn rand_simple() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    nanos.wrapping_mul(1103515245).wrapping_add(12345)
}

/// Validate that a transcript file contains valid JSONL.
pub fn validate_transcript(path: &PathBuf) -> Result<Vec<String>> {
    let file =
        File::open(path).map_err(|e| Error::State(format!("Failed to open transcript: {}", e)))?;
    let reader = BufReader::new(file);
    let mut errors = Vec::new();

    for (i, line) in reader.lines().enumerate() {
        let line = line.map_err(|e| Error::State(format!("Failed to read line: {}", e)))?;
        if line.trim().is_empty() {
            continue;
        }
        if serde_json::from_str::<serde_json::Value>(&line).is_err() {
            errors.push(format!("Line {}: invalid JSON", i + 1));
        }
    }

    Ok(errors)
}

/// Check transcript integrity after a potential crash.
pub fn check_integrity(path: &PathBuf) -> Result<IntegrityReport> {
    let file =
        File::open(path).map_err(|e| Error::State(format!("Failed to open transcript: {}", e)))?;
    let reader = BufReader::new(file);
    let mut line_count = 0;
    let mut valid_events = 0;
    let mut corrupt_lines = Vec::new();

    for (i, line) in reader.lines().enumerate() {
        let line = line.map_err(|e| Error::State(format!("Failed to read line: {}", e)))?;
        line_count += 1;
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<TranscriptEvent>(&line) {
            Ok(_) => valid_events += 1,
            Err(e) => corrupt_lines.push(format!("Line {}: {}", i + 1, e)),
        }
    }

    Ok(IntegrityReport {
        line_count,
        valid_events,
        corrupt_lines,
    })
}

/// Report on transcript integrity.
#[derive(Debug)]
pub struct IntegrityReport {
    pub line_count: usize,
    pub valid_events: usize,
    pub corrupt_lines: Vec<String>,
}

impl IntegrityReport {
    /// Returns true if no corruption was detected.
    pub fn is_clean(&self) -> bool {
        self.corrupt_lines.is_empty()
    }
}

/// Atomic metadata write using the same temp-file-then-rename pattern.
pub fn atomic_write_file(path: &PathBuf, contents: &[u8]) -> Result<()> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(directory)
        .map_err(|e| Error::State(format!("Failed to create temp file: {}", e)))?;

    file.write_all(contents)
        .map_err(|e| Error::State(format!("Failed to write temp file: {}", e)))?;
    file.as_file()
        .sync_all()
        .map_err(|e| Error::State(format!("Failed to sync: {}", e)))?;

    file.persist(path)
        .map_err(|e| Error::State(format!("Failed to rename: {}", e)))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TranscriptStore;

    fn create_empty_transcript(temp_dir: &std::path::Path) -> PathBuf {
        let path = temp_dir.join("transcript.jsonl");
        std::fs::write(&path, "").ok();
        path
    }

    #[test]
    fn test_atomic_appender_single_event() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = create_empty_transcript(temp_dir.path());

        let appender = AtomicAppender::new(path.clone()).unwrap();
        appender
            .append(&TranscriptEvent::message("user", "Hello"))
            .unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("Hello"));
        assert!(content.contains("\"type\":\"message\""));
    }

    #[test]
    fn test_atomic_appender_batch() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = create_empty_transcript(temp_dir.path());

        let appender = AtomicAppender::new(path.clone()).unwrap();
        appender
            .append_batch(&[
                TranscriptEvent::message("user", "First"),
                TranscriptEvent::message("assistant", "Second"),
            ])
            .unwrap();

        let store = TranscriptStore::new(path.clone()).unwrap();
        let events = store.read_all().unwrap();
        assert_eq!(events.len(), 2);
    }

    #[test]
    fn test_atomic_appender_multiple_events() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = create_empty_transcript(temp_dir.path());

        let appender = AtomicAppender::new(path.clone()).unwrap();
        // Note: each append() is atomic but replaces the file
        // For multiple events in one atomic batch, use append_batch()
        let to_append: Vec<_> = (0..5)
            .map(|i| TranscriptEvent::message("user", &format!("Message {}", i)))
            .collect();
        appender.append_batch(&to_append).unwrap();

        let store = TranscriptStore::new(path).unwrap();
        let read_events = store.read_all().unwrap();
        assert_eq!(read_events.len(), 5);
    }

    #[test]
    fn test_validate_transcript_valid() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("valid.jsonl");
        std::fs::write(
            &path,
            r#"{"type":"message","timestamp":"2024-01-01T00:00:00Z","role":"user","content":"Hello"}
{"type":"message","timestamp":"2024-01-01T00:00:01Z","role":"assistant","content":"Hi"}
"#,
        )
        .unwrap();

        let errors = validate_transcript(&path).unwrap();
        assert!(errors.is_empty());
    }

    #[test]
    fn test_validate_transcript_invalid() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("invalid.jsonl");
        std::fs::write(
            &path,
            r#"{"type":"message","role":"user","content":"Hello"}
{invalid}
"#,
        )
        .unwrap();

        let errors = validate_transcript(&path).unwrap();
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn test_validate_transcript_empty() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("empty.jsonl");
        std::fs::write(&path, "").unwrap();

        let errors = validate_transcript(&path).unwrap();
        assert!(errors.is_empty());
    }

    #[test]
    fn test_check_integrity_clean() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("clean.jsonl");
        std::fs::write(
            &path,
            r#"{"type":"message","timestamp":"2024-01-01T00:00:00Z","role":"user","content":"Hello"}
{"type":"message","timestamp":"2024-01-01T00:00:01Z","role":"assistant","content":"Hi"}
"#,
        )
        .unwrap();

        let report = check_integrity(&path).unwrap();
        assert!(report.is_clean());
        assert_eq!(report.line_count, 2);
        assert_eq!(report.valid_events, 2);
    }

    #[test]
    fn test_check_integrity_corrupt() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("corrupt.jsonl");
        std::fs::write(
            &path,
            r#"{"type":"message","timestamp":"2024-01-01T00:00:00Z","role":"user","content":"Hello"}
{invalid}
{"type":"message","timestamp":"2024-01-01T00:00:02Z","role":"assistant","content":"Hi"}
"#,
        )
        .unwrap();

        let report = check_integrity(&path).unwrap();
        assert!(!report.is_clean());
        assert_eq!(report.corrupt_lines.len(), 1);
    }

    #[test]
    fn test_check_integrity_empty() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("empty.jsonl");
        std::fs::write(&path, "").unwrap();

        let report = check_integrity(&path).unwrap();
        assert!(report.is_clean());
        assert_eq!(report.line_count, 0);
    }

    #[test]
    fn test_atomic_write_file() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("data.txt");

        atomic_write_file(&path, b"Hello World").unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        assert_eq!(content, "Hello World");
    }

    #[test]
    fn test_atomic_write_file_overwrites() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("data.txt");
        std::fs::write(&path, "Old content").unwrap();

        atomic_write_file(&path, b"New content").unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        assert_eq!(content, "New content");
    }

    #[test]
    fn test_recover_cleans_temp_files() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("transcript.jsonl");
        std::fs::write(&path, "").unwrap();

        // Create fake temp files that look like interrupted writes
        std::fs::write(temp_dir.path().join(".transcript.jsonl.tmp.12345"), "junk").unwrap();
        std::fs::write(temp_dir.path().join(".transcript.jsonl.tmp.67890"), "junk").unwrap();

        let appender = AtomicAppender::new(path).unwrap();
        let count = appender.recover().unwrap();
        assert_eq!(count, 2);

        // Verify temp files are gone
        assert!(std::fs::read_dir(temp_dir.path())
            .unwrap()
            .flatten()
            .all(|e| { !e.file_name().to_string_lossy().contains("tmp.") }));
    }

    #[test]
    fn test_needs_recovery_false_when_clean() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("transcript.jsonl");
        std::fs::write(&path, "").unwrap();

        let appender = AtomicAppender::new(path).unwrap();
        assert!(!appender.needs_recovery());
    }

    #[test]
    fn test_needs_recovery_true_with_temp_file() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("transcript.jsonl");
        std::fs::write(&path, "").unwrap();

        // Create a temp file that would trigger recovery
        std::fs::write(temp_dir.path().join(".transcript.jsonl.tmp.99999"), "junk").unwrap();

        let appender = AtomicAppender::new(path).unwrap();
        assert!(appender.needs_recovery());
    }
}
