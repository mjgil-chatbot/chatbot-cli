use super::metadata::ReviewMetadata;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewOutput {
    pub format: ReviewFormat,
    pub findings: Vec<ReviewFindingOutput>,
    pub summary: ReviewSummary,
    pub metadata: ReviewMetadata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReviewFormat {
    GitHubComment,
    GitHubCheck,
    Sarif,
    Json,
    Markdown,
}

impl Default for ReviewFormat {
    fn default() -> Self {
        ReviewFormat::Markdown
    }
}

impl std::fmt::Display for ReviewFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReviewFormat::GitHubComment => write!(f, "github-comment"),
            ReviewFormat::GitHubCheck => write!(f, "github-check"),
            ReviewFormat::Sarif => write!(f, "sarif"),
            ReviewFormat::Json => write!(f, "json"),
            ReviewFormat::Markdown => write!(f, "markdown"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewFindingOutput {
    pub path: Option<String>,
    pub line: Option<u32>,
    pub end_line: Option<u32>,
    pub column: Option<u32>,
    pub end_column: Option<u32>,
    pub severity: FindingSeverity,
    pub message: String,
    pub title: String,
    pub rule_id: Option<String>,
    pub categories: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewSummary {
    pub total_findings: usize,
    pub critical: usize,
    pub high: usize,
    pub medium: usize,
    pub low: usize,
    pub info: usize,
    pub files_changed: usize,
    pub insertions: usize,
    pub deletions: usize,
}

impl ReviewSummary {
    pub fn new() -> Self {
        Self {
            total_findings: 0,
            critical: 0,
            high: 0,
            medium: 0,
            low: 0,
            info: 0,
            files_changed: 0,
            insertions: 0,
            deletions: 0,
        }
    }

    pub fn with_counts(
        mut self,
        critical: usize,
        high: usize,
        medium: usize,
        low: usize,
        info: usize,
    ) -> Self {
        self.critical = critical;
        self.high = high;
        self.medium = medium;
        self.low = low;
        self.info = info;
        self.total_findings = critical + high + medium + low + info;
        self
    }
}

impl Default for ReviewSummary {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindingSeverity {
    Critical,
    High,
    Medium,
    Low,
    Info,
}

impl FindingSeverity {
    pub fn as_str(&self) -> &'static str {
        match self {
            FindingSeverity::Critical => "critical",
            FindingSeverity::High => "high",
            FindingSeverity::Medium => "medium",
            FindingSeverity::Low => "low",
            FindingSeverity::Info => "info",
        }
    }
}

impl std::fmt::Display for FindingSeverity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FindingSeverity::Critical => write!(f, "critical"),
            FindingSeverity::High => write!(f, "high"),
            FindingSeverity::Medium => write!(f, "medium"),
            FindingSeverity::Low => write!(f, "low"),
            FindingSeverity::Info => write!(f, "info"),
        }
    }
}
