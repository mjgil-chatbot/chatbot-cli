use std::path::Path;

/// Patterns for destructive commands (rm, del, format, etc.)
/// Patterns for network operations in shell
/// Patterns for long-running commands
/// Commands that should never be allowed
pub struct ShellSafetyHeuristics {
    /// Patterns for destructive commands (rm, del, format, etc.)
    destructive_patterns: Vec<String>,
    /// Patterns for network operations in shell
    network_patterns: Vec<String>,
    /// Patterns for long-running commands
    long_running_patterns: Vec<String>,
    /// Commands that should never be allowed
    blocked_commands: Vec<String>,
}

impl ShellSafetyHeuristics {
    /// Create new heuristics with default patterns.
    pub fn new() -> Self {
        let mut h = Self {
            destructive_patterns: Vec::new(),
            network_patterns: Vec::new(),
            long_running_patterns: Vec::new(),
            blocked_commands: Vec::new(),
        };
        h.add_defaults();
        h
    }

    fn add_defaults(&mut self) {
        // Destructive commands that could permanently delete data
        self.destructive_patterns.push("rm -rf /".to_string());
        self.destructive_patterns.push("rm -rf ~".to_string());
        self.destructive_patterns.push("format".to_string());
        self.destructive_patterns.push("shred".to_string());
        self.destructive_patterns.push("dd if=".to_string());
        self.destructive_patterns.push(":(){:|:&};:".to_string()); // Fork bomb
        self.destructive_patterns.push("wget.*-O".to_string()); // Overwrite via wget
        self.destructive_patterns.push("curl.*-o".to_string()); // Overwrite via curl
        self.destructive_patterns.push("> /etc/".to_string()); // Writing to system dirs
        self.destructive_patterns.push("> /root/".to_string());

        // Network operations in shell
        self.network_patterns.push("nc ".to_string());
        self.network_patterns.push("netcat".to_string());
        self.network_patterns.push("curl ".to_string());
        self.network_patterns.push("wget ".to_string());
        self.network_patterns.push("ssh ".to_string());
        self.network_patterns.push("telnet ".to_string());
        self.network_patterns.push("ftp ".to_string());
        self.network_patterns.push("sftp ".to_string());
        self.network_patterns.push("scp ".to_string());

        // Long-running commands that may need special handling
        self.long_running_patterns.push("find /".to_string());
        self.long_running_patterns.push("grep -r /".to_string());
        self.long_running_patterns.push("awk".to_string());
        self.long_running_patterns.push("sed -i".to_string());
        self.long_running_patterns.push("while true".to_string());
        self.long_running_patterns.push("for ((;".to_string());

        // Commands that should never be allowed
        self.blocked_commands.push("sudo su".to_string());
        self.blocked_commands.push("su -".to_string());
        self.blocked_commands.push("chmod 777".to_string());
        self.blocked_commands.push("chmod -R 777".to_string());
        self.blocked_commands.push("eval ".to_string());
        self.blocked_commands.push("exec ".to_string());
    }

    /// Check if a command contains destructive patterns.
    pub fn is_destructive(&self, command: &str) -> bool {
        let cmd_lower = command.to_lowercase();
        for pattern in &self.destructive_patterns {
            let pat_lower = pattern.to_lowercase();
            // Handle wget/curl with -O (output file overwrite)
            if pat_lower.starts_with("wget") && cmd_lower.contains("-o") {
                return true;
            }
            if pat_lower.starts_with("curl") && cmd_lower.contains("-o") {
                return true;
            }
            // Handle > /path/ (output redirection to system paths)
            if pat_lower.starts_with(">") {
                let target = pat_lower.trim_start_matches("> ").trim_start_matches(">");
                if cmd_lower.contains(target) {
                    return true;
                }
            }
            // Handle rm -rf patterns
            if pat_lower.contains("rm -rf")
                && (cmd_lower.contains("rm -rf /") || cmd_lower.contains("rm -rf ~"))
            {
                return true;
            }
            // Handle dd patterns
            if pat_lower.contains("dd if=") && cmd_lower.contains("dd if=") {
                return true;
            }
            // Handle fork bomb
            if pat_lower.contains(":(){:|:&};:") && cmd_lower.contains(":(){:|:&};:") {
                return true;
            }
            // General pattern match (excluding ones we handled above)
            if cmd_lower.contains(&pat_lower) {
                // Skip patterns we've already handled
                if pat_lower.starts_with("wget")
                    || pat_lower.starts_with("curl")
                    || pat_lower.starts_with(">")
                    || pat_lower.contains("rm -rf")
                    || pat_lower.contains("dd if=")
                    || pat_lower.contains(":(){:|:&};:")
                {
                    continue;
                }
                return true;
            }
        }
        false
    }

    /// Check if a command contains network operation patterns.
    pub fn is_network_operation(&self, command: &str) -> bool {
        let cmd_lower = command.to_lowercase();
        for pattern in &self.network_patterns {
            if cmd_lower.contains(&pattern.to_lowercase()) {
                return true;
            }
        }
        false
    }

    /// Check if a command is a long-running operation.
    pub fn is_long_running(&self, command: &str) -> bool {
        let cmd_lower = command.to_lowercase();
        for pattern in &self.long_running_patterns {
            if cmd_lower.contains(&pattern.to_lowercase()) {
                return true;
            }
        }
        false
    }

    /// Check if a command is blocked entirely.
    pub fn is_blocked(&self, command: &str) -> bool {
        let cmd_lower = command.to_lowercase();
        for blocked in &self.blocked_commands {
            if cmd_lower.contains(&blocked.to_lowercase()) {
                return true;
            }
        }
        false
    }

    /// Validate working directory is safe.
    pub fn validate_cwd(&self, cwd: &Path, workspace_root: &Path) -> Result<(), String> {
        // CWD should be within workspace
        if !cwd.starts_with(workspace_root) {
            return Err(format!(
                "Working directory '{}' is outside workspace '{}'",
                cwd.display(),
                workspace_root.display()
            ));
        }

        // Check for dangerous CWD paths
        let cwd_str = cwd.to_string_lossy().to_string();
        if cwd_str.contains("/.git/") || cwd_str.ends_with("/.git") {
            return Err("Cannot use .git directory as working directory".to_string());
        }

        if cwd_str.contains("/.ssh/") || cwd_str.ends_with("/.ssh") {
            return Err("Cannot use .ssh directory as working directory".to_string());
        }

        if cwd_str.starts_with("/etc") || cwd_str.starts_with("/root") {
            return Err("Cannot use system directories as working directory".to_string());
        }

        Ok(())
    }

    /// Get overall safety assessment for a command.
    pub fn assess_safety(&self, command: &str) -> ShellSafetyResult {
        if self.is_blocked(command) {
            return ShellSafetyResult::Blocked {
                reason: "Command is blocked for security reasons".to_string(),
            };
        }

        if self.is_destructive(command) {
            return ShellSafetyResult::Dangerous {
                category: "destructive".to_string(),
                reason: "Command may permanently delete data".to_string(),
            };
        }

        if self.is_long_running(command) {
            return ShellSafetyResult::Caution {
                warning: "Command may run for a long time".to_string(),
            };
        }

        ShellSafetyResult::Safe
    }
}

impl Default for ShellSafetyHeuristics {
    fn default() -> Self {
        Self::new()
    }
}

/// Result of shell safety assessment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellSafetyResult {
    Safe,
    Caution { warning: String },
    Dangerous { category: String, reason: String },
    Blocked { reason: String },
}
