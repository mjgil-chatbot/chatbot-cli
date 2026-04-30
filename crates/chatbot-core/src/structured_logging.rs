//! Structured logging for chatbot-cli.
//!
//! Provides correlation ID tracking, structured log fields,
//! and log filtering capabilities.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// Log levels for structured logging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    /// Trace level for detailed debugging.
    Trace,
    /// Debug level for debugging information.
    Debug,
    /// Info level for general information.
    #[default]
    Info,
    /// Warn level for warnings.
    Warn,
    /// Error level for errors.
    Error,
}

impl std::fmt::Display for LogLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LogLevel::Trace => write!(f, "trace"),
            LogLevel::Debug => write!(f, "debug"),
            LogLevel::Info => write!(f, "info"),
            LogLevel::Warn => write!(f, "warn"),
            LogLevel::Error => write!(f, "error"),
        }
    }
}

impl LogLevel {
    /// Convert from tracing Level.
    pub fn from_tracing(level: &tracing::Level) -> Self {
        match *level {
            tracing::Level::TRACE => LogLevel::Trace,
            tracing::Level::DEBUG => LogLevel::Debug,
            tracing::Level::INFO => LogLevel::Info,
            tracing::Level::WARN => LogLevel::Warn,
            tracing::Level::ERROR => LogLevel::Error,
        }
    }
}

/// Structured log field types.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LogFieldValue {
    /// String value.
    String(String),
    /// Integer value.
    Integer(i64),
    /// Float value.
    Float(f64),
    /// Boolean value.
    Boolean(bool),
}

impl From<String> for LogFieldValue {
    fn from(s: String) -> Self {
        LogFieldValue::String(s)
    }
}

impl From<&str> for LogFieldValue {
    fn from(s: &str) -> Self {
        LogFieldValue::String(s.to_string())
    }
}

impl From<i64> for LogFieldValue {
    fn from(i: i64) -> Self {
        LogFieldValue::Integer(i)
    }
}

impl From<f64> for LogFieldValue {
    fn from(f: f64) -> Self {
        LogFieldValue::Float(f)
    }
}

impl From<bool> for LogFieldValue {
    fn from(b: bool) -> Self {
        LogFieldValue::Boolean(b)
    }
}

/// A structured log entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    /// Timestamp of the log entry.
    pub timestamp: DateTime<Utc>,
    /// Log level.
    pub level: LogLevel,
    /// Message.
    pub message: String,
    /// Correlation ID.
    pub correlation_id: Option<String>,
    /// Session ID.
    pub session_id: Option<String>,
    /// Request ID.
    pub request_id: Option<String>,
    /// Tool name if applicable.
    pub tool_name: Option<String>,
    /// Provider name if applicable.
    pub provider_name: Option<String>,
    /// Additional structured fields.
    pub fields: HashMap<String, LogFieldValue>,
}

impl LogEntry {
    /// Create a new log entry.
    pub fn new(level: LogLevel, message: impl Into<String>) -> Self {
        Self {
            timestamp: Utc::now(),
            level,
            message: message.into(),
            correlation_id: None,
            session_id: None,
            request_id: None,
            tool_name: None,
            provider_name: None,
            fields: HashMap::new(),
        }
    }

    /// Create an info log entry.
    pub fn info(message: impl Into<String>) -> Self {
        Self::new(LogLevel::Info, message)
    }

    /// Create a debug log entry.
    pub fn debug(message: impl Into<String>) -> Self {
        Self::new(LogLevel::Debug, message)
    }

    /// Create a warn log entry.
    pub fn warn(message: impl Into<String>) -> Self {
        Self::new(LogLevel::Warn, message)
    }

    /// Create an error log entry.
    pub fn error(message: impl Into<String>) -> Self {
        Self::new(LogLevel::Error, message)
    }

    /// Create a trace log entry.
    pub fn trace(message: impl Into<String>) -> Self {
        Self::new(LogLevel::Trace, message)
    }

    /// Set correlation ID.
    pub fn with_correlation_id(mut self, id: impl Into<String>) -> Self {
        self.correlation_id = Some(id.into());
        self
    }

    /// Set session ID.
    pub fn with_session_id(mut self, id: impl Into<String>) -> Self {
        self.session_id = Some(id.into());
        self
    }

    /// Set request ID.
    pub fn with_request_id(mut self, id: impl Into<String>) -> Self {
        self.request_id = Some(id.into());
        self
    }

    /// Set tool name.
    pub fn with_tool_name(mut self, name: impl Into<String>) -> Self {
        self.tool_name = Some(name.into());
        self
    }

    /// Set provider name.
    pub fn with_provider(mut self, name: impl Into<String>) -> Self {
        self.provider_name = Some(name.into());
        self
    }

    /// Add a field.
    pub fn with_field(mut self, key: impl Into<String>, value: impl Into<LogFieldValue>) -> Self {
        self.fields.insert(key.into(), value.into());
        self
    }

    /// Add multiple fields from a hashmap.
    pub fn with_fields(mut self, fields: HashMap<String, LogFieldValue>) -> Self {
        self.fields.extend(fields);
        self
    }
}

/// Request context for logging.
#[derive(Debug, Clone)]
pub struct RequestLogContext {
    /// Correlation ID.
    pub correlation_id: String,
    /// Session ID.
    pub session_id: Option<String>,
    /// Request ID.
    pub request_id: Option<String>,
}

impl RequestLogContext {
    /// Create a new request context.
    pub fn new(correlation_id: String) -> Self {
        Self {
            correlation_id,
            session_id: None,
            request_id: None,
        }
    }

    /// Create from a trace context.
    pub fn from_trace_context(trace: &crate::otlp_tracing::TraceContext) -> Self {
        Self {
            correlation_id: trace.correlation_id.clone(),
            session_id: None,
            request_id: trace.parent_trace_id.clone(),
        }
    }

    /// Set session ID.
    pub fn with_session_id(mut self, id: String) -> Self {
        self.session_id = Some(id);
        self
    }

    /// Set request ID.
    pub fn with_request_id(mut self, id: String) -> Self {
        self.request_id = Some(id);
        self
    }

    /// Apply context to a log entry.
    pub fn apply_to(&self, entry: &mut LogEntry) {
        entry.correlation_id = Some(self.correlation_id.clone());
        if let Some(ref session_id) = self.session_id {
            entry.session_id = Some(session_id.clone());
        }
        if let Some(ref request_id) = self.request_id {
            entry.request_id = Some(request_id.clone());
        }
    }
}

/// Log filter for filtering logs by correlation ID.
#[derive(Debug, Clone, Default)]
pub struct LogFilter {
    /// Correlation IDs to include.
    correlation_ids: Vec<String>,
    /// Minimum log level.
    min_level: LogLevel,
    /// Session IDs to include.
    session_ids: Vec<String>,
}

impl LogFilter {
    /// Create a new log filter.
    pub fn new() -> Self {
        Self {
            correlation_ids: Vec::new(),
            min_level: LogLevel::Debug,
            session_ids: Vec::new(),
        }
    }

    /// Add a correlation ID to filter.
    pub fn with_correlation_id(mut self, id: impl Into<String>) -> Self {
        self.correlation_ids.push(id.into());
        self
    }

    /// Add a session ID to filter.
    pub fn with_session_id(mut self, id: impl Into<String>) -> Self {
        self.session_ids.push(id.into());
        self
    }

    /// Set minimum log level.
    pub fn with_min_level(mut self, level: LogLevel) -> Self {
        self.min_level = level;
        self
    }

    /// Check if a log entry passes the filter.
    pub fn accepts(&self, entry: &LogEntry) -> bool {
        // Check level
        if entry.level < self.min_level {
            return false;
        }

        // Check correlation IDs
        if !self.correlation_ids.is_empty()
            && entry
                .correlation_id
                .as_ref()
                .map_or(true, |id| !self.correlation_ids.contains(id))
        {
            return false;
        }

        // Check session IDs
        if !self.session_ids.is_empty()
            && entry
                .session_id
                .as_ref()
                .map_or(true, |id| !self.session_ids.contains(id))
        {
            return false;
        }

        true
    }

    /// Clear all filters.
    pub fn clear(&mut self) {
        self.correlation_ids.clear();
        self.session_ids.clear();
        self.min_level = LogLevel::Debug;
    }
}

/// Sequence number generator for log ordering.
static LOG_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Generate a unique log sequence number.
pub fn next_log_sequence() -> u64 {
    LOG_SEQUENCE.fetch_add(1, Ordering::Relaxed)
}

/// Format a log entry as a structured string.
pub fn format_log_entry(entry: &LogEntry) -> String {
    let mut parts = vec![
        format!("ts={}", entry.timestamp.to_rfc3339()),
        format!("level={}", entry.level),
        format!("msg=\"{}\"", entry.message.replace('"', "\\\"")),
    ];

    if let Some(ref cid) = entry.correlation_id {
        parts.push(format!("correlation_id={}", cid));
    }
    if let Some(ref sid) = entry.session_id {
        parts.push(format!("session_id={}", sid));
    }
    if let Some(ref rid) = entry.request_id {
        parts.push(format!("request_id={}", rid));
    }
    if let Some(ref tool) = entry.tool_name {
        parts.push(format!("tool={}", tool));
    }
    if let Some(ref provider) = entry.provider_name {
        parts.push(format!("provider={}", provider));
    }

    for (key, value) in &entry.fields {
        let value_str = match value {
            LogFieldValue::String(s) => format!("\"{}\"", s.replace('"', "\\\"")),
            LogFieldValue::Integer(i) => i.to_string(),
            LogFieldValue::Float(f) => f.to_string(),
            LogFieldValue::Boolean(b) => b.to_string(),
        };
        parts.push(format!("{}={}", key, value_str));
    }

    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_log_level_display() {
        assert_eq!(format!("{}", LogLevel::Trace), "trace");
        assert_eq!(format!("{}", LogLevel::Debug), "debug");
        assert_eq!(format!("{}", LogLevel::Info), "info");
        assert_eq!(format!("{}", LogLevel::Warn), "warn");
        assert_eq!(format!("{}", LogLevel::Error), "error");
    }

    #[test]
    fn test_log_level_default() {
        assert_eq!(LogLevel::default(), LogLevel::Info);
    }

    #[test]
    fn test_log_entry_new() {
        let entry = LogEntry::new(LogLevel::Info, "test message");
        assert_eq!(entry.level, LogLevel::Info);
        assert_eq!(entry.message, "test message");
        assert!(entry.correlation_id.is_none());
        assert!(entry.fields.is_empty());
    }

    #[test]
    fn test_log_entry_builder() {
        let entry = LogEntry::info("hello")
            .with_correlation_id("corr-123")
            .with_session_id("session-456")
            .with_tool_name("read_file")
            .with_field("bytes", 1024);

        assert_eq!(entry.correlation_id, Some("corr-123".to_string()));
        assert_eq!(entry.session_id, Some("session-456".to_string()));
        assert_eq!(entry.tool_name, Some("read_file".to_string()));
        assert_eq!(
            entry.fields.get("bytes"),
            Some(&LogFieldValue::Integer(1024))
        );
    }

    #[test]
    fn test_log_entry_convenience_methods() {
        let info = LogEntry::info("info");
        assert_eq!(info.level, LogLevel::Info);

        let debug = LogEntry::debug("debug");
        assert_eq!(debug.level, LogLevel::Debug);

        let warn = LogEntry::warn("warn");
        assert_eq!(warn.level, LogLevel::Warn);

        let error = LogEntry::error("error");
        assert_eq!(error.level, LogLevel::Error);

        let trace = LogEntry::trace("trace");
        assert_eq!(trace.level, LogLevel::Trace);
    }

    #[test]
    fn test_request_log_context_new() {
        let ctx = RequestLogContext::new("corr-123".to_string());
        assert_eq!(ctx.correlation_id, "corr-123");
        assert!(ctx.session_id.is_none());
        assert!(ctx.request_id.is_none());
    }

    #[test]
    fn test_request_log_context_builder() {
        let ctx = RequestLogContext::new("corr-123".to_string())
            .with_session_id("session-456".to_string())
            .with_request_id("req-789".to_string());

        assert_eq!(ctx.correlation_id, "corr-123");
        assert_eq!(ctx.session_id, Some("session-456".to_string()));
        assert_eq!(ctx.request_id, Some("req-789".to_string()));
    }

    #[test]
    fn test_request_log_context_apply_to() {
        let ctx = RequestLogContext::new("corr-123".to_string())
            .with_session_id("session-456".to_string());

        let mut entry = LogEntry::info("test");
        ctx.apply_to(&mut entry);

        assert_eq!(entry.correlation_id, Some("corr-123".to_string()));
        assert_eq!(entry.session_id, Some("session-456".to_string()));
    }

    #[test]
    fn test_log_filter_default() {
        let filter = LogFilter::default();
        assert!(filter.correlation_ids.is_empty());
        assert!(filter.session_ids.is_empty());
        assert_eq!(filter.min_level, LogLevel::Info);
    }

    #[test]
    fn test_log_filter_level() {
        let filter = LogFilter::new().with_min_level(LogLevel::Error);

        let info = LogEntry::info("info");
        let error = LogEntry::error("error");

        assert!(!filter.accepts(&info));
        assert!(filter.accepts(&error));
    }

    #[test]
    fn test_log_filter_correlation_id() {
        let filter = LogFilter::new()
            .with_correlation_id("corr-123")
            .with_correlation_id("corr-456");

        let entry1 = LogEntry::info("test").with_correlation_id("corr-123");
        let entry2 = LogEntry::info("test").with_correlation_id("corr-789");

        assert!(filter.accepts(&entry1));
        assert!(!filter.accepts(&entry2));
    }

    #[test]
    fn test_log_filter_session_id() {
        let filter = LogFilter::new().with_session_id("session-123");

        let entry1 = LogEntry::info("test").with_session_id("session-123");
        let entry2 = LogEntry::info("test").with_session_id("session-456");

        assert!(filter.accepts(&entry1));
        assert!(!filter.accepts(&entry2));
    }

    #[test]
    fn test_log_filter_clear() {
        let mut filter = LogFilter::new()
            .with_correlation_id("corr-123")
            .with_min_level(LogLevel::Error);

        filter.clear();

        assert!(filter.correlation_ids.is_empty());
        assert_eq!(filter.min_level, LogLevel::Debug);
    }

    #[test]
    fn test_format_log_entry() {
        let entry = LogEntry::info("test message")
            .with_correlation_id("corr-123")
            .with_tool_name("read_file")
            .with_field("size", 1024i64);

        let formatted = format_log_entry(&entry);

        assert!(formatted.contains("level=info"));
        assert!(formatted.contains("msg=\"test message\""));
        assert!(formatted.contains("correlation_id=corr-123"));
        assert!(formatted.contains("tool=read_file"));
        assert!(formatted.contains("size=1024"));
    }

    #[test]
    fn test_log_field_value_from_types() {
        let s: LogFieldValue = "hello".into();
        assert!(matches!(s, LogFieldValue::String(_)));

        let i: LogFieldValue = 42i64.into();
        assert!(matches!(i, LogFieldValue::Integer(42)));

        let f: LogFieldValue = std::f64::consts::PI.into();
        assert!(matches!(f, LogFieldValue::Float(std::f64::consts::PI)));

        let b: LogFieldValue = true.into();
        assert!(matches!(b, LogFieldValue::Boolean(true)));
    }

    #[test]
    fn test_next_log_sequence() {
        let seq1 = next_log_sequence();
        let seq2 = next_log_sequence();
        assert!(seq2 > seq1);
    }
}
