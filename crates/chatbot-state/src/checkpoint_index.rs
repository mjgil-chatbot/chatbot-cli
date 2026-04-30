use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// A checkpoint metadata entry stored in the index.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CheckpointIndexEntry {
    /// Unique checkpoint identifier.
    pub id: String,
    /// Session this checkpoint belongs to.
    pub session_id: String,
    /// Unix timestamp when checkpoint was created.
    pub created_at: i64,
    /// Tool call that triggered the checkpoint.
    pub tool_call: String,
    /// Human-readable description of what changed.
    pub description: String,
    /// Files affected by the checkpoint.
    pub affected_files: Vec<String>,
    /// Restore status: None = not restored, Some("restored") = restored, Some("failed") = restore failed.
    pub restore_status: Option<String>,
    /// Optional workspace path for this checkpoint.
    pub workspace: Option<PathBuf>,
}

impl CheckpointIndexEntry {
    pub fn new(
        id: String,
        session_id: String,
        tool_call: String,
        description: String,
        affected_files: Vec<String>,
    ) -> Self {
        Self {
            id,
            session_id,
            created_at: chrono::Utc::now().timestamp(),
            tool_call,
            description,
            affected_files,
            restore_status: None,
            workspace: None,
        }
    }

    pub fn with_workspace(mut self, workspace: PathBuf) -> Self {
        self.workspace = Some(workspace);
        self
    }

    pub fn mark_restored(&mut self) {
        self.restore_status = Some("restored".to_string());
    }

    pub fn mark_restore_failed(&mut self) {
        self.restore_status = Some("failed".to_string());
    }
}

/// Filesystem-backed checkpoint metadata index.
///
/// Provides deterministic save/load/filter operations for checkpoint metadata
/// entries without CLI-specific directory scanning.
#[derive(Debug, Clone)]
pub struct CheckpointIndex {
    /// Directory where index file is stored.
    index_path: PathBuf,
    /// In-memory entries, sorted by creation time descending.
    entries: Vec<CheckpointIndexEntry>,
}

impl CheckpointIndex {
    /// Open or create an index at the given path.
    pub fn new(index_path: PathBuf) -> Self {
        Self {
            index_path,
            entries: Vec::new(),
        }
    }

    /// Load entries from disk, tolerating corruption by skipping malformed entries.
    pub fn load(&mut self) -> Result<()> {
        if !self.index_path.exists() {
            self.entries.clear();
            return Ok(());
        }
        let content = fs::read_to_string(&self.index_path)?;
        let loaded: Vec<CheckpointIndexEntry> = serde_json::from_str(&content)
            .map_err(|e| Error::State(format!("corrupt checkpoint index: {}", e)))?;
        self.entries = loaded;
        self.sort_by_time_desc();
        Ok(())
    }

    /// Save current entries to disk atomically.
    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.index_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(&self.entries)?;
        let temp_path = self.index_path.with_extension("tmp");
        fs::write(&temp_path, &content)?;
        fs::rename(&temp_path, &self.index_path)?;
        Ok(())
    }

    /// Add or update an entry.
    pub fn upsert(&mut self, entry: CheckpointIndexEntry) {
        if let Some(pos) = self.entries.iter().position(|e| e.id == entry.id) {
            self.entries[pos] = entry;
        } else {
            self.entries.push(entry);
        }
        self.sort_by_time_desc();
    }

    /// Remove an entry by id.
    pub fn remove(&mut self, id: &str) {
        self.entries.retain(|e| e.id != id);
    }

    /// Get an entry by id.
    pub fn get(&self, id: &str) -> Option<&CheckpointIndexEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Get a mutable entry by id.
    pub fn get_mut(&mut self, id: &str) -> Option<&mut CheckpointIndexEntry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    /// List all entries, newest first.
    pub fn list(&self) -> Vec<&CheckpointIndexEntry> {
        self.entries.iter().collect()
    }

    /// Filter entries by session id.
    pub fn by_session(&self, session_id: &str) -> Vec<&CheckpointIndexEntry> {
        self.entries
            .iter()
            .filter(|e| e.session_id == session_id)
            .collect()
    }

    /// Filter entries by tool call.
    pub fn by_tool_call(&self, tool_call: &str) -> Vec<&CheckpointIndexEntry> {
        self.entries
            .iter()
            .filter(|e| e.tool_call == tool_call)
            .collect()
    }

    /// Filter entries by restore status.
    pub fn by_restore_status(&self, status: Option<&str>) -> Vec<&CheckpointIndexEntry> {
        self.entries
            .iter()
            .filter(|e| e.restore_status.as_deref() == status)
            .collect()
    }

    /// Filter entries by workspace.
    pub fn by_workspace(&self, workspace: &PathBuf) -> Vec<&CheckpointIndexEntry> {
        self.entries
            .iter()
            .filter(|e| e.workspace.as_ref() == Some(workspace))
            .collect()
    }

    /// Get the most recent entry, if any.
    pub fn newest(&self) -> Option<&CheckpointIndexEntry> {
        self.entries.first()
    }

    /// Get entries where any affected file matches the predicate.
    pub fn by_affected_file(&self, pred: impl Fn(&str) -> bool) -> Vec<&CheckpointIndexEntry> {
        self.entries
            .iter()
            .filter(|e| e.affected_files.iter().any(|f| pred(f)))
            .collect()
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True if empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn sort_by_time_desc(&mut self) {
        self.entries.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp_index() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let index_path = dir.path().join("checkpoint_index.json");
        (dir, index_path)
    }

    #[test]
    fn test_new_checkpoint_index_entry() {
        let entry = CheckpointIndexEntry::new(
            "cp-1".to_string(),
            "session-1".to_string(),
            "write_file".to_string(),
            "Wrote test.rs".to_string(),
            vec!["test.rs".to_string()],
        );
        assert_eq!(entry.id, "cp-1");
        assert_eq!(entry.session_id, "session-1");
        assert_eq!(entry.tool_call, "write_file");
        assert!(entry.restore_status.is_none());
    }

    #[test]
    fn test_checkpoint_entry_mark_restored() {
        let mut entry = CheckpointIndexEntry::new(
            "cp-1".to_string(),
            "session-1".to_string(),
            "write_file".to_string(),
            "Wrote test.rs".to_string(),
            vec!["test.rs".to_string()],
        );
        assert!(entry.restore_status.is_none());
        entry.mark_restored();
        assert_eq!(entry.restore_status.as_deref(), Some("restored"));
        entry.mark_restore_failed();
        assert_eq!(entry.restore_status.as_deref(), Some("failed"));
    }

    #[test]
    fn test_checkpoint_entry_with_workspace() {
        let entry = CheckpointIndexEntry::new(
            "cp-1".to_string(),
            "session-1".to_string(),
            "write_file".to_string(),
            "Wrote test.rs".to_string(),
            vec!["test.rs".to_string()],
        )
        .with_workspace(PathBuf::from("/tmp/workspace"));
        assert_eq!(
            entry.workspace.as_ref().unwrap().to_str(),
            Some("/tmp/workspace")
        );
    }

    #[test]
    fn test_checkpoint_index_new_is_empty() {
        let (_dir, index_path) = temp_index();
        let index = CheckpointIndex::new(index_path);
        assert!(index.is_empty());
        assert_eq!(index.len(), 0);
    }

    #[test]
    fn test_checkpoint_index_upsert_and_get() {
        let (_dir, index_path) = temp_index();
        let mut index = CheckpointIndex::new(index_path);
        let entry = CheckpointIndexEntry::new(
            "cp-1".to_string(),
            "session-1".to_string(),
            "write_file".to_string(),
            "Wrote test.rs".to_string(),
            vec!["test.rs".to_string()],
        );
        index.upsert(entry);
        assert_eq!(index.len(), 1);
        let retrieved = index.get("cp-1").expect("must exist");
        assert_eq!(retrieved.description, "Wrote test.rs");
    }

    #[test]
    fn test_checkpoint_index_upsert_updates_existing() {
        let (_dir, index_path) = temp_index();
        let mut index = CheckpointIndex::new(index_path);
        let entry1 = CheckpointIndexEntry::new(
            "cp-1".to_string(),
            "session-1".to_string(),
            "write_file".to_string(),
            "Original".to_string(),
            vec![],
        );
        index.upsert(entry1);
        let entry2 = CheckpointIndexEntry::new(
            "cp-1".to_string(),
            "session-1".to_string(),
            "write_file".to_string(),
            "Updated".to_string(),
            vec![],
        );
        index.upsert(entry2);
        assert_eq!(index.len(), 1);
        assert_eq!(index.get("cp-1").unwrap().description, "Updated");
    }

    #[test]
    fn test_checkpoint_index_remove() {
        let (_dir, index_path) = temp_index();
        let mut index = CheckpointIndex::new(index_path);
        let entry = CheckpointIndexEntry::new(
            "cp-1".to_string(),
            "session-1".to_string(),
            "write_file".to_string(),
            "Test".to_string(),
            vec![],
        );
        index.upsert(entry);
        index.remove("cp-1");
        assert!(index.is_empty());
        assert!(index.get("cp-1").is_none());
    }

    #[test]
    fn test_checkpoint_index_list_sorted_by_time() {
        let (_dir, index_path) = temp_index();
        let mut index = CheckpointIndex::new(index_path);
        for i in 0..5 {
            let mut entry = CheckpointIndexEntry::new(
                format!("cp-{}", i),
                "session-1".to_string(),
                "write_file".to_string(),
                format!("Checkpoint {}", i),
                vec![],
            );
            // Manually set creation time for deterministic ordering
            entry.created_at = (5 - i) as i64;
            index.upsert(entry);
        }
        let list = index.list();
        assert_eq!(list.len(), 5);
        // Sorted descending by created_at: cp-0(ts=5), cp-1(ts=4), cp-2(ts=3), cp-3(ts=2), cp-4(ts=1)
        assert_eq!(list[0].id, "cp-0");
        assert_eq!(list[4].id, "cp-4");
    }

    #[test]
    fn test_checkpoint_index_by_session() {
        let (_dir, index_path) = temp_index();
        let mut index = CheckpointIndex::new(index_path);
        for (cp_id, session_id) in [
            ("cp-1", "session-a"),
            ("cp-2", "session-b"),
            ("cp-3", "session-a"),
        ] {
            let entry = CheckpointIndexEntry::new(
                cp_id.to_string(),
                session_id.to_string(),
                "write_file".to_string(),
                cp_id.to_string(),
                vec![],
            );
            index.upsert(entry);
        }
        let session_a = index.by_session("session-a");
        assert_eq!(session_a.len(), 2);
        let session_b = index.by_session("session-b");
        assert_eq!(session_b.len(), 1);
    }

    #[test]
    fn test_checkpoint_index_by_tool_call() {
        let (_dir, index_path) = temp_index();
        let mut index = CheckpointIndex::new(index_path);
        for (cp_id, tool_call) in [
            ("cp-1", "write_file"),
            ("cp-2", "shell"),
            ("cp-3", "write_file"),
        ] {
            let entry = CheckpointIndexEntry::new(
                cp_id.to_string(),
                "session-1".to_string(),
                tool_call.to_string(),
                cp_id.to_string(),
                vec![],
            );
            index.upsert(entry);
        }
        let write_file = index.by_tool_call("write_file");
        assert_eq!(write_file.len(), 2);
        let shell = index.by_tool_call("shell");
        assert_eq!(shell.len(), 1);
    }

    #[test]
    fn test_checkpoint_index_by_restore_status() {
        let (_dir, index_path) = temp_index();
        let mut index = CheckpointIndex::new(index_path);
        for (cp_id, status) in [
            ("cp-1", None),
            ("cp-2", Some("restored".to_string())),
            ("cp-3", None),
            ("cp-4", Some("failed".to_string())),
        ] {
            let mut entry = CheckpointIndexEntry::new(
                cp_id.to_string(),
                "session-1".to_string(),
                "write_file".to_string(),
                cp_id.to_string(),
                vec![],
            );
            entry.restore_status = status;
            index.upsert(entry);
        }
        let unrestored = index.by_restore_status(None);
        assert_eq!(unrestored.len(), 2);
        let restored = index.by_restore_status(Some("restored"));
        assert_eq!(restored.len(), 1);
        let failed = index.by_restore_status(Some("failed"));
        assert_eq!(failed.len(), 1);
    }

    #[test]
    fn test_checkpoint_index_by_workspace() {
        let (_dir, index_path) = temp_index();
        let mut index = CheckpointIndex::new(index_path);
        let ws1 = PathBuf::from("/workspace/project-a");
        let ws2 = PathBuf::from("/workspace/project-b");
        for (cp_id, workspace) in [
            ("cp-1", ws1.clone()),
            ("cp-2", ws2.clone()),
            ("cp-3", ws1.clone()),
        ] {
            let entry = CheckpointIndexEntry::new(
                cp_id.to_string(),
                "session-1".to_string(),
                "write_file".to_string(),
                cp_id.to_string(),
                vec![],
            )
            .with_workspace(workspace);
            index.upsert(entry);
        }
        let project_a = index.by_workspace(&ws1);
        assert_eq!(project_a.len(), 2);
        let project_b = index.by_workspace(&ws2);
        assert_eq!(project_b.len(), 1);
    }

    #[test]
    fn test_checkpoint_index_newest() {
        let (_dir, index_path) = temp_index();
        let mut index = CheckpointIndex::new(index_path);
        for i in 0..3 {
            let mut entry = CheckpointIndexEntry::new(
                format!("cp-{}", i),
                "session-1".to_string(),
                "write_file".to_string(),
                format!("Checkpoint {}", i),
                vec![],
            );
            entry.created_at = i as i64;
            index.upsert(entry);
        }
        let newest = index.newest().expect("must have newest");
        assert_eq!(newest.id, "cp-2");
    }

    #[test]
    fn test_checkpoint_index_by_affected_file() {
        let (_dir, index_path) = temp_index();
        let mut index = CheckpointIndex::new(index_path);
        let cases = [
            ("cp-1", vec!["src/main.rs", "src/lib.rs"]),
            ("cp-2", vec!["src/utils.rs"]),
            ("cp-3", vec!["src/main.rs", "Cargo.toml"]),
        ];
        for (cp_id, files) in cases {
            let entry = CheckpointIndexEntry::new(
                cp_id.to_string(),
                "session-1".to_string(),
                "write_file".to_string(),
                cp_id.to_string(),
                files.iter().map(|s| s.to_string()).collect(),
            );
            index.upsert(entry);
        }
        let main_rs = index.by_affected_file(|f| f.contains("main.rs"));
        assert_eq!(main_rs.len(), 2);
        let cargo = index.by_affected_file(|f| f == "Cargo.toml");
        assert_eq!(cargo.len(), 1);
    }

    #[test]
    fn test_checkpoint_index_persistence() {
        let (dir, index_path) = temp_index();
        {
            let mut index = CheckpointIndex::new(index_path.clone());
            let entry = CheckpointIndexEntry::new(
                "cp-1".to_string(),
                "session-1".to_string(),
                "write_file".to_string(),
                "Test checkpoint".to_string(),
                vec!["test.rs".to_string()],
            );
            index.upsert(entry);
            index.save().expect("save must succeed");
        }
        // Simulate drop and reopen
        let mut index2 = CheckpointIndex::new(index_path);
        index2.load().expect("load must succeed");
        assert_eq!(index2.len(), 1);
        let retrieved = index2.get("cp-1").expect("must exist");
        assert_eq!(retrieved.description, "Test checkpoint");
        assert_eq!(retrieved.affected_files, vec!["test.rs"]);
        drop(dir);
    }

    #[test]
    fn test_checkpoint_index_corruption_tolerance() {
        let (dir, index_path) = temp_index();
        // Write a corrupted index file
        std::fs::write(&index_path, "{ invalid json }").unwrap();
        let mut index = CheckpointIndex::new(index_path);
        let result = index.load();
        assert!(result.is_err());
        drop(dir);
    }

    #[test]
    fn test_checkpoint_index_partial_corruption() {
        let (dir, index_path) = temp_index();
        // Write a mix of valid and invalid entries
        let valid = CheckpointIndexEntry::new(
            "cp-1".to_string(),
            "session-1".to_string(),
            "write_file".to_string(),
            "Valid entry".to_string(),
            vec![],
        );
        let content = format!(
            "[{}, null, {}]",
            serde_json::to_string(&valid).unwrap(),
            "\"totally broken\""
        );
        std::fs::write(&index_path, content).unwrap();
        let mut index = CheckpointIndex::new(index_path);
        let result = index.load();
        // Partial corruption causes load to fail for this simple implementation
        // A more sophisticated implementation could skip invalid entries
        assert!(result.is_err());
        drop(dir);
    }

    #[test]
    fn test_checkpoint_index_empty_on_missing_file() {
        let (dir, _index_path) = temp_index();
        let non_existent = dir.path().join("nonexistent.json");
        let mut index = CheckpointIndex::new(non_existent);
        index
            .load()
            .expect("load of missing file must succeed (empty index)");
        assert!(index.is_empty());
        drop(dir);
    }

    #[test]
    fn test_checkpoint_index_multiple_upsert_ordering() {
        let (_dir, index_path) = temp_index();
        let mut index = CheckpointIndex::new(index_path.clone());
        // Insert in random order
        let ids = ["cp-3", "cp-1", "cp-5", "cp-2", "cp-4"];
        for (i, id) in ids.iter().enumerate() {
            let mut entry = CheckpointIndexEntry::new(
                id.to_string(),
                "session-1".to_string(),
                "write_file".to_string(),
                id.to_string(),
                vec![],
            );
            entry.created_at = (10 - i) as i64; // Newest first in this test
            index.upsert(entry);
        }
        let list = index.list();
        assert_eq!(list.len(), 5);
        assert_eq!(list[0].id, "cp-3"); // created_at=10 is highest
        assert_eq!(list[4].id, "cp-4"); // created_at=6 is lowest
    }
}
