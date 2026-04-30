//! Schema versioning for persistent data.
//!
//! Provides versioned wrapper types for session, config, and event
//! schemas with upgrade/downgrade capabilities.

use serde::{Deserialize, Serialize};

/// Schema version type.
pub type SchemaVersion = u32;

/// Current schema version for session data.
pub const SESSION_SCHEMA_VERSION: SchemaVersion = 1;

/// Current schema version for config data.
pub const CONFIG_SCHEMA_VERSION: SchemaVersion = 1;

/// Current schema version for transcript data.
pub const TRANSCRIPT_SCHEMA_VERSION: SchemaVersion = 1;

/// Trait for types that can be upgraded from a previous schema version.
pub trait UpgradableFrom<S> {
    /// Upgrade from the source schema S to Self.
    fn upgrade_from(source: S) -> Self;
}

/// Trait for types that can be downgraded to a target schema version.
pub trait Downgradable: Sized {
    /// Current schema version.
    fn version() -> SchemaVersion;

    /// Downgrade to the given version (if supported).
    fn downgrade_to(_target: SchemaVersion) -> Option<Self> {
        None
    }
}

/// Versioned wrapper for session data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionedSession<T> {
    pub version: SchemaVersion,
    pub data: T,
}

impl<T> VersionedSession<T> {
    /// Wrap data in a versioned session container.
    pub fn new(data: T) -> Self {
        Self {
            version: SESSION_SCHEMA_VERSION,
            data,
        }
    }

    /// Get the schema version.
    pub fn version(&self) -> SchemaVersion {
        self.version
    }

    /// Get the inner data.
    pub fn into_inner(self) -> T {
        self.data
    }

    /// Check if this is the current version.
    pub fn is_current(&self) -> bool {
        self.version == SESSION_SCHEMA_VERSION
    }
}

/// Versioned wrapper for config data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionedConfig<T> {
    pub version: SchemaVersion,
    pub data: T,
}

impl<T> VersionedConfig<T> {
    /// Wrap data in a versioned config container.
    pub fn new(data: T) -> Self {
        Self {
            version: CONFIG_SCHEMA_VERSION,
            data,
        }
    }

    /// Get the schema version.
    pub fn version(&self) -> SchemaVersion {
        self.version
    }

    /// Get the inner data.
    pub fn into_inner(self) -> T {
        self.data
    }

    /// Check if this is the current version.
    pub fn is_current(&self) -> bool {
        self.version == CONFIG_SCHEMA_VERSION
    }
}

/// Versioned wrapper for transcript data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionedTranscript<T> {
    pub version: SchemaVersion,
    pub data: T,
}

impl<T> VersionedTranscript<T> {
    /// Wrap data in a versioned transcript container.
    pub fn new(data: T) -> Self {
        Self {
            version: TRANSCRIPT_SCHEMA_VERSION,
            data,
        }
    }

    /// Get the schema version.
    pub fn version(&self) -> SchemaVersion {
        self.version
    }

    /// Get the inner data.
    pub fn into_inner(self) -> T {
        self.data
    }

    /// Check if this is the current version.
    pub fn is_current(&self) -> bool {
        self.version == TRANSCRIPT_SCHEMA_VERSION
    }
}

/// Migration result type.
pub type MigrationResult<T> = std::result::Result<T, MigrationError>;

/// Error during schema migration.
#[derive(Debug, Clone)]
pub struct MigrationError {
    pub message: String,
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
}

impl std::fmt::Display for MigrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Migration failed from v{} to v{}: {}",
            self.from_version, self.to_version, self.message
        )
    }
}

impl std::error::Error for MigrationError {}

/// Session data schema v0 (legacy).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionDataV0 {
    pub session_id: String,
    pub workspace: Option<String>,
    pub title: String,
}

/// Session data schema v1 (current).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionDataV1 {
    pub session_id: String,
    pub workspace: Option<String>,
    pub title: String,
    pub created_at: String,
    pub last_activity: String,
}

impl UpgradableFrom<SessionDataV0> for SessionDataV1 {
    fn upgrade_from(source: SessionDataV0) -> Self {
        Self {
            session_id: source.session_id,
            workspace: source.workspace,
            title: source.title,
            created_at: chrono::Utc::now().to_rfc3339(),
            last_activity: chrono::Utc::now().to_rfc3339(),
        }
    }
}

impl Downgradable for SessionDataV1 {
    fn version() -> SchemaVersion {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_versioned_session_new() {
        let data = SessionDataV1 {
            session_id: "sess123".into(),
            workspace: Some("/tmp".into()),
            title: "Test".into(),
            created_at: "2024-01-01T00:00:00Z".into(),
            last_activity: "2024-01-01T00:00:00Z".into(),
        };
        let wrapper = VersionedSession::new(data);
        assert_eq!(wrapper.version, SESSION_SCHEMA_VERSION);
        assert!(wrapper.is_current());
    }

    #[test]
    fn test_versioned_session_into_inner() {
        let data = SessionDataV1 {
            session_id: "sess123".into(),
            workspace: None,
            title: "Test".into(),
            created_at: "2024-01-01T00:00:00Z".into(),
            last_activity: "2024-01-01T00:00:00Z".into(),
        };
        let wrapper = VersionedSession::new(data.clone());
        let inner = wrapper.into_inner();
        assert_eq!(inner.session_id, "sess123");
    }

    #[test]
    fn test_versioned_config_new() {
        let config = "test config".to_string();
        let wrapper = VersionedConfig::new(config);
        assert_eq!(wrapper.version, CONFIG_SCHEMA_VERSION);
        assert!(wrapper.is_current());
    }

    #[test]
    fn test_versioned_transcript_new() {
        let events = vec!["event1".to_string(), "event2".to_string()];
        let wrapper = VersionedTranscript::new(events);
        assert_eq!(wrapper.version, TRANSCRIPT_SCHEMA_VERSION);
        assert!(wrapper.is_current());
    }

    #[test]
    fn test_migration_error_display() {
        let err = MigrationError {
            message: "invalid field".into(),
            from_version: 0,
            to_version: 1,
        };
        let display = format!("{}", err);
        assert!(display.contains("v0"));
        assert!(display.contains("v1"));
        assert!(display.contains("invalid field"));
    }

    #[test]
    fn test_session_v0_upgrade() {
        let v0 = SessionDataV0 {
            session_id: "sess123".into(),
            workspace: Some("/workspace".into()),
            title: "My Session".into(),
        };
        let v1 = SessionDataV1::upgrade_from(v0);
        assert_eq!(v1.session_id, "sess123");
        assert_eq!(v1.title, "My Session");
        assert!(!v1.created_at.is_empty());
        assert!(!v1.last_activity.is_empty());
    }

    #[test]
    fn test_schema_version_constants() {
        assert_eq!(SESSION_SCHEMA_VERSION, 1);
        assert_eq!(CONFIG_SCHEMA_VERSION, 1);
        assert_eq!(TRANSCRIPT_SCHEMA_VERSION, 1);
    }

    #[test]
    fn test_session_data_v1_downgrade() {
        let _v1 = SessionDataV1 {
            session_id: "sess789".into(),
            workspace: Some("/home".into()),
            title: "Downgrade Test".into(),
            created_at: "2024-01-01T00:00:00Z".into(),
            last_activity: "2024-01-01T00:00:00Z".into(),
        };
        assert!(SessionDataV1::downgrade_to(0).is_none());
    }

    #[test]
    fn test_versioned_config_roundtrip() {
        let config = serde_json::json!({"key": "value"});
        let wrapped = VersionedConfig::new(config.clone());
        let json = serde_json::to_string(&wrapped).unwrap();
        let parsed: VersionedConfig<serde_json::Value> = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.version, CONFIG_SCHEMA_VERSION);
        assert_eq!(parsed.data, config);
    }

    #[test]
    fn test_versioned_transcript_roundtrip() {
        let events = vec!["a".to_string(), "b".to_string()];
        let wrapped = VersionedTranscript::new(events.clone());
        let json = serde_json::to_string(&wrapped).unwrap();
        let parsed: VersionedTranscript<Vec<String>> = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.version, TRANSCRIPT_SCHEMA_VERSION);
        assert_eq!(parsed.data, events);
    }

    #[test]
    fn test_versioned_session_serde() {
        let data = SessionDataV1 {
            session_id: "sess-abc".into(),
            workspace: None,
            title: "Serde Test".into(),
            created_at: "2024-06-01T12:00:00Z".into(),
            last_activity: "2024-06-01T12:30:00Z".into(),
        };
        let wrapped = VersionedSession::new(data);
        let json = serde_json::to_string(&wrapped).unwrap();
        assert!(json.contains("\"version\":1"));
        assert!(json.contains("sess-abc"));
    }
}
