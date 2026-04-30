//! Message indexing for transcript seeking.
//!
//! Maintains a byte-offset index into transcript JSONL files so that
//! individual messages can be read without replaying all prior events.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::PathBuf;

use crate::error::{Error, Result};
use crate::transcript::TranscriptEvent;

/// A message index entry mapping a zero-based message number to a byte offset
/// in the transcript file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MessageOffset {
    /// Zero-based message index.
    pub message_idx: usize,
    /// Byte offset in the JSONL file where this message line begins.
    pub byte_offset: u64,
    /// Byte length of the JSON line for this message.
    pub line_length: u64,
}

/// Message index for efficient random-access to transcript messages.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageIndex {
    /// Sorted list of message offsets (by message_idx).
    offsets: Vec<MessageOffset>,
    /// Path to the indexed transcript file.
    transcript_path: PathBuf,
}

impl MessageIndex {
    /// Build a new index by scanning the entire transcript file.
    pub fn build(transcript_path: &PathBuf) -> Result<Self> {
        let file = File::open(transcript_path)
            .map_err(|e| Error::State(format!("Failed to open transcript for indexing: {}", e)))?;
        let mut reader = BufReader::new(file);
        let mut offsets = Vec::new();
        let mut message_idx = 0usize;
        let mut buf = Vec::new();

        loop {
            let offset = reader
                .stream_position()
                .map_err(|e| Error::State(format!("Failed to get stream position: {}", e)))?;
            let Some(line) = read_lossy_line(&mut reader, &mut buf)? else {
                break;
            };
            let bytes_read = buf.len();
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<TranscriptEvent>(&line) {
                Ok(event) => {
                    if matches!(event, TranscriptEvent::Message { .. }) {
                        offsets.push(MessageOffset {
                            message_idx,
                            byte_offset: offset,
                            line_length: bytes_read as u64,
                        });
                        message_idx += 1;
                    }
                }
                Err(_) => {
                    // Skip malformed lines
                }
            }
        }

        Ok(Self {
            offsets,
            transcript_path: transcript_path.clone(),
        })
    }

    /// Update an existing index with new events appended after the current end.
    /// For simplicity, this rebuilds the index when new messages are detected.
    pub fn update(&mut self, new_events: &[TranscriptEvent]) -> Result<()> {
        // For simplicity, rebuild if there are new messages
        // This is acceptable since updates typically happen with small batches
        if new_events
            .iter()
            .any(|e| matches!(e, TranscriptEvent::Message { .. }))
        {
            let rebuilt = Self::build(&self.transcript_path)?;
            self.offsets = rebuilt.offsets;
        }
        Ok(())
    }

    /// Get the byte offset for a given message index.
    pub fn get_offset(&self, message_idx: usize) -> Option<MessageOffset> {
        self.offsets
            .iter()
            .find(|o| o.message_idx == message_idx)
            .cloned()
    }

    /// Get a range of message offsets.
    pub fn get_range(&self, start: usize, end: usize) -> Vec<MessageOffset> {
        self.offsets
            .iter()
            .filter(|o| o.message_idx >= start && o.message_idx < end)
            .cloned()
            .collect()
    }

    /// Read a specific message from the transcript without loading all prior messages.
    pub fn read_message(&self, message_idx: usize) -> Result<Option<TranscriptEvent>> {
        if let Some(offset) = self.get_offset(message_idx) {
            let file = File::open(&self.transcript_path)
                .map_err(|e| Error::State(format!("Failed to open transcript: {}", e)))?;
            let mut reader = BufReader::new(file);
            reader.seek(SeekFrom::Start(offset.byte_offset))?;
            let mut buf = Vec::new();
            let Some(line) = read_lossy_line(&mut reader, &mut buf)? else {
                return Ok(None);
            };
            let event = serde_json::from_str::<TranscriptEvent>(&line)
                .map_err(|e| Error::State(format!("Failed to parse message: {}", e)))?;
            Ok(Some(event))
        } else {
            Ok(None)
        }
    }

    /// Read multiple consecutive messages.
    pub fn read_messages(&self, start: usize, count: usize) -> Result<Vec<TranscriptEvent>> {
        let mut events = Vec::new();
        for i in 0..count {
            if let Some(event) = self.read_message(start + i)? {
                events.push(event);
            } else {
                break;
            }
        }
        Ok(events)
    }

    /// Total number of indexed messages.
    pub fn len(&self) -> usize {
        self.offsets.len()
    }

    /// Check if the index is empty.
    pub fn is_empty(&self) -> bool {
        self.offsets.is_empty()
    }

    /// Get the path this index targets.
    pub fn path(&self) -> &PathBuf {
        &self.transcript_path
    }

    /// Save the index to a sidecar file.
    pub fn save(&self, index_path: &PathBuf) -> Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| Error::State(format!("Failed to serialize index: {}", e)))?;
        std::fs::write(index_path, json)
            .map_err(|e| Error::State(format!("Failed to write index file: {}", e)))?;
        Ok(())
    }

    /// Load an index from a sidecar file.
    pub fn load(index_path: &PathBuf) -> Result<Self> {
        let content = std::fs::read_to_string(index_path)
            .map_err(|e| Error::State(format!("Failed to read index file: {}", e)))?;
        serde_json::from_str(&content)
            .map_err(|e| Error::State(format!("Failed to parse index: {}", e)))
    }

    /// Remove entries beyond a certain message index (for compaction).
    pub fn truncate(&mut self, max_message_idx: usize) {
        self.offsets.retain(|o| o.message_idx <= max_message_idx);
    }

    /// Get all message offsets as a slice.
    pub fn offsets(&self) -> &[MessageOffset] {
        &self.offsets
    }

    /// Get message index data for export (message_idx, byte_offset, line_length).
    pub fn index_data(&self) -> Vec<(usize, u64, u64)> {
        self.offsets
            .iter()
            .map(|o| (o.message_idx, o.byte_offset, o.line_length))
            .collect()
    }
}

fn read_lossy_line(reader: &mut BufReader<File>, buf: &mut Vec<u8>) -> Result<Option<String>> {
    buf.clear();
    let bytes_read = reader.read_until(b'\n', buf)?;
    if bytes_read == 0 {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(buf).into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;
    use std::io::Write;
    use tempfile::tempdir;

    fn create_test_transcript(temp_dir: &tempfile::TempDir, events: &[TranscriptEvent]) -> PathBuf {
        let path = temp_dir.path().join("test_transcript.jsonl");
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
        drop(writer);
        path
    }

    fn make_msg(role: &str, content: &str) -> TranscriptEvent {
        TranscriptEvent::message(role, content)
    }

    #[test]
    fn test_message_index_build_empty() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("empty.jsonl");
        std::fs::write(&path, "").ok();

        let index = MessageIndex::build(&path).unwrap();
        assert!(index.is_empty());
        assert_eq!(index.len(), 0);
    }

    #[test]
    fn test_message_index_build_with_messages() {
        let temp_dir = tempdir().unwrap();
        let events = vec![
            make_msg("user", "Hello"),
            make_msg("assistant", "Hi there"),
            make_msg("user", "How are you?"),
        ];
        let path = create_test_transcript(&temp_dir, &events);

        let index = MessageIndex::build(&path).unwrap();
        assert_eq!(index.len(), 3);
        assert_eq!(index.get_offset(0).unwrap().message_idx, 0);
        assert_eq!(index.get_offset(1).unwrap().message_idx, 1);
        assert_eq!(index.get_offset(2).unwrap().message_idx, 2);
    }

    #[test]
    fn test_message_index_read_message() {
        let temp_dir = tempdir().unwrap();
        let events = vec![
            make_msg("user", "First message"),
            make_msg("assistant", "Second message"),
        ];
        let path = create_test_transcript(&temp_dir, &events);

        let index = MessageIndex::build(&path).unwrap();

        let msg0 = index.read_message(0).unwrap().unwrap();
        if let TranscriptEvent::Message { role, content, .. } = msg0 {
            assert_eq!(role, "user");
            assert_eq!(content, "First message");
        } else {
            panic!("expected Message variant");
        }

        let msg1 = index.read_message(1).unwrap().unwrap();
        if let TranscriptEvent::Message { role, content, .. } = msg1 {
            assert_eq!(role, "assistant");
            assert_eq!(content, "Second message");
        } else {
            panic!("expected Message variant");
        }
    }

    #[test]
    fn test_message_index_read_out_of_range() {
        let temp_dir = tempdir().unwrap();
        let events = vec![make_msg("user", "Only one")];
        let path = create_test_transcript(&temp_dir, &events);

        let index = MessageIndex::build(&path).unwrap();
        assert!(index.read_message(5).unwrap().is_none());
    }

    #[test]
    fn test_message_index_read_messages_range() {
        let temp_dir = tempdir().unwrap();
        let events = vec![
            make_msg("user", "Message 0"),
            make_msg("assistant", "Message 1"),
            make_msg("user", "Message 2"),
            make_msg("assistant", "Message 3"),
        ];
        let path = create_test_transcript(&temp_dir, &events);

        let index = MessageIndex::build(&path).unwrap();
        let msgs = index.read_messages(1, 2).unwrap();

        assert_eq!(msgs.len(), 2);
        if let TranscriptEvent::Message { content, .. } = &msgs[0] {
            assert_eq!(content, "Message 1");
        }
        if let TranscriptEvent::Message { content, .. } = &msgs[1] {
            assert_eq!(content, "Message 2");
        }
    }

    #[test]
    fn test_message_index_save_load() {
        let temp_dir = tempdir().unwrap();
        let events = vec![make_msg("user", "Test")];
        let path = create_test_transcript(&temp_dir, &events);

        let index = MessageIndex::build(&path).unwrap();
        let index_path = temp_dir.path().join("index.json");
        index.save(&index_path).unwrap();

        let loaded = MessageIndex::load(&index_path).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded.get_offset(0).unwrap().message_idx, 0);
    }

    #[test]
    fn test_message_index_skips_non_message_events() {
        let temp_dir = tempdir().unwrap();
        let events = vec![
            make_msg("user", "First"),
            TranscriptEvent::usage(100, 50, 150),
            make_msg("assistant", "Second"),
        ];
        let path = create_test_transcript(&temp_dir, &events);

        let index = MessageIndex::build(&path).unwrap();
        assert_eq!(index.len(), 2);
        assert_eq!(index.get_offset(0).unwrap().message_idx, 0);
        assert_eq!(index.get_offset(1).unwrap().message_idx, 1);
    }

    #[test]
    fn test_message_index_get_range() {
        let temp_dir = tempdir().unwrap();
        let events = vec![
            make_msg("user", "M0"),
            make_msg("assistant", "M1"),
            make_msg("user", "M2"),
            make_msg("assistant", "M3"),
            make_msg("user", "M4"),
        ];
        let path = create_test_transcript(&temp_dir, &events);

        let index = MessageIndex::build(&path).unwrap();
        let range = index.get_range(1, 4);

        assert_eq!(range.len(), 3);
        assert_eq!(range[0].message_idx, 1);
        assert_eq!(range[1].message_idx, 2);
        assert_eq!(range[2].message_idx, 3);
    }

    #[test]
    fn test_message_index_truncate() {
        let temp_dir = tempdir().unwrap();
        let events = vec![
            make_msg("user", "M0"),
            make_msg("assistant", "M1"),
            make_msg("user", "M2"),
        ];
        let path = create_test_transcript(&temp_dir, &events);

        let mut index = MessageIndex::build(&path).unwrap();
        index.truncate(1);

        assert_eq!(index.len(), 2);
        assert!(index.get_offset(2).is_none());
        assert!(index.get_offset(1).is_some());
    }

    #[test]
    fn test_message_index_path() {
        let temp_dir = tempdir().unwrap();
        let events = vec![make_msg("user", "Test")];
        let path = create_test_transcript(&temp_dir, &events);

        let index = MessageIndex::build(&path).unwrap();
        assert_eq!(index.path(), &path);
    }

    #[test]
    fn test_message_index_tolerates_invalid_utf8_lines() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("invalid_utf8.jsonl");
        let valid_first = serde_json::to_string(&make_msg("user", "Before invalid")).unwrap();
        let valid_last = serde_json::to_string(&make_msg("assistant", "After invalid")).unwrap();

        let mut bytes = Vec::new();
        bytes.extend_from_slice(valid_first.as_bytes());
        bytes.push(b'\n');
        // Valid JSON wrapper containing raw invalid UTF-8 bytes inside content.
        bytes.extend_from_slice(
            br#"{"type":"message","timestamp":"2024-01-01T00:00:00Z","role":"assistant","content":"bad "#,
        );
        bytes.extend_from_slice(&[0xff, 0xfe]);
        bytes.extend_from_slice(br#" bytes"}"#);
        bytes.push(b'\n');
        bytes.extend_from_slice(valid_last.as_bytes());
        bytes.push(b'\n');
        std::fs::write(&path, bytes).unwrap();

        let index = MessageIndex::build(&path).expect("build should tolerate invalid UTF-8");
        assert_eq!(index.len(), 3);

        let middle = index
            .read_message(1)
            .expect("read_message should tolerate invalid UTF-8")
            .expect("middle message should exist");
        if let TranscriptEvent::Message { content, .. } = middle {
            assert!(content.starts_with("bad "));
            assert!(content.ends_with(" bytes"));
            assert!(content.contains('\u{FFFD}'));
        } else {
            panic!("expected Message variant");
        }

        let last = index.read_message(2).unwrap().unwrap();
        if let TranscriptEvent::Message { content, .. } = last {
            assert_eq!(content, "After invalid");
        } else {
            panic!("expected Message variant");
        }
    }
}
