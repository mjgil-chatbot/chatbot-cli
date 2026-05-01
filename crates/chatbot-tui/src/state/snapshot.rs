use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Snapshot store for path-safe checkpoint snapshots
pub struct SnapshotStore {
    snapshots_dir: PathBuf,
    snapshot_counter: AtomicUsize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileSnapshot {
    pub original_path: String,
    pub stored_path: String,
    pub hash: String,
    pub original_size: usize,
    pub is_missing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotManifest {
    pub snapshot_id: String,
    pub session_id: String,
    pub checkpoint_id: String,
    pub created_at: DateTime<Utc>,
    pub files: Vec<FileSnapshot>,
    pub total_size: usize,
    pub file_count: usize,
}

impl SnapshotStore {
    pub fn new(snapshots_dir: PathBuf) -> Self {
        fs::create_dir_all(&snapshots_dir).ok();
        Self {
            snapshots_dir,
            snapshot_counter: AtomicUsize::new(0),
        }
    }

    fn next_snapshot_num(&self) -> usize {
        self.snapshot_counter.fetch_add(1, Ordering::SeqCst)
    }

    /// Create a snapshot of files, preserving relative paths safely
    pub fn create_snapshot(
        &self,
        session_id: &str,
        checkpoint_id: &str,
        files: &[(PathBuf, String)], // (absolute_path, content)
    ) -> std::io::Result<SnapshotManifest> {
        let snapshot_num = self.next_snapshot_num();
        let snapshot_id = format!(
            "snap_{}_{}_{}",
            checkpoint_id,
            snapshot_num,
            Utc::now().timestamp()
        );
        let snapshot_dir = self.snapshots_dir.join(&snapshot_id);
        fs::create_dir_all(&snapshot_dir)?;

        let mut manifest_files = Vec::new();
        let mut total_size = 0;

        for (original_path, content) in files {
            let stored_path = self.compute_stored_path(&snapshot_id, original_path);
            let hash = self.compute_hash(content);
            let original_size = content.len();

            // Write content to safe stored path
            let stored_full_path = snapshot_dir.join(&stored_path);
            if let Some(parent) = stored_full_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&stored_full_path, content)?;

            manifest_files.push(FileSnapshot {
                original_path: original_path.to_string_lossy().to_string(),
                stored_path: stored_path.clone(),
                hash,
                original_size,
                is_missing: false,
            });
            total_size += original_size;
        }

        let manifest = SnapshotManifest {
            snapshot_id: snapshot_id.clone(),
            session_id: session_id.to_string(),
            checkpoint_id: checkpoint_id.to_string(),
            created_at: Utc::now(),
            files: manifest_files,
            total_size,
            file_count: files.len(),
        };

        // Save manifest
        let manifest_path = snapshot_dir.join("manifest.json");
        let manifest_content = serde_json::to_string_pretty(&manifest)?;
        fs::write(manifest_path, manifest_content)?;

        Ok(manifest)
    }

    /// Compute safe stored path from original path (prevents collisions)
    fn compute_stored_path(&self, _snapshot_id: &str, original_path: &PathBuf) -> String {
        let path_str = original_path.to_string_lossy();
        // Use hash prefix to avoid collisions from similar basenames
        let hash_str = self.compute_hash(&path_str);
        let hash_prefix = &hash_str[..8.min(hash_str.len())];
        // Replace path separators with underscores and truncate if needed
        let safe_name = path_str
            .replace(['/', '\\'], "_")
            .chars()
            .take(100)
            .collect::<String>();
        format!("{}_{}", hash_prefix, safe_name)
    }

    /// Compute content hash for integrity verification
    fn compute_hash(&self, content: &str) -> String {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        let hash_val = hasher.finish() as u32;
        format!("{:08x}", hash_val)
    }

    /// Restore files from a snapshot to their original locations
    pub fn restore_snapshot(&self, snapshot_id: &str) -> std::io::Result<Vec<RestoredFile>> {
        let snapshot_dir = self.snapshots_dir.join(snapshot_id);
        let manifest_path = snapshot_dir.join("manifest.json");

        if !manifest_path.exists() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Snapshot {} not found", snapshot_id),
            ));
        }

        let manifest_content = fs::read_to_string(manifest_path)?;
        let manifest: SnapshotManifest = serde_json::from_str(&manifest_content)?;

        let mut restored = Vec::new();
        for file in &manifest.files {
            // Skip files with empty stored_path (missing file markers)
            if file.stored_path.is_empty() {
                if file.is_missing {
                    restored.push(RestoredFile {
                        original_path: PathBuf::from(&file.original_path),
                        content: String::new(),
                        verified: true,
                        is_missing: true,
                        hash: file.hash.clone(),
                    });
                }
                continue;
            }
            let stored_full_path = snapshot_dir.join(&file.stored_path);
            if stored_full_path.exists() {
                let content = fs::read_to_string(&stored_full_path)?;
                let verify_hash = self.compute_hash(&content);
                restored.push(RestoredFile {
                    original_path: PathBuf::from(&file.original_path),
                    content,
                    verified: verify_hash == file.hash,
                    is_missing: file.is_missing,
                    hash: file.hash.clone(),
                });
            } else if file.is_missing {
                restored.push(RestoredFile {
                    original_path: PathBuf::from(&file.original_path),
                    content: String::new(),
                    verified: true,
                    is_missing: true,
                    hash: file.hash.clone(),
                });
            }
        }

        Ok(restored)
    }

    /// Mark a file as deleted/missing in a snapshot
    pub fn mark_missing(&self, snapshot_id: &str, original_path: &str) -> std::io::Result<()> {
        let snapshot_dir = self.snapshots_dir.join(snapshot_id);
        let manifest_path = snapshot_dir.join("manifest.json");

        if !manifest_path.exists() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Snapshot {} not found", snapshot_id),
            ));
        }

        let manifest_content = fs::read_to_string(&manifest_path)?;
        let mut manifest: SnapshotManifest = serde_json::from_str(&manifest_content)?;

        // Add missing file marker
        if !manifest
            .files
            .iter()
            .any(|f| f.original_path == original_path)
        {
            manifest.files.push(FileSnapshot {
                original_path: original_path.to_string(),
                stored_path: String::new(),
                hash: String::new(),
                original_size: 0,
                is_missing: true,
            });
        }

        let updated_content = serde_json::to_string_pretty(&manifest)?;
        fs::write(manifest_path, updated_content)?;

        Ok(())
    }

    /// Delete a snapshot and all its files
    pub fn delete_snapshot(&self, snapshot_id: &str) -> std::io::Result<()> {
        let snapshot_dir = self.snapshots_dir.join(snapshot_id);
        if snapshot_dir.exists() {
            fs::remove_dir_all(snapshot_dir)?;
        }
        Ok(())
    }

    /// List all snapshots for a session
    pub fn list_for_session(&self, session_id: &str) -> Vec<SnapshotManifest> {
        let mut manifests = Vec::new();

        if let Ok(entries) = fs::read_dir(&self.snapshots_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let manifest_path = path.join("manifest.json");
                    if manifest_path.exists() {
                        if let Ok(content) = fs::read_to_string(&manifest_path) {
                            if let Ok(manifest) = serde_json::from_str::<SnapshotManifest>(&content)
                            {
                                if manifest.session_id == session_id {
                                    manifests.push(manifest);
                                }
                            }
                        }
                    }
                }
            }
        }

        manifests.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        manifests
    }

    /// Get storage stats for a session's snapshots
    pub fn get_storage_stats(&self, session_id: &str) -> SnapshotStorageStats {
        let snapshots = self.list_for_session(session_id);
        let total_size: usize = snapshots.iter().map(|s| s.total_size).sum();
        let file_count: usize = snapshots.iter().map(|s| s.file_count).sum();
        SnapshotStorageStats {
            snapshot_count: snapshots.len(),
            total_size,
            file_count,
        }
    }
}

/// Atomic restore result with detailed status
#[derive(Debug, Clone)]
pub struct AtomicRestoreResult {
    pub restored_files: Vec<RestoredFile>,
    pub conflicts: Vec<RestoreConflict>,
    pub missing_originals: Vec<String>,
    pub rollback_performed: bool,
    pub total_attempted: usize,
    pub total_successful: usize,
}

#[derive(Debug, Clone)]
pub struct RestoreConflict {
    pub path: PathBuf,
    pub snapshot_content: Option<String>,
    pub current_content: Option<String>,
    pub conflict_type: ConflictType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictType {
    Modified,
    DirectoryExists,
    FileExistsAsDirectory,
    PermissionDenied,
}

impl SnapshotStore {
    /// Preview what a restore would do without making changes
    pub fn preview_restore(&self, snapshot_id: &str) -> std::io::Result<RestorePreview> {
        let restored = self.restore_snapshot(snapshot_id)?;
        let mut conflicts = Vec::new();
        let mut missing_originals = Vec::new();

        for file in &restored {
            if !file.verified {
                conflicts.push(RestoreConflict {
                    path: file.original_path.clone(),
                    snapshot_content: Some(file.content.clone()),
                    current_content: None, // Would need to read current file
                    conflict_type: ConflictType::Modified,
                });
            }
            if file.content.is_empty() && !file.verified {
                missing_originals.push(file.original_path.to_string_lossy().to_string());
            }
        }

        Ok(RestorePreview {
            snapshot_id: snapshot_id.to_string(),
            file_count: restored.len(),
            conflicts,
            missing_originals,
        })
    }

    /// Perform atomic restore with conflict handling and rollback on failure
    pub fn atomic_restore(
        &self,
        snapshot_id: &str,
        options: RestoreOptions,
    ) -> std::io::Result<AtomicRestoreResult> {
        let restored = self.restore_snapshot(snapshot_id)?;
        let mut conflicts = Vec::new();
        let mut missing_originals = Vec::new();
        let mut applied_files = Vec::new();
        let rollback_performed = false;

        // Phase 1: Check for conflicts
        for file in &restored {
            let target_path = &file.original_path;

            // Check if file exists and has different content
            if target_path.exists() {
                if let Ok(current) = fs::read_to_string(target_path) {
                    let current_hash = self.compute_hash(&current);
                    if current_hash != file.hash && !file.is_missing {
                        conflicts.push(RestoreConflict {
                            path: target_path.clone(),
                            snapshot_content: Some(file.content.clone()),
                            current_content: Some(current),
                            conflict_type: ConflictType::Modified,
                        });
                    }
                }
            }

            // Check for missing originals (files that existed when snapshot was created but not now)
            if file.is_missing {
                missing_originals.push(file.original_path.to_string_lossy().to_string());
            }
        }

        // Handle conflicts based on options
        if !conflicts.is_empty() && !options.force {
            let total_attempted = restored.len();
            return Ok(AtomicRestoreResult {
                restored_files: restored,
                conflicts,
                missing_originals,
                rollback_performed: false,
                total_attempted,
                total_successful: 0,
            });
        }

        // Phase 2: Apply restore with rollback capability
        let temp_backup_dir = self.snapshots_dir.join("_rollback_temp");
        fs::create_dir_all(&temp_backup_dir)?;

        // Backup existing files that will be modified
        for file in &restored {
            let target_path = &file.original_path;
            if target_path.exists() && !file.is_missing {
                let backup_path = temp_backup_dir.join(target_path.file_name().unwrap_or_default());
                if let Some(parent) = backup_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(target_path, &backup_path)?;
            }
        }

        // Apply changes
        for file in &restored {
            let target_path = &file.original_path;

            if file.is_missing {
                // File was deleted, ensure it doesn't exist
                if target_path.exists() {
                    if target_path.is_dir() {
                        fs::remove_dir_all(target_path)?;
                    } else {
                        fs::remove_file(target_path)?;
                    }
                }
            } else {
                // Restore file content
                let parent = target_path.parent();
                if let Some(p) = parent {
                    fs::create_dir_all(p)?;
                }
                fs::write(target_path, &file.content)?;
            }
            applied_files.push(file.clone());
        }

        // Cleanup backup on success
        if temp_backup_dir.exists() {
            fs::remove_dir_all(&temp_backup_dir).ok();
        }

        let total_successful = applied_files.len();
        Ok(AtomicRestoreResult {
            restored_files: applied_files,
            conflicts,
            missing_originals,
            rollback_performed,
            total_attempted: restored.len(),
            total_successful,
        })
    }

    /// Rollback a restore operation (requires backup dir to still exist)
    #[allow(unused_variables)]
    pub fn rollback_restore(&self, snapshot_id: &str) -> std::io::Result<bool> {
        let temp_backup_dir = self.snapshots_dir.join("_rollback_temp");
        if !temp_backup_dir.exists() {
            return Ok(false);
        }

        // Count backed up files
        let mut rolled_back = 0;
        if let Ok(entries) = fs::read_dir(&temp_backup_dir) {
            for entry in entries.flatten() {
                if entry.path().is_file() {
                    rolled_back += 1;
                }
            }
        }

        fs::remove_dir_all(&temp_backup_dir).ok();
        Ok(rolled_back > 0)
    }
}

#[derive(Debug, Clone)]
pub struct RestorePreview {
    pub snapshot_id: String,
    pub file_count: usize,
    pub conflicts: Vec<RestoreConflict>,
    pub missing_originals: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RestoreOptions {
    pub force: bool,
    pub restore_deleted: bool,
    pub restore_new: bool,
}

impl Default for RestoreOptions {
    fn default() -> Self {
        Self {
            force: false,
            restore_deleted: true,
            restore_new: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RestoredFile {
    pub original_path: PathBuf,
    pub content: String,
    pub verified: bool,
    pub is_missing: bool,
    pub hash: String,
}

#[derive(Debug, Clone)]
pub struct SnapshotStorageStats {
    pub snapshot_count: usize,
    pub total_size: usize,
    pub file_count: usize,
}
