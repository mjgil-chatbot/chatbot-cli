//! State management subsystem for the TUI.
//!
//! This module contains all state-related functionality including:
//! - Transcript storage and indexing
//! - Task management
//! - Checkpoint handling
//! - Session tracking
//! - Snapshot management
//! - State migration
//! - Cleanup operations

pub mod checkpoint;
pub mod cleanup;
pub mod migration;
pub mod restore;
pub mod session;
pub mod snapshot;
pub mod stats;
pub mod task;
pub mod transcript;

pub use checkpoint::{CheckpointEntry, CheckpointIndex, RestoreStatus};
pub use cleanup::CleanupManager;
pub use migration::StateMigrator;
pub use session::{SessionIndex, SessionIndexEntry, SessionStatus};
pub use snapshot::{SnapshotStorageStats, SnapshotStore};
pub use stats::StorageStats;
pub use task::{TaskEntry, TaskStatus, TaskStore};
pub use transcript::{TranscriptIndexEntry, TranscriptStore};
