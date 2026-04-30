//! Stable typed ID wrappers for run, session, tool call, approval, and provider handles.
//!
//! Using typed wrappers instead of raw strings prevents mix-ups between different ID types.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

fn generate_id() -> String {
    static SEQUENCE: AtomicU32 = AtomicU32::new(0);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let discriminator = (u64::from(std::process::id()) << 32) | u64::from(sequence);
    format!("{timestamp:x}-{discriminator:x}")
}

/// Run identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RunId(String);

impl RunId {
    /// Create a new RunId from a string.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Create a new random RunId.
    pub fn generate() -> Self {
        Self(generate_id())
    }

    /// Get the underlying string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for RunId {
    type Err = std::convert::Infallible;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(s.to_string()))
    }
}

impl AsRef<str> for RunId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Request identifier for tracing provider requests.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RequestId(String);

impl RequestId {
    /// Create a new RequestId from a string.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Create a new random RequestId.
    pub fn generate() -> Self {
        Self(generate_id())
    }

    /// Get the underlying string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for RequestId {
    type Err = std::convert::Infallible;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(s.to_string()))
    }
}

impl AsRef<str> for RequestId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Session identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionId(String);

impl SessionId {
    /// Create a new SessionId from a string.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Create a new random SessionId.
    pub fn generate() -> Self {
        Self(generate_id())
    }

    /// Get the underlying string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for SessionId {
    type Err = std::convert::Infallible;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(s.to_string()))
    }
}

impl AsRef<str> for SessionId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Tool call identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ToolCallId(String);

impl ToolCallId {
    /// Create a new ToolCallId from a string.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Create a new random ToolCallId.
    pub fn generate() -> Self {
        Self(generate_id())
    }

    /// Get the underlying string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ToolCallId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for ToolCallId {
    type Err = std::convert::Infallible;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(s.to_string()))
    }
}

impl AsRef<str> for ToolCallId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Approval request identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ApprovalRequestId(String);

impl ApprovalRequestId {
    /// Create a new ApprovalRequestId from a string.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Create a new random ApprovalRequestId.
    pub fn generate() -> Self {
        Self(generate_id())
    }

    /// Get the underlying string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ApprovalRequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for ApprovalRequestId {
    type Err = std::convert::Infallible;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(s.to_string()))
    }
}

impl AsRef<str> for ApprovalRequestId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Provider handle key for session storage.
/// Used to store provider-specific resume handles.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProviderHandleKey(String);

impl ProviderHandleKey {
    /// Create a new ProviderHandleKey from a string.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Get the canonical key for a provider family.
    pub fn for_family(family: &str) -> Self {
        Self(format!("provider_handle/{}", family))
    }

    /// Get the underlying string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProviderHandleKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for ProviderHandleKey {
    type Err = std::convert::Infallible;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(s.to_string()))
    }
}

impl AsRef<str> for ProviderHandleKey {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_run_id_generate() {
        let id1 = RunId::generate();
        let id2 = RunId::generate();
        assert_ne!(id1, id2);
        assert!(!id1.as_str().is_empty());
    }

    #[test]
    fn test_run_id_display() {
        let id = RunId::new("run-123");
        assert_eq!(format!("{}", id), "run-123");
    }

    #[test]
    fn test_run_id_from_str() {
        let id: RunId = "run-456".parse().unwrap();
        assert_eq!(id.as_str(), "run-456");
    }

    #[test]
    fn test_run_id_as_ref() {
        let id = RunId::new("run-789");
        let s: &str = id.as_ref();
        assert_eq!(s, "run-789");
    }

    #[test]
    fn test_session_id_generate() {
        let id1 = SessionId::generate();
        let id2 = SessionId::generate();
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_session_id_display() {
        let id = SessionId::new("sess-abc");
        assert_eq!(format!("{}", id), "sess-abc");
    }

    #[test]
    fn test_tool_call_id_generate() {
        let id1 = ToolCallId::generate();
        let id2 = ToolCallId::generate();
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_approval_request_id_generate() {
        let id1 = ApprovalRequestId::generate();
        let id2 = ApprovalRequestId::generate();
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_provider_handle_key_for_family() {
        let key = ProviderHandleKey::for_family("claude");
        assert_eq!(key.as_str(), "provider_handle/claude");
    }

    #[test]
    fn test_provider_handle_key_display() {
        let key = ProviderHandleKey::new("my_handle");
        assert_eq!(format!("{}", key), "my_handle");
    }

    #[test]
    fn test_all_ids_serde() {
        let run_id = RunId::generate();
        let session_id = SessionId::generate();
        let tool_call_id = ToolCallId::generate();
        let approval_id = ApprovalRequestId::generate();

        let run_json = serde_json::to_string(&run_id).unwrap();
        let sess_json = serde_json::to_string(&session_id).unwrap();
        let tc_json = serde_json::to_string(&tool_call_id).unwrap();
        let appr_json = serde_json::to_string(&approval_id).unwrap();

        let parsed_run: RunId = serde_json::from_str(&run_json).unwrap();
        let parsed_sess: SessionId = serde_json::from_str(&sess_json).unwrap();
        let parsed_tc: ToolCallId = serde_json::from_str(&tc_json).unwrap();
        let parsed_appr: ApprovalRequestId = serde_json::from_str(&appr_json).unwrap();

        assert_eq!(run_id, parsed_run);
        assert_eq!(session_id, parsed_sess);
        assert_eq!(tool_call_id, parsed_tc);
        assert_eq!(approval_id, parsed_appr);
    }

    #[test]
    fn test_id_equality() {
        let id1 = RunId::new("same");
        let id2 = RunId::new("same");
        let id3 = RunId::new("different");

        assert_eq!(id1, id2);
        assert_ne!(id1, id3);
    }

    #[test]
    fn test_id_hash() {
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(RunId::new("id1"));
        set.insert(RunId::new("id2"));
        set.insert(RunId::new("id1")); // duplicate

        assert_eq!(set.len(), 2);
    }
}
