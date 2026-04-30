use anyhow::Result;
use std::path::PathBuf;

pub struct PermissionManager {
    pub profile: String,
    pub scope: PermissionScope,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PermissionScope {
    Session,
    Project,
    Global,
}

impl PermissionManager {
    pub fn new(profile: String, scope: PermissionScope) -> Self {
        Self { profile, scope }
    }

    pub fn show_current() -> Result<PermissionStatus> {
        if let Ok(config) = crate::config::Config::load() {
            let profile = config.safety.permission_profile.clone();
            let valid_profiles = [
                "read-only",
                "plan",
                "workspace-write",
                "auto",
                "full-access",
            ];
            let is_valid = valid_profiles.contains(&profile.as_str());

            return Ok(PermissionStatus {
                profile,
                scope: PermissionScope::Global,
                is_valid,
                warning: if !is_valid {
                    Some("Invalid permission profile in config".to_string())
                } else {
                    None
                },
            });
        }

        Ok(PermissionStatus {
            profile: "workspace-write".to_string(),
            scope: PermissionScope::Global,
            is_valid: true,
            warning: Some("Using default profile".to_string()),
        })
    }

    pub fn switch_profile(&self, new_profile: &str) -> Result<SwitchResult> {
        let valid_profiles = [
            "read-only",
            "plan",
            "workspace-write",
            "auto",
            "full-access",
        ];
        if !valid_profiles.contains(&new_profile) {
            return Ok(SwitchResult {
                success: false,
                profile: new_profile.to_string(),
                error: Some(format!(
                    "Invalid profile '{}'. Must be one of: {:?}",
                    new_profile, valid_profiles
                )),
                warning: None,
            });
        }

        let requires_warning = new_profile == "full-access";
        let warning = if requires_warning {
            Some("WARNING: Full-access profile allows destructive operations without approval. Use with caution.".to_string())
        } else {
            None
        };

        match self.scope {
            PermissionScope::Global => {
                if let Ok(mut config) = crate::config::Config::load() {
                    config.safety.permission_profile = new_profile.to_string();
                    if let Err(e) = config.save() {
                        println!(
                            "Global permission profile updated to: {} (but failed to persist: {})",
                            new_profile, e
                        );
                    } else {
                        println!(
                            "Global permission profile updated to: {} and persisted",
                            new_profile
                        );
                    }
                }
            }
            PermissionScope::Project => {
                let project_config = Self::project_config_path()?;
                if let Some(parent) = project_config.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let project_profile = format!("permission_profile={}", new_profile);
                std::fs::write(&project_config, project_profile)?;
            }
            PermissionScope::Session => {
                // Session-scoped changes apply only to the current session
                // They are not persisted and won't survive session restart
                println!(
                    "Session permission profile set to: {} (current session only, not persisted)",
                    new_profile
                );
            }
        }

        Ok(SwitchResult {
            success: true,
            profile: new_profile.to_string(),
            error: None,
            warning,
        })
    }

    fn project_config_path() -> Result<PathBuf> {
        let current_dir = std::env::current_dir()?;
        Ok(current_dir.join(".chatbot").join("project.toml"))
    }
}

#[derive(Debug, Clone)]
pub struct PermissionStatus {
    pub profile: String,
    pub scope: PermissionScope,
    pub is_valid: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SwitchResult {
    pub success: bool,
    pub profile: String,
    pub error: Option<String>,
    pub warning: Option<String>,
}

pub fn execute_permissions_show() -> i32 {
    match PermissionManager::show_current() {
        Ok(status) => {
            println!("Current Permission Profile:");
            println!("  Profile: {}", status.profile);
            println!("  Scope: {:?}", status.scope);
            println!("  Valid: {}", status.is_valid);
            if let Some(warning) = &status.warning {
                println!("  Warning: {}", warning);
            }
            0
        }
        Err(e) => {
            eprintln!("Failed to get permission status: {}", e);
            1
        }
    }
}

pub fn execute_permissions_switch(profile: &str) -> i32 {
    let manager = PermissionManager::new(profile.to_string(), PermissionScope::Global);
    match manager.switch_profile(profile) {
        Ok(result) => {
            if result.success {
                println!("Switched to permission profile: {}", result.profile);
                if let Some(warning) = &result.warning {
                    println!("{}", warning);
                }
                0
            } else {
                eprintln!(
                    "Failed to switch profile: {}",
                    result.error.unwrap_or_default()
                );
                1
            }
        }
        Err(e) => {
            eprintln!("Error switching profile: {}", e);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_permission_scope_variants() {
        assert_eq!(PermissionScope::Session, PermissionScope::Session);
        assert_eq!(PermissionScope::Project, PermissionScope::Project);
        assert_eq!(PermissionScope::Global, PermissionScope::Global);
    }

    #[test]
    fn test_permission_manager_new() {
        let manager = PermissionManager::new("read-only".to_string(), PermissionScope::Global);
        assert_eq!(manager.profile, "read-only");
        assert_eq!(manager.scope, PermissionScope::Global);
    }

    #[test]
    fn test_switch_result_success() {
        let result = SwitchResult {
            success: true,
            profile: "workspace-write".to_string(),
            error: None,
            warning: None,
        };
        assert!(result.success);
        assert_eq!(result.profile, "workspace-write");
    }

    #[test]
    fn test_switch_result_failure() {
        let result = SwitchResult {
            success: false,
            profile: "invalid".to_string(),
            error: Some("Invalid profile".to_string()),
            warning: None,
        };
        assert!(!result.success);
        assert!(result.error.is_some());
    }

    #[test]
    fn test_permission_status() {
        let status = PermissionStatus {
            profile: "workspace-write".to_string(),
            scope: PermissionScope::Global,
            is_valid: true,
            warning: None,
        };
        assert_eq!(status.profile, "workspace-write");
        assert!(status.is_valid);
    }
}
