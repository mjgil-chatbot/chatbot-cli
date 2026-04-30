use anyhow::{anyhow, Result};
use serde_json;

use crate::app_dirs::AppDirs;
use chatbot_state::{SessionIndex, TranscriptStore};

use crate::export_session::types::{ExportFormat, SessionExporter, ExportResult};

impl SessionExporter {
    pub fn new(session_id: String, format: ExportFormat, redact: bool) -> Result<Self> {
        let app_dirs = AppDirs::new().ok();
        Ok(Self {
            session_id,
            format,
            redact,
            app_dirs,
        })
    }

    pub fn export(&self) -> Result<ExportResult> {
        let app_dirs = self
            .app_dirs
            .as_ref()
            .ok_or_else(|| anyhow!("Failed to resolve app directories"))?;

        let target_id = self.resolve_session_id(app_dirs)?;

        let session_path = app_dirs.session_path(&target_id);
        if !session_path.exists() {
            return Err(anyhow!(
                "Session not found: '{}' (session file does not exist)",
                target_id
            ));
        }

        let store = TranscriptStore::new(session_path).map_err(|e| {
            anyhow!(
                "Failed to open transcript for session '{}': {}",
                target_id,
                e
            )
        })?;

        let events = store.read_all()?;
        let content = self.render_export(&events);

        let result = ExportResult {
            session_id: target_id,
            format: self.format.clone(),
            entries_count: content.lines().count(),
            size_bytes: content.len(),
        };

        println!(
            "Exported {} entries ({} bytes)",
            result.entries_count, result.size_bytes
        );
        Ok(result)
    }

    fn resolve_session_id(&self, app_dirs: &AppDirs) -> Result<String> {
        if self.session_id.is_empty() || self.session_id == "last" {
            return self.resolve_last_session(app_dirs);
        }

        let mut index = SessionIndex::new(app_dirs.state_dir());
        index.load()?;

        if index.get(&self.session_id).is_some() {
            Ok(self.session_id.clone())
        } else {
            Err(anyhow!(
                "Session not found: '{}' (not in session index)",
                self.session_id
            ))
        }
    }

    fn resolve_last_session(&self, app_dirs: &AppDirs) -> Result<String> {
        let mut index = SessionIndex::new(app_dirs.state_dir());
        index.load()?;

        let newest = index
            .newest_session()
            .ok_or_else(|| anyhow!("No sessions found"))?;

        println!("Resolved 'last' to session: {}", newest.session_id);
        Ok(newest.session_id.clone())
    }

    fn render_export(&self, events: &[chatbot_state::TranscriptEvent]) -> String {
        match self.format {
            ExportFormat::Jsonl => self.render_jsonl(events),
            ExportFormat::Markdown => self.render_markdown(events),
            ExportFormat::RedactedAudit => self.render_redacted_audit(events),
            ExportFormat::MachineReadable => self.render_machine_readable(events),
        }
    }

    fn render_jsonl(&self, events: &[chatbot_state::TranscriptEvent]) -> String {
        let mut output = String::new();
        for event in events {
            if let Ok(json) = serde_json::to_string(event) {
                output.push_str(&json);
                output.push('\n');
            }
        }
        output
    }

    fn render_markdown(&self, events: &[chatbot_state::TranscriptEvent]) -> String {
        let mut output = String::new();
        output.push_str("# Session Transcript\n\n");

        for event in events {
            let line = self.format_event_as_markdown(event);
            if !line.is_empty() {
                output.push_str(&line);
                output.push('\n');
            }
        }
        output
    }

    fn format_event_as_markdown(&self, event: &chatbot_state::TranscriptEvent) -> String {
        let content = match event {
            chatbot_state::TranscriptEvent::Message { role, content, .. } => {
                let content = if self.redact {
                    Self::redact_secrets(content)
                } else {
                    content.clone()
                };
                format!("**[{}]**: {}", role, content)
            }
            chatbot_state::TranscriptEvent::ToolUse {
                tool_name,
                tool_call_id,
                ..
            } => {
                let content = if self.redact {
                    format!(
                        "`{}` (call: `{}`)",
                        tool_name,
                        Self::redact_secrets(tool_call_id)
                    )
                } else {
                    format!("`{}` (call: `{}`)", tool_name, tool_call_id)
                };
                format!("**ToolUse**: {}", content)
            }
            chatbot_state::TranscriptEvent::ToolResult {
                tool_call_id,
                success,
                output,
                ..
            } => {
                let status = if *success { "ok" } else { "FAILED" };
                let output = if self.redact {
                    Self::redact_secrets(output)
                } else {
                    output.clone()
                };
                format!(
                    "**ToolResult** [{}] call `{}`: {}",
                    status, tool_call_id, output
                )
            }
            chatbot_state::TranscriptEvent::Usage {
                input_tokens,
                output_tokens,
                total_tokens,
                ..
            } => {
                format!(
                    "**Usage**: {} input, {} output, {} total",
                    input_tokens, output_tokens, total_tokens
                )
            }
            chatbot_state::TranscriptEvent::Checkpoint {
                checkpoint_id,
                description,
                files_changed,
                ..
            } => {
                let files = if files_changed.is_empty() {
                    "no files".to_string()
                } else {
                    files_changed.join(", ")
                };
                format!(
                    "**Checkpoint** `{}`: {} (files: {})",
                    checkpoint_id, description, files
                )
            }
            chatbot_state::TranscriptEvent::FinalResult {
                summary,
                tool_count,
                ..
            } => {
                let summary = if self.redact {
                    Self::redact_secrets(summary)
                } else {
                    summary.clone()
                };
                format!("**FinalResult** ({} tools): {}", tool_count, summary)
            }
            chatbot_state::TranscriptEvent::SessionStart {
                session_id,
                working_directory,
                ..
            } => {
                let cwd_str = if self.redact {
                    String::from("[REDACTED]")
                } else {
                    working_directory.to_string_lossy().into_owned()
                };
                format!("**SessionStart**: id=`{}`, cwd=`{}`", session_id, cwd_str)
            }
            chatbot_state::TranscriptEvent::SessionEnd {
                session_id, reason, ..
            } => {
                format!("**SessionEnd**: id=`{}`, reason={}", session_id, reason)
            }
            chatbot_state::TranscriptEvent::Error {
                error_type,
                message,
                recoverable,
                ..
            } => {
                let message = if self.redact {
                    Self::redact_secrets(message)
                } else {
                    message.clone()
                };
                format!(
                    "**Error** [{}] {}: {}",
                    error_type,
                    if *recoverable { "recoverable" } else { "fatal" },
                    message
                )
            }
            chatbot_state::TranscriptEvent::Approval {
                tool_name,
                approved,
                reason,
                ..
            } => {
                let decision = if *approved { "APPROVED" } else { "DENIED" };
                match reason {
                    Some(r) => {
                        let r = if self.redact {
                            Self::redact_secrets(r)
                        } else {
                            r.clone()
                        };
                        format!("**Approval** {} `{}`: {}", decision, tool_name, r)
                    }
                    None => format!("**Approval** {} `{}`", decision, tool_name),
                }
            }
            chatbot_state::TranscriptEvent::ShellCommand {
                command, exit_code, ..
            } => {
                let exit_str = exit_code
                    .map(|c| format!(" [exit={}]", c))
                    .unwrap_or_default();
                let command = if self.redact {
                    Self::redact_secrets(command)
                } else {
                    command.clone()
                };
                format!(
                    "**Shell**{}{}: `{}`",
                    if self.redact { "[REDACTED]" } else { "" },
                    exit_str,
                    command
                )
            }
            chatbot_state::TranscriptEvent::ModelRequest {
                model,
                message_count,
                tool_count,
                ..
            } => {
                let tools_str = tool_count
                    .map(|t| format!(", {} tools", t))
                    .unwrap_or_default();
                format!(
                    "**ModelRequest**: model=`{}`, {} messages{}",
                    model, message_count, tools_str
                )
            }
            chatbot_state::TranscriptEvent::ApprovalRequired {
                tool_name,
                risk_class,
                ..
            } => {
                format!(
                    "**ApprovalRequired**: `{}` (risk: {})",
                    tool_name, risk_class
                )
            }
        };
        content
    }

    fn render_redacted_audit(&self, events: &[chatbot_state::TranscriptEvent]) -> String {
        let mut output = String::new();
        output.push_str("# Redacted Audit Log\n\n");

        for event in events {
            let line = self.format_event_as_redacted_line(event);
            if !line.is_empty() {
                output.push_str(&line);
                output.push('\n');
            }
        }
        output
    }

    fn format_event_as_redacted_line(&self, event: &chatbot_state::TranscriptEvent) -> String {
        match event {
            chatbot_state::TranscriptEvent::Message {
                role,
                content,
                timestamp,
            } => {
                format!(
                    "[{}] {}: {}",
                    timestamp,
                    role,
                    Self::redact_secrets(content)
                )
            }
            chatbot_state::TranscriptEvent::ToolUse {
                tool_name,
                tool_call_id,
                timestamp,
                ..
            } => {
                format!(
                    "[{}] TOOL_USE {} call_id={}",
                    timestamp,
                    tool_name,
                    Self::redact_secrets(tool_call_id)
                )
            }
            chatbot_state::TranscriptEvent::ToolResult {
                tool_call_id,
                success,
                output,
                timestamp,
            } => {
                format!(
                    "[{}] TOOL_RESULT {} call_id={}: {}",
                    timestamp,
                    if *success { "OK" } else { "FAIL" },
                    Self::redact_secrets(tool_call_id),
                    Self::redact_secrets(output)
                )
            }
            chatbot_state::TranscriptEvent::Usage {
                input_tokens,
                output_tokens,
                total_tokens,
                timestamp,
            } => {
                format!(
                    "[{}] USAGE input={} output={} total={}",
                    timestamp, input_tokens, output_tokens, total_tokens
                )
            }
            chatbot_state::TranscriptEvent::Error {
                error_type,
                message,
                recoverable,
                timestamp,
            } => {
                format!(
                    "[{}] ERROR {} [{}]: {}",
                    timestamp,
                    error_type,
                    if *recoverable { "recoverable" } else { "fatal" },
                    Self::redact_secrets(message)
                )
            }
            chatbot_state::TranscriptEvent::Approval {
                tool_name,
                approved,
                reason,
                timestamp,
            } => {
                let decision = if *approved { "APPROVED" } else { "DENIED" };
                match reason {
                    Some(r) => format!(
                        "[{}] APPROVAL {} {}: {}",
                        timestamp,
                        decision,
                        tool_name,
                        Self::redact_secrets(r)
                    ),
                    None => format!("[{}] APPROVAL {} {}", timestamp, decision, tool_name),
                }
            }
            chatbot_state::TranscriptEvent::SessionStart {
                session_id,
                timestamp,
                ..
            } => {
                format!("[{}] SESSION_START id={}", timestamp, session_id)
            }
            chatbot_state::TranscriptEvent::SessionEnd {
                session_id,
                reason,
                timestamp,
            } => {
                format!(
                    "[{}] SESSION_END id={} reason={}",
                    timestamp, session_id, reason
                )
            }
            _ => String::new(),
        }
    }

    fn render_machine_readable(&self, events: &[chatbot_state::TranscriptEvent]) -> String {
        let session_id = &self.session_id;
        let message_count = events
            .iter()
            .filter(|e| matches!(e, chatbot_state::TranscriptEvent::Message { .. }))
            .count();
        let tool_count = events
            .iter()
            .filter(|e| matches!(e, chatbot_state::TranscriptEvent::ToolUse { .. }))
            .count();
        let error_count = events
            .iter()
            .filter(|e| matches!(e, chatbot_state::TranscriptEvent::Error { .. }))
            .count();
        let warning_count = events
            .iter()
            .filter(|e| matches!(e, chatbot_state::TranscriptEvent::ApprovalRequired { .. }))
            .count();
        let usage_total = events
            .iter()
            .filter_map(|e| {
                if let chatbot_state::TranscriptEvent::Usage {
                    total_tokens, ..
                } = e
                {
                    Some(total_tokens)
                } else {
                    None
                }
            })
            .sum();

        let mut output = String::new();
        output.push_str("session_id=");
        output.push_str(session_id);
        output.push('\n');
        output.push_str("message_count=");
        output.push_str(&message_count.to_string());
        output.push('\n');
        output.push_str("tool_count=");
        output.push_str(&tool_count.to_string());
        output.push('\n');
        output.push_str("error_count=");
        output.push_str(&error_count.to_string());
        output.push('\n');
        output.push_str("warning_count=");
        output.push_str(&warning_count.to_string());
        output.push('\n');
        output.push_str("usage_total_tokens=");
        output.push_str(&usage_total.to_string());
        output.push('\n');

        output
    }

    fn redact_secrets(&self, input: String) -> String {
        // Simple secret redaction - in a real implementation this would be more comprehensive
        let patterns = [
            (r"sk-[a-zA-Z0-9]{20,}", "[REDACTED]"),
            (r"ghp_[a-zA-Z0-9]{36}", "[REDACTED]"),
            (r"password\s*=\s*[^ ]+", "password=[REDACTED]"),
            (r"api_key\s*[:=]\s*[^ ]+", "api_key=[REDACTED]"),
            (r"Bearer\s+[a-zA-Z0-9\-_]+", "Bearer [REDACTED]"),
        ];

        let mut result = input;
        for (pattern, replacement) in patterns.iter() {
            if let Ok(re) = regex::Regex::new(*pattern) {
                result = re.replace_all(&result, *replacement).to_string();
            }
        }
        result
    }
}