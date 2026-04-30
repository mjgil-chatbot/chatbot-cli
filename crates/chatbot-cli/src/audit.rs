use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLog {
    pub entries: Vec<AuditEntry>,
    pub metadata: AuditMetadata,
    pub export_info: ExportInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub timestamp: DateTime<Utc>,
    pub event_type: AuditEventType,
    pub session_id: String,
    pub actor: AuditActor,
    pub action: AuditAction,
    pub resource: Option<AuditResource>,
    pub outcome: AuditOutcome,
    pub metadata: HashMap<String, String>,
    pub redacted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuditEventType {
    SessionStart,
    SessionEnd,
    MessageSent,
    MessageReceived,
    ToolInvocation,
    ToolResult,
    ApprovalRequested,
    ApprovalGranted,
    ApprovalDenied,
    FileRead,
    FileWrite,
    FileDelete,
    ShellCommand,
    Checkout,
    PolicyViolation,
    ConfigChange,
    CredentialAccess,
}

impl AuditEventType {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuditEventType::SessionStart => "session_start",
            AuditEventType::SessionEnd => "session_end",
            AuditEventType::MessageSent => "message_sent",
            AuditEventType::MessageReceived => "message_received",
            AuditEventType::ToolInvocation => "tool_invocation",
            AuditEventType::ToolResult => "tool_result",
            AuditEventType::ApprovalRequested => "approval_requested",
            AuditEventType::ApprovalGranted => "approval_granted",
            AuditEventType::ApprovalDenied => "approval_denied",
            AuditEventType::FileRead => "file_read",
            AuditEventType::FileWrite => "file_write",
            AuditEventType::FileDelete => "file_delete",
            AuditEventType::ShellCommand => "shell_command",
            AuditEventType::Checkout => "checkout",
            AuditEventType::PolicyViolation => "policy_violation",
            AuditEventType::ConfigChange => "config_change",
            AuditEventType::CredentialAccess => "credential_access",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditActor {
    pub actor_type: String,
    pub actor_id: Option<String>,
    pub actor_name: Option<String>,
}

impl AuditActor {
    pub fn new_user(user_id: &str) -> Self {
        Self {
            actor_type: "user".to_string(),
            actor_id: Some(user_id.to_string()),
            actor_name: None,
        }
    }

    pub fn new_agent(agent_id: &str) -> Self {
        Self {
            actor_type: "agent".to_string(),
            actor_id: Some(agent_id.to_string()),
            actor_name: None,
        }
    }

    pub fn new_system() -> Self {
        Self {
            actor_type: "system".to_string(),
            actor_id: None,
            actor_name: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditAction {
    pub action_type: String,
    pub description: String,
    pub tool_name: Option<String>,
    pub args: Option<HashMap<String, String>>,
}

impl AuditAction {
    pub fn new(action_type: &str, description: &str) -> Self {
        Self {
            action_type: action_type.to_string(),
            description: description.to_string(),
            tool_name: None,
            args: None,
        }
    }

    pub fn with_tool(mut self, tool: &str) -> Self {
        self.tool_name = Some(tool.to_string());
        self
    }

    pub fn with_args(mut self, args: HashMap<String, String>) -> Self {
        self.args = Some(args);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditResource {
    pub resource_type: String,
    pub resource_path: Option<String>,
    pub resource_id: Option<String>,
}

impl AuditResource {
    pub fn file(path: &str) -> Self {
        Self {
            resource_type: "file".to_string(),
            resource_path: Some(path.to_string()),
            resource_id: None,
        }
    }

    pub fn session(session_id: &str) -> Self {
        Self {
            resource_type: "session".to_string(),
            resource_path: None,
            resource_id: Some(session_id.to_string()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuditOutcome {
    Success,
    Failure,
    Denied,
    Pending,
}

impl AuditOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuditOutcome::Success => "success",
            AuditOutcome::Failure => "failure",
            AuditOutcome::Denied => "denied",
            AuditOutcome::Pending => "pending",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditMetadata {
    pub export_id: String,
    pub exported_at: DateTime<Utc>,
    pub exported_by: String,
    pub time_range_start: Option<DateTime<Utc>>,
    pub time_range_end: Option<DateTime<Utc>>,
    pub total_entries: usize,
    pub organization: Option<String>,
    pub compliance_framework: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportInfo {
    pub format: ExportFormat,
    pub version: String,
    pub redaction_applied: bool,
    pub filters_applied: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportFormat {
    Json,
    Csv,
    Syslog,
    Cef,
}

impl ExportFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            ExportFormat::Json => "json",
            ExportFormat::Csv => "csv",
            ExportFormat::Syslog => "log",
            ExportFormat::Cef => "cef",
        }
    }
}

pub struct AuditExporter {
    pub redaction_patterns: Vec<RedactionPattern>,
    pub default_fields: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RedactionPattern {
    pub pattern: String,
    pub replacement: String,
    pub field: Option<String>,
}

impl Default for AuditExporter {
    fn default() -> Self {
        Self {
            redaction_patterns: vec![
                RedactionPattern {
                    pattern: r"sk-[a-zA-Z0-9]{20,}".to_string(),
                    replacement: "[API_KEY_REDACTED]".to_string(),
                    field: None,
                },
                RedactionPattern {
                    pattern: r"ghp_[a-zA-Z0-9]{36}".to_string(),
                    replacement: "[GITHUB_TOKEN_REDACTED]".to_string(),
                    field: None,
                },
                RedactionPattern {
                    pattern: r" Bearer [a-zA-Z0-9\-_]+".to_string(),
                    replacement: " Bearer [REDACTED]".to_string(),
                    field: None,
                },
                RedactionPattern {
                    pattern: r"password\s*=\s*[^ ]+".to_string(),
                    replacement: "password=[REDACTED]".to_string(),
                    field: None,
                },
            ],
            default_fields: vec![
                "timestamp".to_string(),
                "event_type".to_string(),
                "session_id".to_string(),
                "actor".to_string(),
                "action".to_string(),
                "outcome".to_string(),
            ],
        }
    }
}

impl AuditExporter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_redaction_pattern(&mut self, pattern: RedactionPattern) {
        self.redaction_patterns.push(pattern);
    }

    pub fn redact_value(&self, value: &str) -> String {
        let mut result = value.to_string();
        for redaction in &self.redaction_patterns {
            if let Ok(re) = Regex::new(&redaction.pattern) {
                result = re.replace_all(&result, &redaction.replacement).to_string();
            }
        }
        result
    }

    pub fn redact_entry(&self, entry: &mut AuditEntry) {
        entry.redacted = true;

        if let Some(ref args) = entry.action.args {
            let mut redacted_args = HashMap::new();
            for (key, value) in args {
                redacted_args.insert(key.clone(), self.redact_value(value));
            }
            entry.action.args = Some(redacted_args);
        }

        for (_key, value) in entry.metadata.iter_mut() {
            *value = self.redact_value(value);
        }
    }

    pub fn export_to_json(&self, audit: &AuditLog) -> Result<String, String> {
        serde_json::to_string_pretty(audit)
            .map_err(|e| format!("Failed to serialize audit log: {}", e))
    }

    pub fn export_to_csv(&self, audit: &AuditLog) -> String {
        let mut csv = String::new();

        csv.push_str("timestamp,event_type,session_id,actor_type,actor_id,action_type,description,outcome,redacted\n");

        for entry in &audit.entries {
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{}\n",
                entry.timestamp.to_rfc3339(),
                entry.event_type.as_str(),
                entry.session_id,
                entry.actor.actor_type,
                entry.actor.actor_id.as_deref().unwrap_or(""),
                entry.action.action_type,
                self.escape_csv_field(&entry.action.description),
                entry.outcome.as_str(),
                entry.redacted
            ));
        }

        csv
    }

    fn escape_csv_field(&self, field: &str) -> String {
        if field.contains(',') || field.contains('"') || field.contains('\n') {
            format!("\"{}\"", field.replace('"', "\"\""))
        } else {
            field.to_string()
        }
    }

    pub fn export_to_syslog(&self, audit: &AuditLog) -> String {
        let mut output = String::new();

        for entry in &audit.entries {
            let priority = match entry.outcome {
                AuditOutcome::Success => "<134>",
                AuditOutcome::Failure => "<131>",
                AuditOutcome::Denied => "<140>",
                AuditOutcome::Pending => "<129>",
            };

            let msg = format!(
                "[chatbot-cli] {} {} {} {}",
                entry.timestamp.format("%Y-%m-%dT%H:%M:%S%.3fZ"),
                entry.event_type.as_str(),
                entry.actor.actor_type,
                entry.action.description
            );

            output.push_str(&format!("{} {}\n", priority, msg));
        }

        output
    }

    pub fn export_to_cef(&self, audit: &AuditLog) -> String {
        let mut cef = String::new();

        for entry in &audit.entries {
            let severity = match entry.outcome {
                AuditOutcome::Success => 0,
                AuditOutcome::Failure => 7,
                AuditOutcome::Denied => 9,
                AuditOutcome::Pending => 1,
            };

            let extensions = if let Some(ref args) = entry.action.args {
                args.iter()
                    .map(|(k, v)| format!("{}={}", k, v))
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                String::new()
            };

            let line = format!(
                "CEF:0|chatbot-cli|audit|1.0|{}|{}|{}|{} src={} dst={} {}",
                entry.event_type.as_str(),
                self.escape_cef_field(&entry.action.description),
                severity,
                entry.actor.actor_id.as_deref().unwrap_or("unknown"),
                entry.session_id,
                "",
                extensions
            );

            cef.push_str(&line);
            cef.push('\n');
        }

        cef
    }

    fn escape_cef_field(&self, field: &str) -> String {
        field.replace('\\', "\\\\").replace('|', "\\|")
    }

    pub fn export(&self, audit: &AuditLog, format: ExportFormat) -> Result<String, String> {
        match format {
            ExportFormat::Json => self.export_to_json(audit),
            ExportFormat::Csv => Ok(self.export_to_csv(audit)),
            ExportFormat::Syslog => Ok(self.export_to_syslog(audit)),
            ExportFormat::Cef => Ok(self.export_to_cef(audit)),
        }
    }

    pub fn create_export(
        &self,
        entries: Vec<AuditEntry>,
        export_id: &str,
        exported_by: &str,
        format: ExportFormat,
    ) -> AuditLog {
        let total_entries = entries.len();

        let redacted_entries: Vec<AuditEntry> = entries
            .into_iter()
            .map(|mut entry| {
                self.redact_entry(&mut entry);
                entry
            })
            .collect();

        AuditLog {
            entries: redacted_entries,
            metadata: AuditMetadata {
                export_id: export_id.to_string(),
                exported_at: chrono::Utc::now(),
                exported_by: exported_by.to_string(),
                time_range_start: None,
                time_range_end: None,
                total_entries,
                organization: None,
                compliance_framework: None,
            },
            export_info: ExportInfo {
                format,
                version: "1.0".to_string(),
                redaction_applied: true,
                filters_applied: Vec::new(),
            },
        }
    }
}

pub struct AuditFilter {
    pub time_range: Option<(DateTime<Utc>, DateTime<Utc>)>,
    pub event_types: Option<Vec<AuditEventType>>,
    pub session_ids: Option<Vec<String>>,
    pub actors: Option<Vec<String>>,
    pub outcomes: Option<Vec<AuditOutcome>>,
}

impl AuditFilter {
    pub fn new() -> Self {
        Self {
            time_range: None,
            event_types: None,
            session_ids: None,
            actors: None,
            outcomes: None,
        }
    }

    pub fn with_time_range(mut self, start: DateTime<Utc>, end: DateTime<Utc>) -> Self {
        self.time_range = Some((start, end));
        self
    }

    pub fn with_event_types(mut self, types: Vec<AuditEventType>) -> Self {
        self.event_types = Some(types);
        self
    }

    pub fn with_session_ids(mut self, ids: Vec<String>) -> Self {
        self.session_ids = Some(ids);
        self
    }

    pub fn with_outcomes(mut self, outcomes: Vec<AuditOutcome>) -> Self {
        self.outcomes = Some(outcomes);
        self
    }

    pub fn apply(&self, entries: Vec<AuditEntry>) -> Vec<AuditEntry> {
        entries
            .into_iter()
            .filter(|entry| self.matches(entry))
            .collect()
    }

    fn matches(&self, entry: &AuditEntry) -> bool {
        if let Some((start, end)) = self.time_range {
            if entry.timestamp < start || entry.timestamp > end {
                return false;
            }
        }

        if let Some(ref types) = self.event_types {
            if !types.contains(&entry.event_type) {
                return false;
            }
        }

        if let Some(ref ids) = self.session_ids {
            if !ids.contains(&entry.session_id) {
                return false;
            }
        }

        if let Some(ref outcomes) = self.outcomes {
            if !outcomes.contains(&entry.outcome) {
                return false;
            }
        }

        true
    }
}

impl Default for AuditFilter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_entry() -> AuditEntry {
        AuditEntry {
            timestamp: chrono::Utc::now(),
            event_type: AuditEventType::ToolInvocation,
            session_id: "session-123".to_string(),
            actor: AuditActor::new_user("user-1"),
            action: AuditAction::new("execute", "Invoked tool ReadFile").with_tool("ReadFile"),
            resource: Some(AuditResource::file("/workspace/src/main.rs")),
            outcome: AuditOutcome::Success,
            metadata: HashMap::new(),
            redacted: false,
        }
    }

    #[test]
    fn test_audit_exporter_redact_api_key() {
        let exporter = AuditExporter::new();
        let value = "The API key is sk-1234567890abcdefghijklmnop";
        let redacted = exporter.redact_value(value);
        assert!(redacted.contains("[API_KEY_REDACTED]"));
        assert!(!redacted.contains("sk-1234567890"));
    }

    #[test]
    fn test_audit_exporter_redact_github_token() {
        let exporter = AuditExporter::new();
        let value = "Using token ghp_1234567890abcdefghijklmnopqrstuvwxyz";
        let redacted = exporter.redact_value(value);
        assert!(redacted.contains("[GITHUB_TOKEN_REDACTED]"));
        assert!(!redacted.contains("ghp_1234567890"));
    }

    #[test]
    fn test_audit_exporter_csv_export() {
        let exporter = AuditExporter::new();
        let log = exporter.create_export(
            vec![create_test_entry()],
            "export-1",
            "test-user",
            ExportFormat::Csv,
        );

        let csv = exporter.export_to_csv(&log);
        assert!(csv.contains("timestamp,event_type"));
        assert!(csv.contains("session-123"));
    }

    #[test]
    fn test_audit_exporter_json_export() {
        let exporter = AuditExporter::new();
        let log = exporter.create_export(
            vec![create_test_entry()],
            "export-1",
            "test-user",
            ExportFormat::Json,
        );

        let json = exporter.export_to_json(&log).unwrap();
        assert!(
            json.contains("session-123"),
            "JSON should contain session-123"
        );
        assert!(
            json.contains("redacted"),
            "JSON should contain redacted field"
        );
    }

    #[test]
    fn test_audit_exporter_syslog_export() {
        let exporter = AuditExporter::new();
        let log = exporter.create_export(
            vec![create_test_entry()],
            "export-1",
            "test-user",
            ExportFormat::Syslog,
        );

        let syslog = exporter.export_to_syslog(&log);
        assert!(syslog.contains("[chatbot-cli]"));
        assert!(syslog.contains("tool_invocation"));
    }

    #[test]
    fn test_audit_exporter_cef_export() {
        let exporter = AuditExporter::new();
        let log = exporter.create_export(
            vec![create_test_entry()],
            "export-1",
            "test-user",
            ExportFormat::Cef,
        );

        let cef = exporter.export_to_cef(&log);
        assert!(cef.contains("CEF:0"));
        assert!(cef.contains("tool_invocation"));
    }

    #[test]
    fn test_audit_filter_time_range() {
        let start = DateTime::from_timestamp(1_700_000_000, 0).unwrap();
        let end = start + chrono::Duration::hours(1);
        let second = chrono::Duration::seconds(1);
        let entries = [start - second, start, end, end + second]
            .into_iter()
            .map(|timestamp| AuditEntry {
                timestamp,
                ..create_test_entry()
            })
            .collect();
        let filtered = AuditFilter::new()
            .with_time_range(start, end)
            .apply(entries);
        let timestamps: Vec<_> = filtered.into_iter().map(|entry| entry.timestamp).collect();
        assert_eq!(timestamps, [start, end]);
    }

    #[test]
    fn test_audit_filter_outcomes() {
        let filter = AuditFilter::new().with_outcomes(vec![AuditOutcome::Denied]);

        let denied_entry = create_test_entry();
        let entries = vec![denied_entry];
        let filtered = filter.apply(entries);

        assert!(filtered.is_empty());
    }

    #[test]
    fn test_audit_actor_user() {
        let actor = AuditActor::new_user("user-123");
        assert_eq!(actor.actor_type, "user");
        assert_eq!(actor.actor_id, Some("user-123".to_string()));
    }

    #[test]
    fn test_audit_actor_agent() {
        let actor = AuditActor::new_agent("agent-456");
        assert_eq!(actor.actor_type, "agent");
    }

    #[test]
    fn test_audit_resource_file() {
        let resource = AuditResource::file("/workspace/src/main.rs");
        assert_eq!(resource.resource_type, "file");
        assert!(resource.resource_path.is_some());
    }

    #[test]
    fn test_audit_action_with_tool() {
        let action = AuditAction::new("execute", "Run tool").with_tool("Shell");
        assert_eq!(action.tool_name, Some("Shell".to_string()));
    }

    #[test]
    fn test_audit_outcome_as_str() {
        assert_eq!(AuditOutcome::Success.as_str(), "success");
        assert_eq!(AuditOutcome::Denied.as_str(), "denied");
    }

    #[test]
    fn test_audit_event_type_as_str() {
        assert_eq!(AuditEventType::SessionStart.as_str(), "session_start");
        assert_eq!(AuditEventType::ToolInvocation.as_str(), "tool_invocation");
    }

    #[test]
    fn test_export_format_extension() {
        assert_eq!(ExportFormat::Json.extension(), "json");
        assert_eq!(ExportFormat::Csv.extension(), "csv");
    }

    #[test]
    fn test_csv_escape_field() {
        let exporter = AuditExporter::new();
        assert_eq!(exporter.escape_csv_field("normal"), "normal");
        assert_eq!(exporter.escape_csv_field("with,comma"), "\"with,comma\"");
        assert_eq!(
            exporter.escape_csv_field("with\"quote"),
            "\"with\"\"quote\""
        );
    }
}
