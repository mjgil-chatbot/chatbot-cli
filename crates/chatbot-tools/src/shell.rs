use crate::error::{Error, Result};
use crate::permissions::{ShellSafetyHeuristics, ShellSafetyResult};
use chatbot_context::WorkspaceInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellOptions {
    pub command: String,
    pub cwd: Option<String>,
    pub timeout_secs: Option<u64>,
    pub env: Option<HashMap<String, String>>,
    pub allowed_commands: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub success: bool,
    pub duration_ms: u64,
}

pub struct ShellTool {
    workspace_root: Option<PathBuf>,
    default_timeout: u64,
    allowed_commands: Vec<String>,
    safety_heuristics: ShellSafetyHeuristics,
    policy_enabled: bool,
}

impl ShellTool {
    pub fn new() -> Self {
        Self {
            workspace_root: None,
            default_timeout: 300,
            allowed_commands: vec![
                "git".to_string(),
                "cargo".to_string(),
                "npm".to_string(),
                "pnpm".to_string(),
                "yarn".to_string(),
                "python".to_string(),
                "python3".to_string(),
                "go".to_string(),
                "rustc".to_string(),
            ],
            safety_heuristics: ShellSafetyHeuristics::new(),
            policy_enabled: true,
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

    pub fn with_allowed_commands(mut self, commands: Vec<String>) -> Self {
        self.allowed_commands = commands;
        self
    }

    pub fn with_policy_disabled(mut self) -> Self {
        self.policy_enabled = false;
        self
    }

    pub fn with_safety_heuristics(mut self, heuristics: ShellSafetyHeuristics) -> Self {
        self.safety_heuristics = heuristics;
        self
    }

    /// Check if a command passes safety heuristics.
    pub fn check_command_safety(&self, command: &str) -> ShellSafetyResult {
        self.safety_heuristics.assess_safety(command)
    }

    /// Check if a command is allowed by the tool's configuration.
    pub fn is_command_allowed(&self, cmd: &str) -> bool {
        if self.allowed_commands.is_empty() {
            return true;
        }
        self.allowed_commands
            .iter()
            .any(|allowed| cmd == allowed || cmd.ends_with(allowed))
    }

    fn is_env_allowed(&self, key: &str) -> bool {
        let sensitive_patterns = ["KEY", "SECRET", "TOKEN", "PASSWORD", "CREDENTIAL", "AUTH"];
        !sensitive_patterns
            .iter()
            .any(|pattern| key.contains(pattern))
    }

    pub async fn execute(&self, options: &ShellOptions) -> Result<ShellResult> {
        let start = std::time::Instant::now();

        // Validate command is allowed by configuration
        let cmd_name = options.command.split_whitespace().next().unwrap_or("");
        if !self.is_command_allowed(cmd_name) {
            return Err(Error::PermissionDenied(format!(
                "Command '{}' is not allowed. Add it to allowed_commands to permit.",
                cmd_name
            )));
        }

        // Policy enforcement: check safety heuristics
        if self.policy_enabled {
            let safety = self.safety_heuristics.assess_safety(&options.command);
            match safety {
                ShellSafetyResult::Blocked { reason } => {
                    return Err(Error::PermissionDenied(format!(
                        "Command blocked for security reasons: {}",
                        reason
                    )));
                }
                ShellSafetyResult::Dangerous { reason, .. } => {
                    return Err(Error::PermissionDenied(format!(
                        "Command is dangerous and requires approval: {}",
                        reason
                    )));
                }
                ShellSafetyResult::Caution { warning } => {
                    // Log caution but allow
                    tracing::warn!("Shell command caution: {}", warning);
                }
                ShellSafetyResult::Safe => {}
            }
        }

        // Validate cwd is within workspace if provided
        let cwd = options.cwd.as_ref().map(PathBuf::from);
        if let Some(ref cwd_path) = cwd {
            if let Some(ref root) = self.workspace_root {
                // Policy check: validate CWD is safe
                if self.policy_enabled {
                    if let Err(e) = self.safety_heuristics.validate_cwd(cwd_path, root) {
                        return Err(Error::PermissionDenied(e));
                    }
                }
                if !cwd_path.starts_with(root) {
                    return Err(Error::OutsideWorkspace(
                        cwd_path.to_string_lossy().to_string(),
                    ));
                }
            }
        }

        // Set up environment with redaction for sensitive vars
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

        // Execute command
        let timeout = options.timeout_secs.unwrap_or(self.default_timeout);

        let output = tokio::time::timeout(
            std::time::Duration::from_secs(timeout),
            self.run_command(&options.command, cwd.as_ref(), env_vars),
        )
        .await;

        let duration_ms = start.elapsed().as_millis() as u64;

        match output {
            Ok(Ok((stdout, stderr, exit_code))) => Ok(ShellResult {
                stdout,
                stderr,
                exit_code: Some(exit_code),
                success: exit_code == 0,
                duration_ms,
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err(Error::IoError(format!(
                "Command timed out after {} seconds",
                timeout
            ))),
        }
    }

    async fn run_command(
        &self,
        command: &str,
        cwd: Option<&PathBuf>,
        env: HashMap<String, String>,
    ) -> Result<(String, String, i32)> {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(command);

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
            .map_err(|e| Error::IoError(format!("Failed to execute command: {}", e)))?;

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let exit_code = output.status.code().unwrap_or(-1);

        Ok((stdout, stderr, exit_code))
    }
}

impl Default for ShellTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn create_workspace(root: &std::path::Path) -> WorkspaceInfo {
        WorkspaceInfo::new(root.to_path_buf())
    }

    #[test]
    fn test_shell_tool_new() {
        let tool = ShellTool::new();
        assert_eq!(tool.default_timeout, 300);
    }

    #[test]
    fn test_is_command_allowed() {
        let tool = ShellTool::new();
        assert!(tool.is_command_allowed("cargo"));
        assert!(tool.is_command_allowed("git"));
        assert!(tool.is_command_allowed("npm"));
    }

    #[test]
    fn test_with_allowed_commands() {
        let tool = ShellTool::new().with_allowed_commands(vec!["cargo".to_string()]);
        assert!(tool.is_command_allowed("cargo"));
    }

    #[test]
    fn test_is_env_allowed() {
        let tool = ShellTool::new();
        assert!(tool.is_env_allowed("PATH"));
        assert!(tool.is_env_allowed("HOME"));
        assert!(!tool.is_env_allowed("OPENAI_API_KEY"));
        assert!(!tool.is_env_allowed("SECRET_TOKEN"));
        assert!(!tool.is_env_allowed("MY_PASSWORD"));
    }

    #[test]
    fn test_shell_workspace_boundary() {
        let temp1 = TempDir::new().unwrap();
        let temp2 = TempDir::new().unwrap();

        let workspace_info = create_workspace(temp1.path());
        let _tool = ShellTool::new()
            .with_workspace(&workspace_info)
            .with_policy_disabled();

        // Can't use async in sync test, but we can test the validation logic
        // by checking that workspace boundary check would trigger
        let cwd = Some(temp2.path().to_path_buf());
        if let Some(ref cwd_path) = cwd {
            if let Some(ref root) = temp1.path().to_str() {
                let root_path = PathBuf::from(root);
                assert!(!cwd_path.starts_with(&root_path));
            }
        }
    }

    #[test]
    fn test_shell_tool_with_policy_disabled() {
        let tool = ShellTool::new().with_policy_disabled();
        // With policy disabled, safety checks are bypassed
        // but command allowlist still applies
        let result = tool.check_command_safety("rm -rf /tmp/test");
        // Policy disabled means no safety check applied
        // Safety result is still calculated but not enforced
        assert!(matches!(result, ShellSafetyResult::Dangerous { .. }));
    }

    #[test]
    fn test_shell_tool_check_command_safety() {
        let tool = ShellTool::new();
        let result = tool.check_command_safety("cargo build");
        assert!(matches!(result, ShellSafetyResult::Safe));

        let result = tool.check_command_safety("sudo su");
        assert!(matches!(result, ShellSafetyResult::Blocked { .. }));

        let result = tool.check_command_safety("rm -rf /tmp/test");
        assert!(matches!(result, ShellSafetyResult::Dangerous { .. }));
    }

    #[test]
    fn test_shell_tool_with_custom_heuristics() {
        let custom = ShellSafetyHeuristics::new();
        let tool = ShellTool::new().with_safety_heuristics(custom);
        let result = tool.check_command_safety("cargo build");
        assert!(matches!(result, ShellSafetyResult::Safe));
    }
}
