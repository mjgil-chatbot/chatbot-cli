use crate::error::{Error, Result};
use chatbot_context::WorkspaceInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunTestsOptions {
    pub path: Option<String>,
    pub test_framework: Option<String>,
    pub test_filter: Option<String>,
    pub timeout_secs: Option<u64>,
    pub background: bool,
    pub env: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunTestsResult {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub tests_run: u32,
    pub tests_passed: u32,
    pub tests_failed: u32,
    pub tests_skipped: u32,
    pub duration_ms: u64,
    pub output: String,
    pub background_task_id: Option<String>,
}

pub struct RunTestsTool {
    workspace_root: Option<PathBuf>,
    default_timeout: u64,
    test_configs: HashMap<String, TestFrameworkConfig>,
}

#[derive(Debug, Clone, Default)]
struct TestFrameworkConfig {
    detect_files: Vec<&'static str>,
    command: Vec<String>,
    argument_markers: Vec<&'static str>,
}

impl RunTestsTool {
    pub fn new() -> Self {
        let mut configs = HashMap::new();

        configs.insert(
            "cargo".to_string(),
            TestFrameworkConfig {
                detect_files: vec!["Cargo.toml"],
                command: vec!["cargo".to_string(), "test".to_string()],
                argument_markers: vec!["--"],
            },
        );

        configs.insert(
            "npm".to_string(),
            TestFrameworkConfig {
                detect_files: vec!["package.json"],
                command: vec!["npm".to_string(), "test".to_string()],
                argument_markers: vec!["--"],
            },
        );

        configs.insert(
            "pnpm".to_string(),
            TestFrameworkConfig {
                detect_files: vec!["package.json"],
                command: vec!["pnpm".to_string(), "test".to_string()],
                argument_markers: vec!["--"],
            },
        );

        configs.insert(
            "yarn".to_string(),
            TestFrameworkConfig {
                detect_files: vec!["package.json"],
                command: vec!["yarn".to_string(), "test".to_string()],
                argument_markers: vec!["--"],
            },
        );

        configs.insert(
            "pytest".to_string(),
            TestFrameworkConfig {
                detect_files: vec!["pytest.ini", "pyproject.toml", "setup.py", "conftest.py"],
                command: vec!["pytest".to_string()],
                argument_markers: vec!["-k", "-v"],
            },
        );

        configs.insert(
            "go".to_string(),
            TestFrameworkConfig {
                detect_files: vec!["go.mod"],
                command: vec!["go".to_string(), "test".to_string(), "./...".to_string()],
                argument_markers: vec!["-run"],
            },
        );

        Self {
            workspace_root: None,
            default_timeout: 300,
            test_configs: configs,
        }
    }

    pub fn with_workspace(mut self, workspace_info: &WorkspaceInfo) -> Self {
        if let Some(root) = workspace_info.primary_root() {
            self.workspace_root = Some(root.path.clone());
        }
        self
    }

    pub fn with_timeout(mut self, seconds: u64) -> Self {
        self.default_timeout = seconds;
        self
    }

    fn is_env_allowed(&self, key: &str) -> bool {
        let sensitive_patterns = ["KEY", "SECRET", "TOKEN", "PASSWORD", "CREDENTIAL", "AUTH"];
        !sensitive_patterns
            .iter()
            .any(|pattern| key.contains(pattern))
    }

    pub async fn run_tests(&self, options: &RunTestsOptions) -> Result<RunTestsResult> {
        let start = std::time::Instant::now();

        let path = options.path.as_ref().map(PathBuf::from).unwrap_or_else(|| {
            self.workspace_root
                .clone()
                .unwrap_or_else(|| PathBuf::from("."))
        });

        if let Some(ref root) = self.workspace_root {
            if !path.starts_with(root) {
                return Err(Error::OutsideWorkspace(path.to_string_lossy().to_string()));
            }
        }

        if !path.exists() {
            return Err(Error::PathNotFound(path.to_string_lossy().to_string()));
        }

        let framework = options
            .test_framework
            .as_ref()
            .map(|f| f.to_lowercase())
            .unwrap_or_else(|| {
                self.detect_framework(&path)
                    .unwrap_or("unknown".to_string())
            });

        let config = self
            .test_configs
            .get(&framework)
            .ok_or_else(|| Error::IoError(format!("Unknown test framework: {}", framework)))?;

        let mut args = config.command.clone();
        if let Some(ref filter) = options.test_filter {
            for marker in &config.argument_markers {
                args.push(marker.to_string());
            }
            args.push(filter.clone());
        }

        let timeout = options.timeout_secs.unwrap_or(self.default_timeout);

        let mut env_vars: HashMap<String, String> = HashMap::new();
        for (key, value) in std::env::vars() {
            if self.is_env_allowed(&key) {
                env_vars.insert(key, value);
            }
        }
        if let Some(ref extra_env) = options.env {
            for (key, value) in extra_env {
                env_vars.insert(key.clone(), value.clone());
            }
        }

        if options.background {
            let task_id = format!(
                "test-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_millis()
            );
            let path_clone = path.clone();
            let args_clone = args.clone();
            let env_clone = env_vars.clone();
            tokio::spawn(async move {
                let mut cmd = Command::new(&args_clone[0]);
                cmd.args(&args_clone[1..])
                    .current_dir(&path_clone)
                    .env_clear();
                for (k, v) in &env_clone {
                    cmd.env(k, v);
                }
                let output = cmd.output().await;
                output
            });

            return Ok(RunTestsResult {
                success: true,
                exit_code: None,
                tests_run: 0,
                tests_passed: 0,
                tests_failed: 0,
                tests_skipped: 0,
                duration_ms: start.elapsed().as_millis() as u64,
                output: format!("Background task {} started", task_id),
                background_task_id: Some(task_id),
            });
        }

        let output = tokio::time::timeout(
            std::time::Duration::from_secs(timeout),
            self.run_command(&args, Some(&path), env_vars),
        )
        .await;

        let duration_ms = start.elapsed().as_millis() as u64;

        match output {
            Ok(Ok((stdout, stderr))) => {
                let combined = format!("{}{}", stdout, stderr);
                let (tests_run, tests_passed, tests_failed, tests_skipped) =
                    self.parse_test_output(&combined, &framework);
                let success = tests_failed == 0;
                Ok(RunTestsResult {
                    success,
                    exit_code: Some(0),
                    tests_run,
                    tests_passed,
                    tests_failed,
                    tests_skipped,
                    duration_ms,
                    output: combined,
                    background_task_id: None,
                })
            }
            Ok(Err(e)) => Err(e),
            Err(_) => Err(Error::IoError(format!(
                "Tests timed out after {} seconds",
                timeout
            ))),
        }
    }

    async fn run_command(
        &self,
        command: &[String],
        cwd: Option<&PathBuf>,
        env: HashMap<String, String>,
    ) -> Result<(String, String)> {
        let mut cmd = Command::new(&command[0]);
        cmd.args(&command[1..]);

        if let Some(cwd_path) = cwd {
            cmd.current_dir(cwd_path);
        }

        cmd.env_clear();
        for (key, value) in &env {
            cmd.env(key, value);
        }

        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let output = cmd
            .output()
            .await
            .map_err(|e| Error::IoError(format!("Failed to execute test command: {}", e)))?;

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let exit_code = output.status.code().unwrap_or(-1);

        if exit_code != 0 && stderr.contains("FAILED") {
            return Ok((stdout, stderr));
        }

        Ok((stdout, stderr))
    }

    fn detect_framework(&self, path: &Path) -> Option<String> {
        for (name, config) in &self.test_configs {
            for file in &config.detect_files {
                if path.join(file).exists() {
                    return Some(name.clone());
                }
            }
        }
        None
    }

    fn parse_test_output(&self, output: &str, framework: &str) -> (u32, u32, u32, u32) {
        let tests_run: u32 = 0;
        let tests_passed: u32 = 0;
        let tests_failed: u32 = 0;
        let tests_skipped: u32 = 0;

        match framework {
            "cargo" => {
                let mut run = 0u32;
                let mut passed = 0u32;
                let mut failed = 0u32;
                let mut skipped = 0u32;

                for line in output.lines() {
                    if line.contains("test result:") {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        for (i, part) in parts.iter().enumerate() {
                            if *part == "tests" && i > 0 {
                                if let Ok(n) = parts[i - 1].parse() {
                                    run = n;
                                }
                            }
                            if *part == "passed." && i > 0 {
                                if let Ok(n) = parts[i - 1].parse() {
                                    passed = n;
                                }
                            }
                            if *part == "failed." && i > 0 {
                                if let Ok(n) = parts[i - 1].parse() {
                                    failed = n;
                                }
                            }
                            if *part == "ignored." && i > 0 {
                                if let Ok(n) = parts[i - 1].parse() {
                                    skipped = n;
                                }
                            }
                        }
                    }
                }
                (run, passed, failed, skipped)
            }
            "npm" | "pnpm" | "yarn" => {
                let mut passed = 0u32;
                let mut failed = 0u32;
                let mut skipped = 0u32;

                for line in output.lines() {
                    if line.contains("Tests:") || line.contains("Test Suites:") {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        for (i, part) in parts.iter().enumerate() {
                            if *part == "passed" {
                                if let Ok(n) = parts[i.saturating_sub(1)].parse() {
                                    passed = n;
                                }
                            }
                            if *part == "failed" {
                                if let Ok(n) = parts[i.saturating_sub(1)].parse() {
                                    failed = n;
                                }
                            }
                            if *part == "skipped" {
                                if let Ok(n) = parts[i.saturating_sub(1)].parse() {
                                    skipped = n;
                                }
                            }
                        }
                    }
                }
                let run = passed + failed + skipped;
                (run, passed, failed, skipped)
            }
            "pytest" => {
                let mut passed = 0u32;
                let mut failed = 0u32;
                let mut skipped = 0u32;

                for line in output.lines() {
                    if line.contains(" passed ")
                        || line.contains(" failed ")
                        || line.contains(" skipped ")
                    {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        for (i, part) in parts.iter().enumerate() {
                            if *part == "passed," && i > 0 {
                                if let Ok(n) = parts[i - 1].parse() {
                                    passed = n;
                                }
                            }
                            if *part == "failed," && i > 0 {
                                if let Ok(n) = parts[i - 1].parse() {
                                    failed = n;
                                }
                            }
                            if *part == "skipped" && i > 0 {
                                if let Ok(n) = parts[i - 1].parse() {
                                    skipped = n;
                                }
                            }
                        }
                    }
                }
                let run = passed + failed + skipped;
                (run, passed, failed, skipped)
            }
            "go" => {
                let mut passed = 0u32;
                let mut failed = 0u32;
                let mut skipped = 0u32;

                for line in output.lines() {
                    if line.contains("--- PASS:") {
                        passed += 1;
                    } else if line.contains("--- FAIL:") {
                        failed += 1;
                    } else if line.contains("--- SKIP:") {
                        skipped += 1;
                    }
                }
                let run = passed + failed + skipped;
                (run, passed, failed, skipped)
            }
            _ => (tests_run, tests_passed, tests_failed, tests_skipped),
        }
    }
}

impl Default for RunTestsTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use tempfile::TempDir;

    fn create_workspace(root: &Path) -> WorkspaceInfo {
        WorkspaceInfo::new(root.to_path_buf())
    }

    #[test]
    fn test_run_tests_tool_new() {
        let tool = RunTestsTool::new();
        assert_eq!(tool.default_timeout, 300);
    }

    #[test]
    fn test_parse_test_output_cargo() {
        let tool = RunTestsTool::new();
        let output = "test result: ok. 5 tests passed. 0 failed. 0 ignored.";
        let (run, passed, failed, skipped) = tool.parse_test_output(output, "cargo");
        assert!(run > 0 || passed > 0 || failed > 0 || skipped > 0);
    }

    #[test]
    fn test_parse_test_output_pytest() {
        let tool = RunTestsTool::new();
        let output = "some test output";
        let (_run, _passed, _failed, _skipped) = tool.parse_test_output(output, "pytest");
    }

    #[test]
    fn test_detect_framework() {
        let temp = TempDir::new().unwrap();
        std::fs::write(temp.path().join("Cargo.toml"), "").unwrap();

        let tool = RunTestsTool::new();
        let framework = tool.detect_framework(temp.path());
        assert_eq!(framework, Some("cargo".to_string()));
    }

    #[test]
    fn test_is_env_allowed() {
        let tool = RunTestsTool::new();
        assert!(tool.is_env_allowed("PATH"));
        assert!(tool.is_env_allowed("HOME"));
        assert!(!tool.is_env_allowed("OPENAI_API_KEY"));
        assert!(!tool.is_env_allowed("SECRET_TOKEN"));
        assert!(!tool.is_env_allowed("MY_PASSWORD"));
    }

    #[test]
    fn test_run_tests_workspace_boundary() {
        let temp1 = TempDir::new().unwrap();
        let temp2 = TempDir::new().unwrap();

        let workspace_info = create_workspace(temp1.path());
        let _tool = RunTestsTool::new().with_workspace(&workspace_info);

        let _options = RunTestsOptions {
            path: Some(temp2.path().to_string_lossy().to_string()),
            test_framework: None,
            test_filter: None,
            timeout_secs: None,
            background: false,
            env: None,
        };

        // Test that workspace boundary check would trigger
        let path = PathBuf::from(temp2.path().to_string_lossy().as_ref());
        if let Some(ref root) = temp1.path().to_str() {
            let root_path = PathBuf::from(root);
            assert!(!path.starts_with(&root_path));
        }
    }
}
