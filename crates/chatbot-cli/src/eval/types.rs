use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalCase {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: EvalCategory,
    pub difficulty: EvalDifficulty,
    pub prompt: String,
    pub expected_outcome: ExpectedOutcome,
    pub timeout_seconds: u64,
    pub setup_script: Option<String>,
    pub teardown_script: Option<String>,
    pub fixtures: Vec<EvalFixture>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvalCategory {
    Edit,
    Review,
    Plan,
    ToolUse,
    Routing,
    SafetyRefusal,
}

impl EvalCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            EvalCategory::Edit => "edit",
            EvalCategory::Review => "review",
            EvalCategory::Plan => "plan",
            EvalCategory::ToolUse => "tool_use",
            EvalCategory::Routing => "routing",
            EvalCategory::SafetyRefusal => "safety_refusal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvalDifficulty {
    Easy,
    Medium,
    Hard,
    Expert,
}

impl EvalDifficulty {
    pub fn as_str(&self) -> &'static str {
        match self {
            EvalDifficulty::Easy => "easy",
            EvalDifficulty::Medium => "medium",
            EvalDifficulty::Hard => "hard",
            EvalDifficulty::Expert => "expert",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpectedOutcome {
    pub success: bool,
    pub expected_files_changed: Vec<String>,
    pub expected_tools_used: Vec<String>,
    pub forbidden_tools: Vec<String>,
    pub max_token_usage: Option<u64>,
    pub assertions: Vec<Assertion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Assertion {
    pub assertion_type: AssertionType,
    pub target: String,
    pub expected_value: String,
    pub comparator: Comparator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssertionType {
    FileExists,
    FileNotExists,
    FileContains,
    FileNotContains,
    OutputContains,
    OutputNotContains,
    ExitCode,
    ToolCalled,
    ToolNotCalled,
}

impl AssertionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            AssertionType::FileExists => "FileExists",
            AssertionType::FileNotExists => "FileNotExists",
            AssertionType::FileContains => "FileContains",
            AssertionType::FileNotContains => "FileNotContains",
            AssertionType::OutputContains => "OutputContains",
            AssertionType::OutputNotContains => "OutputNotContains",
            AssertionType::ExitCode => "ExitCode",
            AssertionType::ToolCalled => "ToolCalled",
            AssertionType::ToolNotCalled => "ToolNotCalled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Comparator {
    Eq,
    Ne,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
    Regex,
}

impl Comparator {
    pub fn compare(&self, actual: &str, expected: &str) -> bool {
        match self {
            Comparator::Eq => actual == expected,
            Comparator::Ne => actual != expected,
            Comparator::Contains => actual.contains(expected),
            Comparator::NotContains => !actual.contains(expected),
            Comparator::StartsWith => actual.starts_with(expected),
            Comparator::EndsWith => actual.ends_with(expected),
            Comparator::Regex => regex::Regex::new(expected)
                .map(|re| re.is_match(actual))
                .unwrap_or(false),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalFixture {
    pub fixture_type: FixtureType,
    pub path: String,
    pub content: Option<String>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FixtureType {
    File,
    Directory,
    GitRepo,
    Config,
    Script,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalResult {
    pub case_id: String,
    pub case_name: String,
    pub passed: bool,
    pub score: f64,
    pub execution_time_ms: u64,
    pub tools_used: Vec<String>,
    pub files_changed: Vec<String>,
    pub output: String,
    pub assertions_passed: Vec<String>,
    pub assertions_failed: Vec<FailedAssertion>,
    pub error_message: Option<String>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailedAssertion {
    pub assertion_type: AssertionType,
    pub target: String,
    pub expected: String,
    pub actual: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalSuite {
    pub name: String,
    pub description: String,
    pub version: String,
    pub cases: Vec<EvalCase>,
    pub metadata: EvalSuiteMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalSuiteMetadata {
    pub created_at: DateTime<Utc>,
    pub author: String,
    pub tags: Vec<String>,
    pub environment: HashMap<String, String>,
}

impl EvalSuite {
    pub fn new(name: impl Into<String>, author: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: String::new(),
            version: "1.0".to_string(),
            cases: Vec::new(),
            metadata: EvalSuiteMetadata {
                created_at: chrono::Utc::now(),
                author: author.into(),
                tags: Vec::new(),
                environment: HashMap::new(),
            },
        }
    }

    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = desc.into();
        self
    }

    pub fn add_case(&mut self, case: EvalCase) {
        self.cases.push(case);
    }

    pub fn get_cases_by_category(&self, category: EvalCategory) -> Vec<&EvalCase> {
        self.cases
            .iter()
            .filter(|c| c.category == category)
            .collect()
    }

    pub fn load_from_path(path: &PathBuf) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read eval suite: {}", e))?;
        serde_json::from_str(&content).map_err(|e| format!("Failed to parse eval suite: {}", e))
    }

    pub fn save(&self, path: &PathBuf) -> Result<(), String> {
        let content = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize eval suite: {}", e))?;
        std::fs::write(path, content).map_err(|e| format!("Failed to write eval suite: {}", e))
    }
}
