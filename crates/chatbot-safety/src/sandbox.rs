use crate::error::{Error, Result};
use std::borrow::Cow;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub enum Platform {
    MacOS,
    Linux,
    Windows,
    Unknown,
}

impl Platform {
    pub fn current() -> Self {
        #[cfg(target_os = "macos")]
        {
            Platform::MacOS
        }
        #[cfg(target_os = "linux")]
        {
            Platform::Linux
        }
        #[cfg(target_os = "windows")]
        {
            Platform::Windows
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        {
            Platform::Unknown
        }
    }

    pub fn supports_sandbox(&self) -> bool {
        matches!(self, Platform::MacOS | Platform::Linux)
    }

    pub fn name(&self) -> &'static str {
        match self {
            Platform::MacOS => "macOS",
            Platform::Linux => "Linux",
            Platform::Windows => "Windows",
            Platform::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FilesystemSandbox {
    allowed_paths: HashSet<PathBuf>,
    denied_paths: HashSet<PathBuf>,
    symlink_resolution: bool,
    platform: Platform,
}

impl FilesystemSandbox {
    pub fn new() -> Self {
        Self {
            allowed_paths: HashSet::new(),
            denied_paths: HashSet::new(),
            symlink_resolution: true,
            platform: Platform::current(),
        }
    }

    pub fn with_allowed_path(mut self, path: PathBuf) -> Self {
        self.allowed_paths.insert(path);
        self
    }

    pub fn with_denied_path(mut self, path: PathBuf) -> Self {
        self.denied_paths.insert(path);
        self
    }

    pub fn with_symlink_resolution(mut self, resolve: bool) -> Self {
        self.symlink_resolution = resolve;
        self
    }

    pub fn is_path_allowed(&self, path: &Path) -> Result<()> {
        let check_path = self.resolve_path(path);

        for denied in &self.denied_paths {
            if Self::path_starts_with(path, denied) || self.matches_rule(&check_path, denied) {
                return Err(Error::Safety(format!(
                    "Path '{}' is in denied directory '{}'",
                    check_path.display(),
                    denied.display()
                )));
            }
        }

        if self.allowed_paths.is_empty() {
            return Ok(());
        }

        for allowed in &self.allowed_paths {
            if self.matches_rule(&check_path, allowed) {
                return Ok(());
            }
        }

        Err(Error::Safety(format!(
            "Path '{}' is not in allowed directories",
            check_path.display()
        )))
    }

    fn matches_rule(&self, path: &Path, rule: &Path) -> bool {
        Self::path_starts_with(path, rule) || Self::path_starts_with(path, &self.resolve_path(rule))
    }

    fn path_starts_with(path: &Path, prefix: &Path) -> bool {
        let path_components: Vec<_> = path.components().collect();
        let prefix_components: Vec<_> = prefix.components().collect();

        if prefix_components.len() > path_components.len() {
            return false;
        }

        // Check if any component up to the prefix boundary (inclusive) is ParentDir.
        // This catches both /workspace/../etc (escapes via .. before etc)
        // and /workspace/foo/../bar (escapes via .. before prefix boundary)
        for i in 0..=prefix_components.len() {
            if i < path_components.len() && path_components[i] == Component::ParentDir {
                return false;
            }
        }

        path_components[..prefix_components.len()] == prefix_components[..]
    }

    fn resolve_path<'a>(&self, path: &'a Path) -> Cow<'a, Path> {
        if self.symlink_resolution && self.platform.supports_sandbox() {
            if let Ok(canonical) = path.canonicalize() {
                return Cow::Owned(canonical);
            }
        }
        Cow::Borrowed(path)
    }

    pub fn platform_warning(&self) -> Option<String> {
        if !self.platform.supports_sandbox() {
            Some(format!(
                "Sandbox enforcement is not available on {}. \
                 Filesystem access will not be restricted.",
                self.platform.name()
            ))
        } else {
            None
        }
    }
}

impl Default for FilesystemSandbox {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct ProcessSandbox {
    platform: Platform,
    max_processes: Option<u32>,
    allowed_commands: HashSet<String>,
}

impl ProcessSandbox {
    pub fn new() -> Self {
        Self {
            platform: Platform::current(),
            max_processes: None,
            allowed_commands: HashSet::new(),
        }
    }

    pub fn with_max_processes(mut self, max: u32) -> Self {
        self.max_processes = Some(max);
        self
    }

    pub fn with_allowed_command(mut self, cmd: String) -> Self {
        self.allowed_commands.insert(cmd);
        self
    }

    pub fn is_command_allowed(&self, command: &str) -> Result<()> {
        if !self.allowed_commands.is_empty() && !self.allowed_commands.contains(command) {
            return Err(Error::Safety(format!(
                "Command '{}' is not in the allowed list",
                command
            )));
        }

        Ok(())
    }

    pub fn check_process_limit(&self, current_count: u32) -> Result<()> {
        if let Some(max) = self.max_processes {
            if current_count >= max {
                return Err(Error::Safety(format!("Process limit {} exceeded", max)));
            }
        }
        Ok(())
    }

    pub fn platform_warning(&self) -> Option<String> {
        if !self.platform.supports_sandbox() {
            Some(format!(
                "Process sandbox is not available on {}. \
                 Process execution will not be restricted.",
                self.platform.name()
            ))
        } else {
            None
        }
    }
}

impl Default for ProcessSandbox {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct NetworkSandbox {
    platform: Platform,
    allowed_domains: HashSet<String>,
    denied_domains: HashSet<String>,
    default_deny: bool,
    isolation_enabled: bool,
}

impl NetworkSandbox {
    pub fn new() -> Self {
        Self {
            platform: Platform::current(),
            allowed_domains: HashSet::new(),
            denied_domains: HashSet::new(),
            default_deny: true,
            isolation_enabled: false,
        }
    }

    pub fn with_allowed_domain(mut self, domain: String) -> Self {
        self.allowed_domains.insert(domain);
        self
    }

    pub fn with_denied_domain(mut self, domain: String) -> Self {
        self.denied_domains.insert(domain);
        self
    }

    pub fn with_default_deny(mut self, deny: bool) -> Self {
        self.default_deny = deny;
        self
    }

    pub fn with_isolation_enabled(mut self, enabled: bool) -> Self {
        self.isolation_enabled = enabled;
        self
    }

    pub fn is_domain_allowed(&self, domain: &str) -> bool {
        if self.denied_domains.contains(domain) {
            return false;
        }

        if self.allowed_domains.is_empty() {
            return !self.default_deny;
        }

        self.allowed_domains.contains(domain)
    }

    pub fn check_network_access(&self, domain: Option<&str>) -> Result<()> {
        if !self.isolation_enabled {
            return Ok(());
        }

        if !self.platform.supports_sandbox() {
            return Err(Error::Safety(
                "Network isolation is not supported on this platform".to_string(),
            ));
        }

        if let Some(domain) = domain {
            if !self.is_domain_allowed(domain) {
                return Err(Error::Safety(format!(
                    "Network access to domain '{}' is not allowed",
                    domain
                )));
            }
        }

        Ok(())
    }

    pub fn platform_warning(&self) -> Option<String> {
        if self.isolation_enabled && !self.platform.supports_sandbox() {
            Some(format!(
                "Network isolation is not available on {}. \
                 Network access will not be restricted.",
                self.platform.name()
            ))
        } else {
            None
        }
    }
}

impl Default for NetworkSandbox {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct OsSandbox {
    pub filesystem: FilesystemSandbox,
    pub process: ProcessSandbox,
    pub network: NetworkSandbox,
    platform: Platform,
    enforcement_enabled: bool,
}

impl OsSandbox {
    pub fn new() -> Self {
        let platform = Platform::current();
        let enforcement = platform.supports_sandbox();

        Self {
            filesystem: FilesystemSandbox::new(),
            process: ProcessSandbox::new(),
            network: NetworkSandbox::new().with_isolation_enabled(true),
            platform,
            enforcement_enabled: enforcement,
        }
    }

    pub fn with_enforcement(mut self, enabled: bool) -> Self {
        self.enforcement_enabled = enabled;
        self
    }

    pub fn is_enforcement_available(&self) -> bool {
        self.platform.supports_sandbox()
    }

    pub fn platform(&self) -> &Platform {
        &self.platform
    }

    pub fn get_warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();

        if !self.enforcement_enabled {
            warnings.push("Sandbox enforcement is disabled.".to_string());
            return warnings;
        }

        if let Some(w) = self.filesystem.platform_warning() {
            warnings.push(w);
        }
        if let Some(w) = self.process.platform_warning() {
            warnings.push(w);
        }
        if let Some(w) = self.network.platform_warning() {
            warnings.push(w);
        }

        warnings
    }

    pub fn check_all(
        &self,
        path: &Path,
        command: Option<&str>,
        domain: Option<&str>,
    ) -> Result<()> {
        if !self.enforcement_enabled {
            return Ok(());
        }

        self.filesystem.is_path_allowed(path)?;

        if let Some(cmd) = command {
            self.process.is_command_allowed(cmd)?;
        }

        if let Some(d) = domain {
            self.network.check_network_access(Some(d))?;
        }

        Ok(())
    }
}

impl Default for OsSandbox {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_platform_detection() {
        let platform = Platform::current();
        assert!(!platform.name().is_empty());
    }

    #[test]
    fn test_platform_supports_sandbox() {
        let platform = Platform::current();
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            assert!(platform.supports_sandbox());
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            assert!(!platform.supports_sandbox());
        }
    }

    #[test]
    fn test_filesystem_sandbox_allowed_path() {
        let sandbox = FilesystemSandbox::new().with_allowed_path(PathBuf::from("/tmp"));

        assert!(sandbox.is_path_allowed(&PathBuf::from("/tmp/test")).is_ok());
    }

    #[test]
    fn test_filesystem_sandbox_denied_path() {
        let sandbox = FilesystemSandbox::new().with_denied_path(PathBuf::from("/etc"));

        assert!(sandbox
            .is_path_allowed(&PathBuf::from("/etc/passwd"))
            .is_err());
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn filesystem_rules_match_a_symlinked_directory_and_its_target() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("directory");
        std::fs::create_dir(&directory).unwrap();
        std::fs::write(directory.join("file.txt"), "fixture").unwrap();
        let alias = temp.path().join("alias");
        std::os::unix::fs::symlink(&directory, &alias).unwrap();

        let allowed = FilesystemSandbox::new().with_allowed_path(alias.clone());
        let denied = allowed.clone().with_denied_path(alias.clone());
        for path in [alias.join("file.txt"), directory.join("file.txt")] {
            assert!(allowed.is_path_allowed(&path).is_ok());
            assert!(denied.is_path_allowed(&path).is_err());
        }
        assert!(allowed.is_path_allowed(&alias.join("new.txt")).is_ok());
        assert!(denied.is_path_allowed(&alias.join("new.txt")).is_err());
    }

    #[test]
    fn test_filesystem_sandbox_empty_allows() {
        let sandbox = FilesystemSandbox::new();
        assert!(sandbox.is_path_allowed(&PathBuf::from("/any/path")).is_ok());
    }

    #[test]
    fn test_process_sandbox_command_check() {
        let sandbox = ProcessSandbox::new().with_allowed_command("rm".to_string());

        assert!(sandbox.is_command_allowed("rm").is_ok());
        assert!(sandbox.is_command_allowed("ls").is_err());
    }

    #[test]
    fn test_process_sandbox_process_limit() {
        let sandbox = ProcessSandbox::new().with_max_processes(5);
        assert!(sandbox.check_process_limit(3).is_ok());
        assert!(sandbox.check_process_limit(5).is_err());
    }

    #[test]
    fn test_network_sandbox_domain_check() {
        let sandbox = NetworkSandbox::new()
            .with_default_deny(false)
            .with_allowed_domain("api.example.com".to_string());

        assert!(sandbox.is_domain_allowed("api.example.com"));
        assert!(!sandbox.is_domain_allowed("other.com"));
    }

    #[test]
    fn test_network_sandbox_isolation() {
        let sandbox = NetworkSandbox::new()
            .with_isolation_enabled(true)
            .with_default_deny(true);

        assert!(sandbox.check_network_access(Some("allowed.com")).is_err());
    }

    #[test]
    fn test_os_sandbox_warnings_when_disabled() {
        let sandbox = OsSandbox::new().with_enforcement(false);
        let warnings = sandbox.get_warnings();
        assert!(warnings.iter().any(|w| w.contains("disabled")));
    }

    #[test]
    fn test_os_sandbox_constructor() {
        let sandbox = OsSandbox::new();
        assert!(!sandbox.platform().name().is_empty());
    }

    #[test]
    fn test_filesystem_sandbox_symlink_resolution() {
        let sandbox = FilesystemSandbox::new()
            .with_allowed_path(PathBuf::from("/tmp"))
            .with_symlink_resolution(false);

        assert!(sandbox.is_path_allowed(&PathBuf::from("/tmp")).is_ok());
    }

    // Task 118-120: Sandbox backend tests

    #[test]
    fn test_current_platform_sandbox_available() {
        // On current platform, sandbox should be available for MacOS/Linux
        let sandbox = OsSandbox::new();
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            assert!(sandbox.is_enforcement_available());
        }
        #[cfg(target_os = "windows")]
        {
            assert!(!sandbox.is_enforcement_available());
        }
    }

    #[test]
    fn test_unsupported_platform_fallback() {
        // Test that Platform::Windows always returns unsupported
        let platform = Platform::Windows;
        assert!(!platform.supports_sandbox());
    }

    #[test]
    fn test_windows_fallback_behavior() {
        let platform = Platform::Windows;
        assert!(!platform.supports_sandbox());

        let sandbox = OsSandbox::new();
        #[cfg(not(target_os = "windows"))]
        {
            // On non-Windows, enforcement is available
            assert!(sandbox.is_enforcement_available());
        }
        #[cfg(target_os = "windows")]
        {
            // On Windows, enforcement is not available
            assert!(!sandbox.is_enforcement_available());
        }
    }

    #[test]
    fn test_filesystem_sandbox_nested_paths() {
        let sandbox = FilesystemSandbox::new().with_allowed_path(PathBuf::from("/workspace"));

        // Nested paths within allowed directory
        assert!(sandbox
            .is_path_allowed(&PathBuf::from("/workspace/src/main.rs"))
            .is_ok());
        assert!(sandbox
            .is_path_allowed(&PathBuf::from("/workspace/src/lib.rs"))
            .is_ok());
        assert!(sandbox
            .is_path_allowed(&PathBuf::from("/workspace/Cargo.toml"))
            .is_ok());
    }

    #[test]
    fn test_filesystem_sandbox_path_traversal() {
        let sandbox = FilesystemSandbox::new().with_allowed_path(PathBuf::from("/workspace"));

        // Path traversal attempts should be denied
        let result = sandbox.is_path_allowed(&PathBuf::from("/workspace/../etc/passwd"));
        assert!(result.is_err());
    }

    #[test]
    fn test_process_sandbox_multiple_commands() {
        let mut sandbox = ProcessSandbox::new();
        sandbox = sandbox.with_allowed_command("rm".to_string());
        sandbox = sandbox.with_allowed_command("cp".to_string());
        sandbox = sandbox.with_allowed_command("mv".to_string());

        assert!(sandbox.is_command_allowed("rm").is_ok());
        assert!(sandbox.is_command_allowed("cp").is_ok());
        assert!(sandbox.is_command_allowed("mv").is_ok());
        assert!(sandbox.is_command_allowed("ls").is_err());
    }

    #[test]
    fn test_network_sandbox_deny_takes_precedence() {
        let sandbox = NetworkSandbox::new()
            .with_allowed_domain("example.com".to_string())
            .with_denied_domain("example.com".to_string())
            .with_default_deny(false);

        // Denied domain should be denied even if in allowed list
        assert!(!sandbox.is_domain_allowed("example.com"));
    }

    #[test]
    fn test_network_sandbox_default_allow() {
        let sandbox = NetworkSandbox::new().with_default_deny(false);
        assert!(sandbox.is_domain_allowed("any.domain.com"));
    }

    #[test]
    fn test_network_sandbox_default_deny() {
        let sandbox = NetworkSandbox::new().with_default_deny(true);
        assert!(!sandbox.is_domain_allowed("any.domain.com"));
    }

    #[test]
    fn test_os_sandbox_check_all_valid() {
        let mut sandbox = OsSandbox::new().with_enforcement(true);
        sandbox.filesystem =
            FilesystemSandbox::new().with_allowed_path(PathBuf::from("/workspace"));
        sandbox.process = ProcessSandbox::new().with_allowed_command("ls".to_string());
        sandbox.network = NetworkSandbox::new()
            .with_isolation_enabled(true)
            .with_allowed_domain("api.example.com".to_string())
            .with_default_deny(true);

        let result = sandbox.check_all(
            &PathBuf::from("/workspace/src"),
            Some("ls"),
            Some("api.example.com"),
        );
        assert!(result.is_ok());
    }

    #[test]
    fn test_os_sandbox_disabled_allows_all() {
        let sandbox = OsSandbox::new().with_enforcement(false);

        // With enforcement disabled, everything is allowed
        assert!(sandbox
            .check_all(&PathBuf::from("/etc/passwd"), Some("rm"), Some("evil.com"))
            .is_ok());
    }

    #[test]
    fn test_filesystem_sandbox_component_based_check() {
        let sandbox =
            FilesystemSandbox::new().with_allowed_path(PathBuf::from("/workspace/project"));

        // Check that component-based path comparison works
        assert!(sandbox
            .is_path_allowed(&PathBuf::from("/workspace/project/src/main.rs"))
            .is_ok());
        assert!(sandbox
            .is_path_allowed(&PathBuf::from("/other/project/src/main.rs"))
            .is_err());
    }

    #[test]
    fn test_process_sandbox_no_limit() {
        let sandbox = ProcessSandbox::new(); // No max_processes set
        assert!(sandbox.check_process_limit(1000).is_ok());
    }

    #[test]
    fn test_network_sandbox_no_domain_check_when_disabled() {
        let sandbox = NetworkSandbox::new().with_isolation_enabled(false);
        assert!(sandbox.check_network_access(Some("any.domain.com")).is_ok());
    }

    #[test]
    fn test_platform_unknown_fallback() {
        let platform = Platform::Unknown;
        assert!(!platform.supports_sandbox());
        assert_eq!(platform.name(), "Unknown");
    }

    #[test]
    fn test_filesystem_sandbox_no_canonicalize_on_unsupported() {
        // When symlink resolution is disabled, should not call canonicalize
        let sandbox = FilesystemSandbox::new()
            .with_allowed_path(PathBuf::from("/tmp"))
            .with_symlink_resolution(false);

        assert!(sandbox.is_path_allowed(&PathBuf::from("/tmp/test")).is_ok());
    }

    #[test]
    fn test_os_sandbox_multiple_warnings() {
        let sandbox = OsSandbox::new().with_enforcement(false);
        let warnings = sandbox.get_warnings();
        assert!(!warnings.is_empty());
    }

    #[test]
    fn test_denied_path_exact_match() {
        let sandbox =
            FilesystemSandbox::new().with_denied_path(PathBuf::from("/workspace/protected"));

        // Exact match should be denied
        assert!(sandbox
            .is_path_allowed(&PathBuf::from("/workspace/protected"))
            .is_err());
    }
}
