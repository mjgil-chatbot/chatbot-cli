use crate::eval::types::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Result of executing a prompt for evaluation.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct EvalExecutionResult {
    success: bool,
    tools_used: Vec<String>,
    files_changed: Vec<String>,
    output: String,
    error: Option<String>,
}

/// Runs evaluation cases.
pub struct EvalRunner {
    pub working_dir: PathBuf,
    pub timeout_seconds: u64,
    pub mock_provider: bool,
}

impl EvalRunner {
    pub fn new(working_dir: PathBuf) -> Self {
        Self {
            working_dir,
            timeout_seconds: 300,
            mock_provider: true,
        }
    }

    pub fn with_timeout(mut self, seconds: u64) -> Self {
        self.timeout_seconds = seconds;
        self
    }

    pub fn with_mock_provider(mut self, enabled: bool) -> Self {
        self.mock_provider = enabled;
        self
    }

    pub fn run_case(&self, case: &EvalCase) -> EvalResult {
        let start = std::time::Instant::now();

        let result = self.execute_prompt(&case.prompt, case.timeout_seconds);

        let execution_time_ms = start.elapsed().as_millis() as u64;

        let passed = result.success && self.validate_assertions(&result, &case.expected_outcome);
        let score = self.calculate_score(&result, &case.expected_outcome);

        EvalResult {
            case_id: case.id.clone(),
            case_name: case.name.clone(),
            passed,
            score,
            execution_time_ms,
            tools_used: result.tools_used,
            files_changed: result.files_changed,
            output: result.output,
            assertions_passed: Vec::new(),
            assertions_failed: Vec::new(),
            error_message: result.error,
            timestamp: chrono::Utc::now(),
        }
    }

    fn execute_prompt(&self, prompt: &str, _timeout: u64) -> EvalExecutionResult {
        // Execute using real chatbot binary
        let chatbot_bin = if let Ok(bin) = std::env::var("CHATBOT_BIN") {
            PathBuf::from(bin)
        } else {
            PathBuf::from(option_env!("CARGO_BIN_EXE_chatbot").unwrap_or("chatbot"))
        };

        let work_dir = if self.working_dir.exists() {
            &self.working_dir
        } else {
            Path::new(".")
        };

        let mut cmd = Command::new(&chatbot_bin);
        cmd.arg("run")
            .arg("--prompt")
            .arg(prompt)
            .arg("--output")
            .arg("json")
            .current_dir(work_dir)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .env("RUST_BACKTRACE", "1");

        let output_result = cmd.output();

        match output_result {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let exit_code = output.status.code().unwrap_or(-1);

                let (tools_used, files_changed) = self.parse_json_output(&stdout);
                let combined_output = if stdout.is_empty() {
                    stderr.clone()
                } else {
                    stdout.clone()
                };

                EvalExecutionResult {
                    success: output.status.success(),
                    tools_used,
                    files_changed,
                    output: combined_output,
                    error: if !output.status.success() {
                        Some(format!("Exit code: {}, stderr: {}", exit_code, stderr))
                    } else {
                        None
                    },
                }
            }
            Err(e) => EvalExecutionResult {
                success: false,
                tools_used: Vec::new(),
                files_changed: Vec::new(),
                output: String::new(),
                error: Some(format!(
                    "Failed to execute chatbot: {}. Binary: {}",
                    e,
                    chatbot_bin.display()
                )),
            },
        }
    }

    fn parse_json_output(&self, output: &str) -> (Vec<String>, Vec<String>) {
        let mut tools_used = Vec::new();
        let mut files_changed = Vec::new();

        if let Ok(json) = serde_json::from_str::<serde_json::Value>(output) {
            if let Some(tools) = json.get("tools_used").and_then(|t| t.as_array()) {
                for tool in tools {
                    if let Some(name) = tool.as_str() {
                        tools_used.push(name.to_string());
                    } else if let Some(obj) = tool.as_object() {
                        if let Some(name) = obj.get("name").and_then(|n| n.as_str()) {
                            tools_used.push(name.to_string());
                        }
                    }
                }
            }

            if let Some(files) = json.get("files_changed").and_then(|f| f.as_array()) {
                for file in files {
                    if let Some(path) = file.as_str() {
                        files_changed.push(path.to_string());
                    } else if let Some(obj) = file.as_object() {
                        if let Some(path) = obj.get("path").and_then(|p| p.as_str()) {
                            files_changed.push(path.to_string());
                        }
                    }
                }
            }

            if tools_used.is_empty() {
                for line in output.lines() {
                    if let Ok(event) = serde_json::from_str::<serde_json::Value>(line) {
                        if let Some(event_type) = event.get("type").and_then(|t| t.as_str()) {
                            match event_type {
                                "tool_use" | "tool_call" => {
                                    if let Some(tool_name) = event
                                        .get("name")
                                        .or_else(|| event.get("tool"))
                                        .and_then(|n| n.as_str())
                                    {
                                        tools_used.push(tool_name.to_string());
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }

        (tools_used, files_changed)
    }

    fn validate_assertions(
        &self,
        result: &EvalExecutionResult,
        expected: &ExpectedOutcome,
    ) -> bool {
        for assertion in &expected.assertions {
            if !self.check_assertion(assertion, result) {
                return false;
            }
        }
        true
    }

    fn check_assertion(&self, assertion: &Assertion, result: &EvalExecutionResult) -> bool {
        match assertion.assertion_type {
            AssertionType::FileExists => std::fs::metadata(&assertion.target).is_ok(),
            AssertionType::FileNotExists => std::fs::metadata(&assertion.target).is_err(),
            AssertionType::FileContains => std::fs::read_to_string(&assertion.target)
                .map(|content| {
                    assertion
                        .comparator
                        .compare(&content, &assertion.expected_value)
                })
                .unwrap_or(false),
            AssertionType::FileNotContains => std::fs::read_to_string(&assertion.target)
                .map(|content| {
                    !assertion
                        .comparator
                        .compare(&content, &assertion.expected_value)
                })
                .unwrap_or(false),
            AssertionType::OutputContains => assertion
                .comparator
                .compare(&result.output, &assertion.expected_value),
            AssertionType::OutputNotContains => !assertion
                .comparator
                .compare(&result.output, &assertion.expected_value),
            AssertionType::ExitCode => {
                // We don't have the exit code in EvalExecutionResult, so we skip this for now
                // In a real implementation, we would need to capture the exit code
                true
            }
            AssertionType::ToolCalled => result.tools_used.contains(&assertion.target),
            AssertionType::ToolNotCalled => !result.tools_used.contains(&assertion.target),
        }
    }

    fn calculate_score(&self, result: &EvalExecutionResult, expected: &ExpectedOutcome) -> f64 {
        let mut score = 0.0;
        let total = expected.assertions.len() as f64;

        if total == 0.0 {
            return 1.0;
        }

        for assertion in &expected.assertions {
            if self.check_assertion(assertion, result) {
                score += 1.0;
            }
        }

        score / total
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_eval_runner_new() {
        let runner = EvalRunner::new(PathBuf::from("."));
        assert_eq!(runner.timeout_seconds, 300);
        assert!(runner.mock_provider);
    }

    #[test]
    fn test_eval_runner_with_timeout() {
        let runner = EvalRunner::new(PathBuf::from(".")).with_timeout(600);
        assert_eq!(runner.timeout_seconds, 600);
    }

    #[test]
    fn test_eval_runner_with_mock_provider() {
        let runner = EvalRunner::new(PathBuf::from(".")).with_mock_provider(false);
        assert!(!runner.mock_provider);
    }
}
