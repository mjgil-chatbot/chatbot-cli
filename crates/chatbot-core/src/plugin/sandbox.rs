use crate::plugin::error::{PluginError, PluginResult};
use std::fmt::Debug;
use std::path::{Path, PathBuf};

/// Plugin execution sandbox for isolating plugin execution.
///
/// Provides resource limits and isolation for plugin execution to ensure
/// plugins cannot exceed their allocated resources or access unauthorized
/// system resources.
#[derive(Debug, Clone)]
pub struct SandboxConfig {
    /// Maximum memory in bytes a plugin can use
    pub max_memory_bytes: Option<usize>,
    /// Maximum CPU time in seconds a plugin can use
    pub max_cpu_seconds: Option<u64>,
    /// Maximum number of filesystem operations
    pub max_filesystem_ops: Option<usize>,
    /// Maximum network requests
    pub max_network_requests: Option<usize>,
    /// Whether plugin can access network
    pub allow_network: bool,
    /// Whether plugin can access filesystem
    pub allow_filesystem: bool,
    /// Allowed directory paths (if filesystem allowed)
    pub allowed_paths: Vec<PathBuf>,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            max_memory_bytes: Some(256 * 1024 * 1024), // 256MB default
            max_cpu_seconds: Some(30),                 // 30 seconds default
            max_filesystem_ops: Some(1000),
            max_network_requests: Some(100),
            allow_network: false,
            allow_filesystem: true,
            allowed_paths: Vec::new(),
        }
    }
}

impl SandboxConfig {
    /// Create a new sandbox config with defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set maximum memory in bytes.
    pub fn with_max_memory(mut self, bytes: usize) -> Self {
        self.max_memory_bytes = Some(bytes);
        self
    }

    /// Set maximum CPU time in seconds.
    pub fn with_max_cpu_seconds(mut self, seconds: u64) -> Self {
        self.max_cpu_seconds = Some(seconds);
        self
    }

    /// Set maximum filesystem operations.
    pub fn with_max_filesystem_ops(mut self, ops: usize) -> Self {
        self.max_filesystem_ops = Some(ops);
        self
    }

    /// Allow network access.
    pub fn with_network_access(mut self) -> Self {
        self.allow_network = true;
        self
    }

    /// Add an allowed directory path.
    pub fn with_allowed_path(mut self, path: PathBuf) -> Self {
        self.allowed_paths.push(path);
        self
    }

    /// Verify that this sandbox configuration is valid.
    pub fn validate(&self) -> PluginResult<()> {
        if let Some(max_mem) = self.max_memory_bytes {
            if max_mem == 0 {
                return Err(PluginError::Init(
                    "max_memory_bytes cannot be zero".to_string(),
                ));
            }
        }
        if let Some(max_cpu) = self.max_cpu_seconds {
            if max_cpu == 0 {
                return Err(PluginError::Init(
                    "max_cpu_seconds cannot be zero".to_string(),
                ));
            }
        }
        if let Some(max_fs) = self.max_filesystem_ops {
            if max_fs == 0 {
                return Err(PluginError::Init(
                    "max_filesystem_ops cannot be zero".to_string(),
                ));
            }
        }
        if let Some(max_net) = self.max_network_requests {
            if max_net == 0 {
                return Err(PluginError::Init(
                    "max_network_requests cannot be zero".to_string(),
                ));
            }
        }
        Ok(())
    }
}

/// Sandbox for plugin execution with resource tracking.
///
/// Tracks resource usage and enforces limits defined in SandboxConfig.
#[derive(Debug)]
pub struct Sandbox {
    config: SandboxConfig,
    memory_usage: usize,
    cpu_usage_secs: u64,
    filesystem_ops: usize,
    network_requests: usize,
}

impl Sandbox {
    /// Create a new sandbox with the given configuration.
    pub fn new(config: SandboxConfig) -> Self {
        Self {
            config,
            memory_usage: 0,
            cpu_usage_secs: 0,
            filesystem_ops: 0,
            network_requests: 0,
        }
    }

    /// Create a sandbox with default configuration.
    pub fn new_default() -> Self {
        Self::new(SandboxConfig::default())
    }

    /// Check if the sandbox is healthy (within limits).
    pub fn is_healthy(&self) -> bool {
        if let Some(max_mem) = self.config.max_memory_bytes {
            if self.memory_usage > max_mem {
                return false;
            }
        }
        if let Some(max_cpu) = self.config.max_cpu_seconds {
            if self.cpu_usage_secs > max_cpu {
                return false;
            }
        }
        if let Some(max_fs) = self.config.max_filesystem_ops {
            if self.filesystem_ops > max_fs {
                return false;
            }
        }
        if let Some(max_net) = self.config.max_network_requests {
            if self.network_requests > max_net {
                return false;
            }
        }
        true
    }

    /// Check if a path is allowed by the sandbox.
    pub fn is_path_allowed(&self, path: &Path) -> bool {
        if !self.config.allow_filesystem {
            return false;
        }
        if self.config.allowed_paths.is_empty() {
            return true; // No restrictions if no allowed paths specified
        }
        for allowed in &self.config.allowed_paths {
            if path.starts_with(allowed) {
                return true;
            }
        }
        false
    }

    /// Record memory usage.
    pub fn record_memory(&mut self, bytes: usize) -> PluginResult<()> {
        self.memory_usage += bytes;
        if let Some(max) = self.config.max_memory_bytes {
            if self.memory_usage > max {
                return Err(PluginError::Activation(format!(
                    "Memory limit exceeded: {} > {} bytes",
                    self.memory_usage, max
                )));
            }
        }
        Ok(())
    }

    /// Record CPU usage.
    pub fn record_cpu(&mut self, secs: u64) -> PluginResult<()> {
        self.cpu_usage_secs += secs;
        if let Some(max) = self.config.max_cpu_seconds {
            if self.cpu_usage_secs > max {
                return Err(PluginError::Activation(format!(
                    "CPU limit exceeded: {} > {} seconds",
                    self.cpu_usage_secs, max
                )));
            }
        }
        Ok(())
    }

    /// Record a filesystem operation.
    pub fn record_filesystem_op(&mut self) -> PluginResult<()> {
        self.filesystem_ops += 1;
        if let Some(max) = self.config.max_filesystem_ops {
            if self.filesystem_ops > max {
                return Err(PluginError::Activation(format!(
                    "Filesystem operation limit exceeded: {} > {}",
                    self.filesystem_ops, max
                )));
            }
        }
        Ok(())
    }

    /// Record a network request.
    pub fn record_network_request(&mut self) -> PluginResult<()> {
        if !self.config.allow_network {
            return Err(PluginError::Activation("Network access denied".to_string()));
        }
        self.network_requests += 1;
        if let Some(max) = self.config.max_network_requests {
            if self.network_requests > max {
                return Err(PluginError::Activation(format!(
                    "Network request limit exceeded: {} > {}",
                    self.network_requests, max
                )));
            }
        }
        Ok(())
    }

    /// Get current resource usage stats.
    pub fn usage(&self) -> SandboxUsage {
        SandboxUsage {
            memory_bytes: self.memory_usage,
            cpu_secs: self.cpu_usage_secs,
            filesystem_ops: self.filesystem_ops,
            network_requests: self.network_requests,
        }
    }
}

impl Default for Sandbox {
    fn default() -> Self {
        Self::new(SandboxConfig::default())
    }
}

/// Current resource usage of a sandbox.
#[derive(Debug, Clone)]
pub struct SandboxUsage {
    pub memory_bytes: usize,
    pub cpu_secs: u64,
    pub filesystem_ops: usize,
    pub network_requests: usize,
}

/// Result of sandbox isolation verification.
#[derive(Debug)]
pub struct IsolationResult {
    pub passed: bool,
    pub violations: Vec<String>,
}

impl IsolationResult {
    /// Create a passing result.
    pub fn pass() -> Self {
        Self {
            passed: true,
            violations: Vec::new(),
        }
    }

    /// Create a failing result with violations.
    pub fn fail(violations: Vec<String>) -> Self {
        Self {
            passed: false,
            violations,
        }
    }
}

/// Verify plugin isolation for a sandbox.
///
/// Checks that a plugin cannot access resources outside its sandbox.
pub fn verify_isolation(sandbox: &Sandbox, attempts: &[(&str, &Path)]) -> IsolationResult {
    let mut violations = Vec::new();
    for (description, path) in attempts {
        if !sandbox.is_path_allowed(path) {
            violations.push(format!(
                "{}: path '{}' not allowed",
                description,
                path.display()
            ));
        }
    }
    if violations.is_empty() {
        IsolationResult::pass()
    } else {
        IsolationResult::fail(violations)
    }
}
