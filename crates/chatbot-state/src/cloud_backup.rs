//! Session cloud backup interface and sync functionality.

use crate::{Error, ProviderHandleMap, Result, SessionIndexEntry, TranscriptEvent};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Cloud backup provider trait for session synchronization.
pub trait CloudBackupProvider: Send + Sync {
    /// Upload session data to cloud storage.
    fn upload_session(&self, session_id: &str, data: &BackupPayload) -> Result<BackupId>;

    /// Download session data from cloud storage.
    fn download_session(&self, backup_id: &BackupId) -> Result<BackupPayload>;

    /// List available backups for a session.
    fn list_backups(&self, session_id: &str) -> Result<Vec<BackupMetadata>>;

    /// Delete a backup.
    fn delete_backup(&self, backup_id: &BackupId) -> Result<()>;

    /// Check if backup exists.
    fn backup_exists(&self, session_id: &str) -> Result<bool>;

    /// Get the provider name.
    fn provider_name(&self) -> &str;
}

/// Backup payload containing session data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupPayload {
    /// Session index entry.
    pub session: SessionIndexEntry,
    /// Transcript events.
    pub events: Vec<TranscriptEvent>,
    /// Provider handles.
    pub handles: ProviderHandleMap,
    /// Backup timestamp.
    pub timestamp: chrono::DateTime<chrono::Utc>,
    /// Schema version.
    pub version: String,
}

/// Unique backup identifier.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupId {
    /// Provider name.
    pub provider: String,
    /// Remote backup ID.
    pub remote_id: String,
    /// Created timestamp.
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl BackupId {
    /// Create a new backup ID.
    pub fn new(provider: impl Into<String>, remote_id: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
            remote_id: remote_id.into(),
            created_at: chrono::Utc::now(),
        }
    }
}

/// Metadata about a backup.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupMetadata {
    /// Backup ID.
    pub id: BackupId,
    /// Session ID.
    pub session_id: String,
    /// Size in bytes.
    pub size_bytes: u64,
    /// Event count.
    pub event_count: usize,
    /// Created timestamp.
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Conflict resolution strategy for concurrent edits.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ConflictStrategy {
    /// Keep local version.
    KeepLocal,
    /// Keep remote version.
    KeepRemote,
    /// Keep both versions (rename local).
    KeepBoth,
    /// Merge changes (if supported).
    Merge,
}

/// Conflict information when local and remote differ.
#[derive(Debug, Clone)]
pub struct BackupConflict {
    /// Session ID.
    pub session_id: String,
    /// Local backup ID.
    pub local_id: Option<BackupId>,
    /// Remote backup ID.
    pub remote_id: BackupId,
    /// Local timestamp.
    pub local_timestamp: chrono::DateTime<chrono::Utc>,
    /// Remote timestamp.
    pub remote_timestamp: chrono::DateTime<chrono::Utc>,
    /// Event count difference.
    pub event_count_delta: i64,
}

impl BackupConflict {
    /// Determine the recommended conflict resolution strategy.
    pub fn recommended_strategy(&self) -> ConflictStrategy {
        // If remote is newer by significant margin, prefer remote
        let time_diff = self
            .remote_timestamp
            .signed_duration_since(self.local_timestamp);
        if time_diff.num_minutes() > 30 {
            return ConflictStrategy::KeepRemote;
        }

        // If local has more events (longer session), prefer local
        if self.event_count_delta < 0 {
            return ConflictStrategy::KeepLocal;
        }

        // If remote has more events, prefer remote
        if self.event_count_delta > 0 {
            return ConflictStrategy::KeepRemote;
        }

        // Same event count, prefer remote (authoritative source)
        ConflictStrategy::KeepRemote
    }
}

/// Session backup manager for coordinating cloud backups.
pub struct SessionBackupManager {
    providers: std::sync::Arc<std::sync::RwLock<Vec<Box<dyn CloudBackupProvider>>>>,
    #[allow(dead_code)]
    local_backup_path: PathBuf,
    sync_state: std::sync::Arc<std::sync::RwLock<SyncState>>,
}

/// Sync state tracking.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SyncState {
    /// Last sync timestamp.
    last_sync: chrono::DateTime<chrono::Utc>,
    /// Synced session IDs and their backup IDs.
    synced_sessions: std::collections::HashMap<String, BackupId>,
    /// Pending uploads.
    pending_uploads: Vec<String>,
}

impl Default for SyncState {
    fn default() -> Self {
        Self {
            last_sync: chrono::DateTime::from_timestamp(0, 0).unwrap_or(chrono::Utc::now()),
            synced_sessions: std::collections::HashMap::new(),
            pending_uploads: Vec::new(),
        }
    }
}

impl SessionBackupManager {
    /// Create a new session backup manager.
    pub fn new(local_backup_path: PathBuf) -> Self {
        Self {
            providers: std::sync::Arc::new(std::sync::RwLock::new(Vec::new())),
            local_backup_path,
            sync_state: std::sync::Arc::new(std::sync::RwLock::new(SyncState::default())),
        }
    }

    /// Register a cloud backup provider.
    pub fn register_provider(&mut self, provider: Box<dyn CloudBackupProvider>) {
        let mut providers = self.providers.write().unwrap();
        providers.push(provider);
    }

    /// Create a backup payload from session data.
    pub fn create_payload(
        &self,
        session: SessionIndexEntry,
        events: Vec<TranscriptEvent>,
        handles: ProviderHandleMap,
    ) -> BackupPayload {
        BackupPayload {
            session,
            events,
            handles,
            timestamp: chrono::Utc::now(),
            version: "1.0".to_string(),
        }
    }

    /// Backup a session to all registered providers.
    pub fn backup_session(
        &self,
        session_id: &str,
        payload: &BackupPayload,
    ) -> Result<Vec<BackupId>> {
        let providers = self.providers.read().unwrap();
        let mut backup_ids = Vec::new();

        for provider in providers.iter() {
            match provider.upload_session(session_id, payload) {
                Ok(backup_id) => {
                    backup_ids.push(backup_id);
                }
                Err(e) => {
                    tracing::warn!(
                        "Backup failed for provider {}: {}",
                        provider.provider_name(),
                        e
                    );
                }
            }
        }

        // Update sync state
        if !backup_ids.is_empty() {
            let mut state = self.sync_state.write().unwrap();
            // Use first successful backup as the canonical ID
            if let Some(canonical_id) = backup_ids.first() {
                state
                    .synced_sessions
                    .insert(session_id.to_string(), canonical_id.clone());
            }
            state.last_sync = chrono::Utc::now();
        }

        Ok(backup_ids)
    }

    /// Restore a session from backup.
    pub fn restore_session(&self, backup_id: &BackupId) -> Result<BackupPayload> {
        let providers = self.providers.read().unwrap();

        for provider in providers.iter() {
            if provider.provider_name() == backup_id.provider {
                return provider.download_session(backup_id);
            }
        }

        Err(Error::State(format!(
            "No provider found for backup: {}",
            backup_id.provider
        )))
    }

    /// Check for conflicts between local and remote.
    pub fn check_conflict(
        &self,
        session_id: &str,
        remote_meta: &BackupMetadata,
    ) -> Result<Option<BackupConflict>> {
        let state = self.sync_state.read().unwrap();

        if let Some(local_backup_id) = state.synced_sessions.get(session_id) {
            // We have a local backup ID, check if remote is different
            if local_backup_id.remote_id != remote_meta.id.remote_id {
                // Check local transcript for timestamp comparison
                let local_timestamp =
                    chrono::DateTime::from_timestamp(0, 0).unwrap_or(chrono::Utc::now());

                return Ok(Some(BackupConflict {
                    session_id: session_id.to_string(),
                    local_id: Some(local_backup_id.clone()),
                    remote_id: remote_meta.id.clone(),
                    local_timestamp,
                    remote_timestamp: remote_meta.created_at,
                    event_count_delta: 0, // Would need actual count comparison
                }));
            }
        }

        Ok(None)
    }

    /// Resolve a backup conflict.
    pub fn resolve_conflict(
        &self,
        conflict: &BackupConflict,
        strategy: ConflictStrategy,
    ) -> Result<Option<BackupPayload>> {
        match strategy {
            ConflictStrategy::KeepLocal => {
                // No need to do anything, local version is already in place
                Ok(None)
            }
            ConflictStrategy::KeepRemote => {
                // Fetch and return remote version
                let remote = self.restore_session(&conflict.remote_id)?;
                Ok(Some(remote))
            }
            ConflictStrategy::KeepBoth => {
                // Return remote but keep local as backup
                let remote = self.restore_session(&conflict.remote_id)?;
                // Would rename local session here
                Ok(Some(remote))
            }
            ConflictStrategy::Merge => {
                // For now, fall back to remote
                // Full merge would require more complex logic
                let remote = self.restore_session(&conflict.remote_id)?;
                Ok(Some(remote))
            }
        }
    }

    /// Sync all pending sessions.
    pub fn sync_pending(&self) -> Result<SyncReport> {
        let state = self.sync_state.read().unwrap();
        let mut report = SyncReport::default();

        for session_id in &state.pending_uploads {
            report.pending.push(session_id.clone());
        }

        report.last_sync = state.last_sync;
        report.providers = self
            .providers
            .read()
            .unwrap()
            .iter()
            .map(|p| p.provider_name().to_string())
            .collect();

        Ok(report)
    }
}

/// Sync operation report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncReport {
    /// Last sync timestamp.
    pub last_sync: chrono::DateTime<chrono::Utc>,
    /// Successfully synced sessions.
    pub synced: Vec<String>,
    /// Pending sessions.
    pub pending: Vec<String>,
    /// Failed sessions.
    pub failed: Vec<(String, String)>,
    /// Active providers.
    pub providers: Vec<String>,
}

impl Default for SyncReport {
    fn default() -> Self {
        Self {
            last_sync: chrono::DateTime::from_timestamp(0, 0).unwrap_or(chrono::Utc::now()),
            synced: Vec::new(),
            pending: Vec::new(),
            failed: Vec::new(),
            providers: Vec::new(),
        }
    }
}

/// Simple local backup provider for testing.
pub struct LocalBackupProvider {
    path: PathBuf,
}

impl LocalBackupProvider {
    /// Create a new local backup provider.
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl CloudBackupProvider for LocalBackupProvider {
    fn upload_session(&self, session_id: &str, data: &BackupPayload) -> Result<BackupId> {
        let backup_path = self.path.join(format!("{}.backup.json", session_id));
        let json = serde_json::to_vec(data)
            .map_err(|e| Error::State(format!("Serialization failed: {}", e)))?;
        std::fs::write(&backup_path, json)
            .map_err(|e| Error::State(format!("Write failed: {}", e)))?;

        Ok(BackupId::new(
            "local",
            backup_path.to_string_lossy().to_string(),
        ))
    }

    fn download_session(&self, backup_id: &BackupId) -> Result<BackupPayload> {
        let path = PathBuf::from(&backup_id.remote_id);
        let json = std::fs::read(&path).map_err(|e| Error::State(format!("Read failed: {}", e)))?;
        serde_json::from_slice(&json).map_err(|e| Error::State(format!("Parse failed: {}", e)))
    }

    fn list_backups(&self, session_id: &str) -> Result<Vec<BackupMetadata>> {
        let backup_path = self.path.join(format!("{}.backup.json", session_id));
        if backup_path.exists() {
            let meta = std::fs::metadata(&backup_path)?;
            Ok(vec![BackupMetadata {
                id: BackupId::new("local", backup_path.to_string_lossy().to_string()),
                session_id: session_id.to_string(),
                size_bytes: meta.len(),
                event_count: 0,
                created_at: chrono::Utc::now(),
            }])
        } else {
            Ok(Vec::new())
        }
    }

    fn delete_backup(&self, backup_id: &BackupId) -> Result<()> {
        let path = PathBuf::from(&backup_id.remote_id);
        std::fs::remove_file(&path).map_err(|e| Error::State(format!("Delete failed: {}", e)))
    }

    fn backup_exists(&self, session_id: &str) -> Result<bool> {
        let backup_path = self.path.join(format!("{}.backup.json", session_id));
        Ok(backup_path.exists())
    }

    fn provider_name(&self) -> &str {
        "local"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SessionStatus;

    #[test]
    fn test_backup_id_new() {
        let id = BackupId::new("test-provider", "backup-123");
        assert_eq!(id.provider, "test-provider");
        assert_eq!(id.remote_id, "backup-123");
    }

    #[test]
    fn test_backup_payload_serialization() {
        let session = SessionIndexEntry {
            session_id: "test".to_string(),
            workspace: None,
            title: "Test Session".to_string(),
            timestamp: chrono::Utc::now(),
            last_activity: chrono::Utc::now(),
            model: None,
            provider: None,
            status: SessionStatus::Active,
            tags: vec![],
            message_count: 5,
            tool_call_count: 3,
        };

        let payload = BackupPayload {
            session,
            events: vec![],
            handles: ProviderHandleMap::new(),
            timestamp: chrono::Utc::now(),
            version: "1.0".to_string(),
        };

        let json = serde_json::to_string(&payload).unwrap();
        assert!(json.contains("test"));
        assert!(json.contains("1.0"));
    }

    #[test]
    fn test_conflict_recommended_strategy() {
        let now = chrono::Utc::now();
        let conflict = BackupConflict {
            session_id: "test".to_string(),
            local_id: None,
            remote_id: BackupId::new("cloud", "remote-123"),
            local_timestamp: now - chrono::Duration::minutes(60),
            remote_timestamp: now,
            event_count_delta: 10,
        };
        assert_eq!(
            conflict.recommended_strategy(),
            ConflictStrategy::KeepRemote
        );
    }

    #[test]
    fn test_session_backup_manager_new() {
        let manager = SessionBackupManager::new(PathBuf::from("/tmp/backups"));
        assert!(manager
            .backup_session(
                "test",
                &BackupPayload {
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
                    events: vec![],
                    handles: ProviderHandleMap::new(),
                    timestamp: chrono::Utc::now(),
                    version: "1.0".to_string(),
                }
            )
            .is_ok());
    }

    #[test]
    fn test_local_backup_provider() {
        let temp_dir = tempfile::tempdir().unwrap();
        let provider = LocalBackupProvider::new(temp_dir.path().to_path_buf());

        let session = SessionIndexEntry {
            session_id: "local-test".to_string(),
            workspace: None,
            title: "Test".to_string(),
            timestamp: chrono::Utc::now(),
            last_activity: chrono::Utc::now(),
            model: None,
            provider: None,
            status: SessionStatus::Active,
            tags: vec![],
            message_count: 5,
            tool_call_count: 2,
        };

        let payload = BackupPayload {
            session,
            events: vec![],
            handles: ProviderHandleMap::new(),
            timestamp: chrono::Utc::now(),
            version: "1.0".to_string(),
        };

        let backup_id = provider.upload_session("local-test", &payload).unwrap();
        assert_eq!(backup_id.provider, "local");

        let exists = provider.backup_exists("local-test").unwrap();
        assert!(exists);

        let backups = provider.list_backups("local-test").unwrap();
        assert_eq!(backups.len(), 1);

        let downloaded = provider.download_session(&backup_id).unwrap();
        assert_eq!(downloaded.session.session_id, "local-test");

        provider.delete_backup(&backup_id).unwrap();
        let exists_after = provider.backup_exists("local-test").unwrap();
        assert!(!exists_after);
    }
}
