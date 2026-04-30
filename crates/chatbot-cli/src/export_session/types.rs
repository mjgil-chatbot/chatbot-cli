use anyhow::{anyhow, Result};

use chatbot_state::{SessionIndex, TranscriptStore};

pub struct SessionExporter {
    session_id: String,
    format: ExportFormat,
    redact: bool,
    app_dirs: Option<crate::app_dirs::AppDirs>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExportFormat {
    Jsonl,
    Markdown,
    RedactedAudit,
    MachineReadable,
}

pub struct ExportResult {
    pub session_id: String,
    pub format: ExportFormat,
    pub entries_count: usize,
    pub size_bytes: usize,
}