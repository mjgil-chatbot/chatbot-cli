use crate::state::stats::StorageStats;
use std::fs;
use std::path::{Path, PathBuf};

pub struct CleanupManager {
    root: PathBuf,
}

impl CleanupManager {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn get_storage_stats(&self) -> StorageStats {
        StorageStats {
            sessions_size: dir_size(&self.root.join("sessions")),
            transcripts_size: dir_size(&self.root.join("transcripts")),
            checkpoints_size: dir_size(&self.root.join("checkpoints")),
            tasks_size: dir_size(&self.root.join("tasks")),
            logs_size: dir_size(&self.root.join("logs")),
        }
    }
}

fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };

    entries
        .filter_map(|entry| entry.ok())
        .map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                dir_size(&path)
            } else {
                entry.metadata().map(|meta| meta.len()).unwrap_or(0)
            }
        })
        .sum()
}
