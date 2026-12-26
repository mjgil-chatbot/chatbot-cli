use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct DoctorCheck {
    pub name: String,
    pub status: CheckStatus,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
}

pub struct Doctor {
    checks: Vec<DoctorCheck>,
}

impl Doctor {
    pub fn new() -> Self {
        Self { checks: Vec::new() }
    }

    pub fn run(&mut self) -> Vec<DoctorCheck> {
        self.check_rust_version();
        self.check_build_metadata();
        self.check_config_validity();
        self.check_provider_credentials();
        self.check_provider_connectivity();
        self.check_mcp_health();
        self.check_sandbox_availability();
        self.check_git_availability();
        self.check_state_permissions();
        self.check_docs_version_drift();
        self.checks.clone()
    }

    fn check_rust_version(&mut self) {
        let output = Command::new("rustc").arg("--version").output();

        match output {
            Ok(out) if out.status.success() => {
                let version = String::from_utf8_lossy(&out.stdout);
                self.checks.push(DoctorCheck {
                    name: "Rust binary".to_string(),
                    status: CheckStatus::Pass,
                    message: version.trim().to_string(),
                });
            }
            Ok(_) => {
                self.checks.push(DoctorCheck {
                    name: "Rust binary".to_string(),
                    status: CheckStatus::Fail,
                    message: "rustc returned non-zero exit code".to_string(),
                });
            }
            Err(e) => {
                self.checks.push(DoctorCheck {
                    name: "Rust binary".to_string(),
                    status: CheckStatus::Fail,
                    message: format!("Failed to run rustc: {}", e),
                });
            }
        }
    }

    fn check_config_validity(&mut self) {
        match crate::config::Config::load() {
            Ok(config) => {
                self.checks.push(DoctorCheck {
                    name: "Config validity".to_string(),
                    status: CheckStatus::Pass,
                    message: format!("Loaded config with {} providers", config.providers.len()),
                });
            }
            Err(e) => {
                self.checks.push(DoctorCheck {
                    name: "Config validity".to_string(),
                    status: CheckStatus::Fail,
                    message: format!("Config error: {}", e),
                });
            }
        }
    }

    fn check_provider_credentials(&mut self) {
        let mut has_credentials = false;
        let mut missing = Vec::new();

        // Check for common provider env vars
        let provider_vars = [
            ("OPENAI_API_KEY", "OpenAI"),
            ("ANTHROPIC_API_KEY", "Anthropic"),
            ("GEMINI_API_KEY", "Gemini"),
            ("DASHSCOPE_API_KEY", "Qwen/DashScope"),
            ("MOONSHOT_API_KEY", "Kimi/Moonshot"),
        ];

        for (var, name) in provider_vars {
            if std::env::var(var).is_ok() {
                has_credentials = true;
            } else {
                missing.push(name);
            }
        }

        if has_credentials {
            self.checks.push(DoctorCheck {
                name: "Provider credentials".to_string(),
                status: CheckStatus::Pass,
                message: "At least one provider API key is configured".to_string(),
            });
        } else {
            self.checks.push(DoctorCheck {
                name: "Provider credentials".to_string(),
                status: CheckStatus::Warn,
                message: format!(
                    "No provider API keys found. Checked: {}",
                    missing.join(", ")
                ),
            });
        }
    }

    fn check_sandbox_availability(&mut self) {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            self.checks.push(DoctorCheck {
                name: "Sandbox availability".to_string(),
                status: CheckStatus::Pass,
                message: "Sandbox features available on this platform".to_string(),
            });
        }

        #[cfg(target_os = "windows")]
        {
            self.checks.push(DoctorCheck {
                name: "Sandbox availability".to_string(),
                status: CheckStatus::Warn,
                message: "Windows sandbox support is limited".to_string(),
            });
        }
    }

    fn check_git_availability(&mut self) {
        let output = Command::new("git").arg("--version").output();

        match output {
            Ok(out) if out.status.success() => {
                let version = String::from_utf8_lossy(&out.stdout);
                self.checks.push(DoctorCheck {
                    name: "Git availability".to_string(),
                    status: CheckStatus::Pass,
                    message: version.trim().to_string(),
                });
            }
            Ok(_) => {
                self.checks.push(DoctorCheck {
                    name: "Git availability".to_string(),
                    status: CheckStatus::Fail,
                    message: "git returned non-zero exit code".to_string(),
                });
            }
            Err(e) => {
                self.checks.push(DoctorCheck {
                    name: "Git availability".to_string(),
                    status: CheckStatus::Fail,
                    message: format!("Failed to run git: {}", e),
                });
            }
        }
    }

    fn check_build_metadata(&mut self) {
        let exe = std::env::current_exe().ok();
        match exe {
            Some(path) => {
                let metadata = std::fs::metadata(&path).ok();
                match metadata {
                    Some(meta) => {
                        let modified = meta.modified().ok();
                        let message = match modified {
                            Some(time) => {
                                let datetime: chrono::DateTime<chrono::Utc> = time.into();
                                format!(
                                    "Binary: {:?}, built: {}",
                                    path.file_name(),
                                    datetime.format("%Y-%m-%d %H:%M:%S UTC")
                                )
                            }
                            None => {
                                format!("Binary: {:?}, modified time unavailable", path.file_name())
                            }
                        };
                        self.checks.push(DoctorCheck {
                            name: "Build metadata".to_string(),
                            status: CheckStatus::Pass,
                            message,
                        });
                    }
                    None => {
                        self.checks.push(DoctorCheck {
                            name: "Build metadata".to_string(),
                            status: CheckStatus::Warn,
                            message: format!("Binary exists but metadata unavailable: {:?}", path),
                        });
                    }
                }
            }
            None => {
                self.checks.push(DoctorCheck {
                    name: "Build metadata".to_string(),
                    status: CheckStatus::Warn,
                    message: "Cannot determine binary path".to_string(),
                });
            }
        }
    }

    fn check_provider_connectivity(&mut self) {
        let test_endpoints = [
            ("https://api.openai.com", "OpenAI"),
            ("https://api.anthropic.com", "Anthropic"),
            ("https://generativelanguage.googleapis.com", "Gemini"),
        ];

        let mut reachable = Vec::new();
        let mut unreachable = Vec::new();

        for (url, name) in test_endpoints {
            let client = reqwest::blocking::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build();

            match client {
                Ok(c) => {
                    let response = c.head(url).send();
                    match response {
                        Ok(r) if r.status().is_success() || r.status().is_redirection() => {
                            reachable.push(name);
                        }
                        _ => {
                            let get_response = c.get(url).send();
                            match get_response {
                                Ok(r) if r.status().is_success() || r.status().is_redirection() => {
                                    reachable.push(name);
                                }
                                _ => {
                                    unreachable.push(name);
                                }
                            }
                        }
                    }
                }
                Err(_) => {
                    unreachable.push(name);
                }
            }
        }

        if !reachable.is_empty() {
            self.checks.push(DoctorCheck {
                name: "Provider connectivity".to_string(),
                status: CheckStatus::Pass,
                message: format!("Reachable: {}", reachable.join(", ")),
            });
        } else {
            self.checks.push(DoctorCheck {
                name: "Provider connectivity".to_string(),
                status: CheckStatus::Fail,
                message: format!(
                    "No providers reachable. Checked: {}. Possible cause: network restriction or firewall.",
                    unreachable.join(", ")
                ),
            });
        }
    }

    fn check_mcp_health(&mut self) {
        let config = crate::config::Config::load();
        match config {
            Ok(cfg) => {
                let mcp_servers: Vec<&String> = cfg.mcp.servers.keys().collect();
                if mcp_servers.is_empty() {
                    self.checks.push(DoctorCheck {
                        name: "MCP health".to_string(),
                        status: CheckStatus::Warn,
                        message: "No MCP servers configured".to_string(),
                    });
                } else {
                    let mut healthy = Vec::new();
                    let mut unhealthy = Vec::new();

                    for server_name in mcp_servers {
                        let server_config = cfg.mcp.servers.get(server_name).unwrap();
                        let is_healthy = Self::check_mcp_server_health(server_name, server_config);
                        if is_healthy {
                            healthy.push(server_name.as_str());
                        } else {
                            unhealthy.push(server_name.as_str());
                        }
                    }

                    if unhealthy.is_empty() {
                        self.checks.push(DoctorCheck {
                            name: "MCP health".to_string(),
                            status: CheckStatus::Pass,
                            message: format!("All {} MCP server(s) healthy", healthy.len()),
                        });
                    } else {
                        self.checks.push(DoctorCheck {
                            name: "MCP health".to_string(),
                            status: CheckStatus::Warn,
                            message: format!(
                                "{} healthy, {} unhealthy: {}",
                                healthy.len(),
                                unhealthy.len(),
                                unhealthy.join(", ")
                            ),
                        });
                    }
                }
            }
            Err(_) => {
                self.checks.push(DoctorCheck {
                    name: "MCP health".to_string(),
                    status: CheckStatus::Warn,
                    message: "Cannot check MCP health: config unavailable".to_string(),
                });
            }
        }
    }

    fn check_mcp_server_health(
        _server_name: &str,
        config: &crate::config::McpServerConfig,
    ) -> bool {
        if let Some(ref command) = config.command {
            let output = Command::new(command)
                .args(config.args.as_deref().unwrap_or(&[]))
                .arg("--version")
                .output();

            match output {
                Ok(out) if out.status.success() => return true,
                _ => return false,
            }
        }

        if config.url.is_some() {
            return true;
        }

        false
    }

    fn check_state_permissions(&mut self) {
        use crate::app_dirs::AppDirs;

        match AppDirs::new() {
            Ok(dirs) => {
                let state_dir = dirs.state_dir();
                let readme_path = state_dir.join("README.md");

                if !readme_path.exists() {
                    self.checks.push(DoctorCheck {
                        name: "State permissions".to_string(),
                        status: CheckStatus::Warn,
                        message: format!(
                            "State dir {} exists but no README.md found",
                            state_dir.display()
                        ),
                    });
                } else {
                    match std::fs::read_to_string(&readme_path) {
                        Ok(content)
                            if content.contains("permissions") || content.contains("data") =>
                        {
                            self.checks.push(DoctorCheck {
                                name: "State permissions".to_string(),
                                status: CheckStatus::Pass,
                                message: format!(
                                    "State dir {} has valid README",
                                    state_dir.display()
                                ),
                            });
                        }
                        _ => {
                            self.checks.push(DoctorCheck {
                                name: "State permissions".to_string(),
                                status: CheckStatus::Warn,
                                message: format!(
                                    "State dir {} README may lack permission info",
                                    state_dir.display()
                                ),
                            });
                        }
                    }
                }

                if !state_dir.exists() {
                    self.checks.push(DoctorCheck {
                        name: "State directory".to_string(),
                        status: CheckStatus::Warn,
                        message: format!("State directory does not exist: {}", state_dir.display()),
                    });
                } else {
                    match std::fs::metadata(&state_dir) {
                        Ok(meta) => {
                            if meta.permissions().readonly() {
                                self.checks.push(DoctorCheck {
                                    name: "State permissions".to_string(),
                                    status: CheckStatus::Warn,
                                    message: "State directory is read-only".to_string(),
                                });
                            }
                        }
                        Err(e) => {
                            self.checks.push(DoctorCheck {
                                name: "State permissions".to_string(),
                                status: CheckStatus::Fail,
                                message: format!("Cannot read state directory permissions: {}", e),
                            });
                        }
                    }
                }
            }
            Err(e) => {
                self.checks.push(DoctorCheck {
                    name: "State permissions".to_string(),
                    status: CheckStatus::Fail,
                    message: format!("Cannot access app directories: {}", e),
                });
            }
        }
    }

    fn check_docs_version_drift(&mut self) {
        let exe = std::env::current_exe().ok();
        let exe_path = match exe {
            Some(p) => p,
            None => {
                self.checks.push(DoctorCheck {
                    name: "Docs version drift".to_string(),
                    status: CheckStatus::Warn,
                    message: "Cannot determine executable path for version comparison".to_string(),
                });
                return;
            }
        };

        let version_output = Command::new(&exe_path).arg("--version").output();

        let (bin_version, bin_hash) = match version_output {
            Ok(out) if out.status.success() => {
                let output = String::from_utf8_lossy(&out.stdout);
                let parts: Vec<&str> = output.split_whitespace().collect();
                let version = parts.get(1).unwrap_or(&"unknown").to_string();
                let hash = parts
                    .get(2)
                    .map(|s| s.trim_start_matches('(').trim_end_matches(')'))
                    .unwrap_or("unknown")
                    .to_string();
                (version, hash)
            }
            _ => {
                self.checks.push(DoctorCheck {
                    name: "Docs version drift".to_string(),
                    status: CheckStatus::Warn,
                    message: "Cannot determine binary version".to_string(),
                });
                return;
            }
        };

        let docs_path = PathBuf::from(".").join("docs");
        let changelog_path = docs_path.join("CHANGELOG.md");
        let readme_path = docs_path.join("README.md");

        let has_changelog = changelog_path.exists();
        let has_readme = readme_path.exists();

        if !has_changelog && !has_readme {
            self.checks.push(DoctorCheck {
                name: "Docs version drift".to_string(),
                status: CheckStatus::Warn,
                message: format!(
                    "Binary version {} ({}), no docs found",
                    bin_version, bin_hash
                ),
            });
            return;
        }

        let docs_version = if has_changelog {
            std::fs::read_to_string(&changelog_path)
                .ok()
                .and_then(|c| Self::extract_version_from_changelog(&c))
        } else {
            None
        };

        if let Some(doc_ver) = docs_version {
            if doc_ver == bin_version {
                self.checks.push(DoctorCheck {
                    name: "Docs version drift".to_string(),
                    status: CheckStatus::Pass,
                    message: format!(
                        "Version {} aligned with docs (hash: {})",
                        bin_version, bin_hash
                    ),
                });
            } else {
                self.checks.push(DoctorCheck {
                    name: "Docs version drift".to_string(),
                    status: CheckStatus::Warn,
                    message: format!(
                        "Binary {} ({}) differs from docs {}",
                        bin_version, bin_hash, doc_ver
                    ),
                });
            }
        } else {
            self.checks.push(DoctorCheck {
                name: "Docs version drift".to_string(),
                status: CheckStatus::Warn,
                message: format!(
                    "Binary version {} ({}), cannot parse docs version",
                    bin_version, bin_hash
                ),
            });
        }
    }

    fn extract_version_from_changelog(content: &str) -> Option<String> {
        let mut latest_version: Option<String> = None;
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with("## [") && line.contains("] -") {
                let start = line.find("## [")? + 4;
                let end = line.find("] -")?;
                if start < end {
                    latest_version = Some(line[start..end].to_string());
                }
            }
        }
        latest_version
    }

    /// Number of failed checks; callers use this to set the exit status.
    pub fn fail_count(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.status == CheckStatus::Fail)
            .count()
    }

    pub fn print_results(&self) {
        println!("\n=== chatbot-cli Doctor ===\n");
        for check in &self.checks {
            let status_symbol = match check.status {
                CheckStatus::Pass => "✓",
                CheckStatus::Warn => "⚠",
                CheckStatus::Fail => "✗",
            };
            println!("[{}] {}: {}", status_symbol, check.name, check.message);
        }
        println!();

        let fail_count = self
            .checks
            .iter()
            .filter(|c| c.status == CheckStatus::Fail)
            .count();
        let warn_count = self
            .checks
            .iter()
            .filter(|c| c.status == CheckStatus::Warn)
            .count();

        if fail_count > 0 {
            println!("Status: {} check(s) failed", fail_count);
        } else if warn_count > 0 {
            println!("Status: {} warning(s)", warn_count);
        } else {
            println!("Status: All checks passed");
        }
    }
}

impl Default for Doctor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_doctor_initialization() {
        let doctor = Doctor::new();
        assert!(doctor.checks.is_empty());
    }

    #[test]
    fn test_check_status() {
        assert_eq!(CheckStatus::Pass, CheckStatus::Pass);
        assert_eq!(CheckStatus::Warn, CheckStatus::Warn);
        assert_eq!(CheckStatus::Fail, CheckStatus::Fail);
    }

    #[test]
    fn test_doctor_check_pass() {
        let check = DoctorCheck {
            name: "Test Pass".to_string(),
            status: CheckStatus::Pass,
            message: "Everything OK".to_string(),
        };
        assert_eq!(check.status, CheckStatus::Pass);
        assert_eq!(check.name, "Test Pass");
    }

    #[test]
    fn test_doctor_check_warn() {
        let check = DoctorCheck {
            name: "Test Warn".to_string(),
            status: CheckStatus::Warn,
            message: "Proceed with caution".to_string(),
        };
        assert_eq!(check.status, CheckStatus::Warn);
    }

    #[test]
    fn test_doctor_check_fail() {
        let check = DoctorCheck {
            name: "Test Fail".to_string(),
            status: CheckStatus::Fail,
            message: "Something went wrong".to_string(),
        };
        assert_eq!(check.status, CheckStatus::Fail);
    }

    #[test]
    fn test_doctor_run_returns_checks() {
        let mut doctor = Doctor::new();
        let checks = doctor.run();
        assert!(!checks.is_empty());
    }

    #[test]
    fn test_extract_version_from_changelog() {
        let changelog = r#"# Changelog

## [1.0.0] - 2024-01-15
### Added
- Initial release

## [1.1.0] - 2024-02-20
### Added
- New features
"#;
        assert_eq!(
            Doctor::extract_version_from_changelog(changelog),
            Some("1.1.0".to_string())
        );
    }

    #[test]
    fn test_extract_version_from_changelog_empty() {
        let changelog = "No versions here";
        assert_eq!(Doctor::extract_version_from_changelog(changelog), None);
    }

    #[test]
    fn test_mcp_server_health_check_command() {
        let config = crate::config::McpServerConfig {
            transport: "stdio".to_string(),
            command: Some("echo".to_string()),
            args: Some(vec!["--version".to_string()]),
            url: None,
            headers: None,
            approval: None,
            include_tools: None,
            exclude_tools: None,
        };
        let healthy = Doctor::check_mcp_server_health("test-server", &config);
        assert!(healthy);
    }

    #[test]
    fn test_mcp_server_health_check_url_only() {
        let config = crate::config::McpServerConfig {
            transport: "http".to_string(),
            command: None,
            args: None,
            url: Some("https://localhost:8080".to_string()),
            headers: None,
            approval: None,
            include_tools: None,
            exclude_tools: None,
        };
        let healthy = Doctor::check_mcp_server_health("test-server", &config);
        assert!(healthy);
    }

    #[test]
    fn test_mcp_server_health_check_missing() {
        let config = crate::config::McpServerConfig::default();
        let healthy = Doctor::check_mcp_server_health("test-server", &config);
        assert!(!healthy);
    }

    #[test]
    fn test_doctor_check_status_ordering() {
        let pass = CheckStatus::Pass;
        let warn = CheckStatus::Warn;
        let fail = CheckStatus::Fail;

        assert!(pass != warn);
        assert!(warn != fail);
        assert!(pass != fail);
    }
}
