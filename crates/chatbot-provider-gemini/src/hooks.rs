//! Gemini-specific provider hooks.
//!
//! Handles workspace settings, approval configuration, and provider-specific
//! hooks that need to live within the Gemini adapter crate.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Gemini workspace settings discovered from `.gemini/` directory.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeminiWorkspaceSettings {
    /// Path to the workspace settings directory.
    pub settings_dir: PathBuf,
    /// Path to GEMINI.md instructions file if present.
    pub instructions_path: Option<PathBuf>,
    /// Path to model preferences file if present.
    pub model_preferences_path: Option<PathBuf>,
    /// Whether to use legacy compatibility mode.
    pub legacy_compat: bool,
}

/// Gemini provider hooks for workspace integration.
///
/// These hooks handle Gemini-specific workspace discovery and configuration
/// without leaking into the shared runtime.
pub struct GeminiProviderHooks {
    workspace_root: Option<PathBuf>,
}

impl GeminiProviderHooks {
    /// Create new hooks for a given workspace root.
    pub fn new(workspace_root: Option<PathBuf>) -> Self {
        Self { workspace_root }
    }

    /// Discover settings in a workspace.
    ///
    /// Looks for `.gemini/` directory and relevant configuration files.
    pub fn discover_settings(&self) -> GeminiWorkspaceSettings {
        let settings_dir = self
            .workspace_root
            .clone()
            .map(|p| p.join(".gemini"))
            .filter(|p| p.exists() && p.is_dir())
            .unwrap_or_default();

        let instructions_path = settings_dir
            .join("GEMINI.md")
            .exists()
            .then(|| settings_dir.join("GEMINI.md"));
        let model_preferences_path = settings_dir
            .join("models.json")
            .exists()
            .then(|| settings_dir.join("models.json"));
        let legacy_compat = settings_dir.join("legacy").exists();

        GeminiWorkspaceSettings {
            settings_dir: settings_dir.clone(),
            instructions_path,
            model_preferences_path,
            legacy_compat,
        }
    }

    /// Get workspace instructions path if available.
    pub fn get_instructions_path(&self) -> Option<PathBuf> {
        self.discover_settings().instructions_path
    }

    /// Get the effective workspace root.
    pub fn workspace_root(&self) -> Option<&Path> {
        self.workspace_root.as_deref()
    }

    /// Check if legacy compatibility mode is enabled.
    pub fn legacy_compat_enabled(&self) -> bool {
        self.discover_settings().legacy_compat
    }

    /// Build Gemini-specific config overrides from workspace settings.
    pub fn build_config_overrides(&self) -> Option<GeminiConfigOverrides> {
        let settings = self.discover_settings();
        // No workspace root or non-existent settings dir means no overrides
        if settings.settings_dir.as_os_str().is_empty() {
            return None;
        }

        let mut overrides = GeminiConfigOverrides::default();

        if let Some(instructions_path) = &settings.instructions_path {
            overrides.instructions_file = Some(instructions_path.clone());
        }

        if settings.legacy_compat {
            overrides.use_legacy_auth = true;
        }

        Some(overrides)
    }
}

impl Default for GeminiProviderHooks {
    fn default() -> Self {
        Self::new(None)
    }
}

/// Configuration overrides derived from workspace settings.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeminiConfigOverrides {
    /// Path to a custom instructions file.
    pub instructions_file: Option<PathBuf>,
    /// Use legacy authentication flow.
    pub use_legacy_auth: bool,
    /// Custom base URL override.
    pub base_url_override: Option<String>,
    /// Custom model preference.
    pub model_preference: Option<String>,
}

/// Load Gemini workspace settings from a directory.
pub fn load_workspace_settings(workspace_root: &Path) -> GeminiWorkspaceSettings {
    GeminiProviderHooks::new(Some(workspace_root.to_path_buf())).discover_settings()
}

/// Check if a workspace has Gemini-specific configuration.
pub fn has_gemini_config(workspace_root: &Path) -> bool {
    let gemini_dir = workspace_root.join(".gemini");
    gemini_dir.exists() && gemini_dir.is_dir()
}

/// Get the path to Gemini instructions for a workspace.
pub fn get_instructions_path(workspace_root: &Path) -> Option<PathBuf> {
    let gemini_md = workspace_root.join(".gemini/GEMINI.md");
    if gemini_md.exists() {
        Some(gemini_md)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_gemini_provider_hooks_new() {
        let hooks = GeminiProviderHooks::new(None);
        assert!(hooks.workspace_root().is_none());
    }

    #[test]
    fn test_gemini_provider_hooks_with_workspace() {
        let hooks = GeminiProviderHooks::new(Some(PathBuf::from("/test/workspace")));
        assert_eq!(
            hooks.workspace_root().map(|p| p.to_path_buf()),
            Some(PathBuf::from("/test/workspace"))
        );
    }

    #[test]
    fn test_gemini_config_overrides_default() {
        let overrides = GeminiConfigOverrides::default();
        assert!(overrides.instructions_file.is_none());
        assert!(!overrides.use_legacy_auth);
        assert!(overrides.base_url_override.is_none());
        assert!(overrides.model_preference.is_none());
    }

    #[test]
    fn test_gemini_config_overrides_with_values() {
        let overrides = GeminiConfigOverrides {
            instructions_file: Some(PathBuf::from("/path/to/GEMINI.md")),
            use_legacy_auth: true,
            base_url_override: Some("https://custom.endpoint.com".to_string()),
            model_preference: Some("gemini-2.0-flash".to_string()),
        };

        assert!(overrides.instructions_file.is_some());
        assert!(overrides.use_legacy_auth);
        assert_eq!(
            overrides.base_url_override.as_deref(),
            Some("https://custom.endpoint.com")
        );
        assert_eq!(
            overrides.model_preference.as_deref(),
            Some("gemini-2.0-flash")
        );
    }

    #[test]
    fn test_workspace_settings_default() {
        let settings = GeminiWorkspaceSettings::default();
        assert!(settings.settings_dir.as_os_str().is_empty());
        assert!(settings.instructions_path.is_none());
        assert!(settings.model_preferences_path.is_none());
        assert!(!settings.legacy_compat);
    }

    #[test]
    fn test_load_workspace_settings_nonexistent() {
        let temp = tempfile::tempdir().unwrap();
        let settings = load_workspace_settings(temp.path());
        // No .gemini directory, so settings should be empty/default
        assert!(settings.settings_dir.as_os_str().is_empty());
    }

    #[test]
    fn test_has_gemini_config_no_directory() {
        let temp = tempfile::tempdir().unwrap();
        assert!(!has_gemini_config(temp.path()));
    }

    #[test]
    fn test_has_gemini_config_with_directory() {
        let temp = tempfile::tempdir().unwrap();
        let gemini_dir = temp.path().join(".gemini");
        fs::create_dir_all(&gemini_dir).unwrap();

        assert!(has_gemini_config(temp.path()));
    }

    #[test]
    fn test_get_instructions_path_not_found() {
        let temp = tempfile::tempdir().unwrap();
        assert!(get_instructions_path(temp.path()).is_none());
    }

    #[test]
    fn test_get_instructions_path_found() {
        let temp = tempfile::tempdir().unwrap();
        let gemini_dir = temp.path().join(".gemini");
        fs::create_dir_all(&gemini_dir).unwrap();
        fs::write(gemini_dir.join("GEMINI.md"), "# Gemini Instructions").unwrap();

        let path = get_instructions_path(temp.path());
        assert!(path.is_some());
        assert!(path.unwrap().ends_with("GEMINI.md"));
    }

    #[test]
    fn test_legacy_compat_detection() {
        let temp = tempfile::tempdir().unwrap();
        let gemini_dir = temp.path().join(".gemini");
        fs::create_dir_all(&gemini_dir).unwrap();
        fs::create_dir_all(gemini_dir.join("legacy")).unwrap();

        let hooks = GeminiProviderHooks::new(Some(temp.path().to_path_buf()));
        assert!(hooks.legacy_compat_enabled());
    }

    #[test]
    fn test_build_config_overrides_without_settings() {
        let hooks = GeminiProviderHooks::new(None);
        let overrides = hooks.build_config_overrides();
        // With no workspace root, no overrides should be built
        assert!(overrides.is_none());
    }

    #[test]
    fn test_provider_hooks_equality() {
        let temp1 = tempfile::tempdir().unwrap();
        let temp2 = tempfile::tempdir().unwrap();

        // Create .gemini dirs to make settings discovery non-empty
        std::fs::create_dir_all(temp1.path().join(".gemini")).unwrap();
        std::fs::create_dir_all(temp2.path().join(".gemini")).unwrap();

        let hooks1 = GeminiProviderHooks::new(Some(temp1.path().to_path_buf()));
        let hooks2 = GeminiProviderHooks::new(Some(temp1.path().to_path_buf()));
        let hooks3 = GeminiProviderHooks::new(Some(temp2.path().to_path_buf()));

        // Same workspace should produce same discoverable settings
        assert_eq!(
            hooks1.discover_settings().settings_dir,
            hooks2.discover_settings().settings_dir
        );
        // Different workspaces should produce different settings dirs
        assert_ne!(
            hooks1.discover_settings().settings_dir,
            hooks3.discover_settings().settings_dir
        );
    }
}
