use crate::config::{Config, ProfileConfig};

pub struct ProfileResolver {
    config: Config,
    cli_profile: Option<String>,
    env_profile: Option<String>,
}

impl ProfileResolver {
    pub fn new(config: Config, cli_profile: Option<String>) -> Self {
        let env_profile = std::env::var("CHATBOT_PROFILE")
            .ok()
            .filter(|v| !v.is_empty());
        Self {
            config,
            cli_profile,
            env_profile,
        }
    }

    pub fn resolve_profile(&self) -> ProfileConfig {
        let profile_name = self.get_profile_name();

        self.config
            .profiles
            .get(&profile_name)
            .cloned()
            .unwrap_or_else(ProfileConfig::default)
    }

    fn get_profile_name(&self) -> String {
        if let Some(ref profile) = self.cli_profile {
            return profile.clone();
        }

        if let Some(ref profile) = self.env_profile {
            return profile.clone();
        }

        if self.config.profiles.contains_key("project-default") {
            return "project-default".to_string();
        }

        "default".to_string()
    }

    pub fn resolved_model(&self) -> String {
        self.resolve_profile()
            .model
            .or_else(|| {
                self.config
                    .model
                    .aliases
                    .get(&self.config.model.default.clone())
                    .cloned()
            })
            .unwrap_or_else(|| self.config.model.default.clone())
    }

    pub fn resolved_permission_profile(&self) -> String {
        self.resolve_profile()
            .permission_profile
            .unwrap_or_else(|| self.config.safety.permission_profile.clone())
    }

    pub fn resolved_provider(&self) -> Option<String> {
        self.resolve_profile().provider
    }

    pub fn config(&self) -> &Config {
        &self.config
    }
}

pub fn resolve_model_from_aliases(alias: &str, config: &Config) -> Option<String> {
    config.model.aliases.get(alias).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::{Mutex, MutexGuard, OnceLock};

    fn env_lock() -> &'static Mutex<()> {
        static ENV_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        ENV_LOCK.get_or_init(|| Mutex::new(()))
    }

    /// Saves and restores an environment variable, surviving panics.
    struct EnvVarGuard {
        key: &'static str,
        prior: Option<String>,
        _lock: MutexGuard<'static, ()>,
    }

    impl EnvVarGuard {
        fn set(key: &'static str, value: &str) -> Self {
            let lock = env_lock().lock().expect("env lock should not be poisoned");
            let prior = std::env::var(key).ok();
            std::env::set_var(key, value);
            Self {
                key,
                prior,
                _lock: lock,
            }
        }

        fn unset(key: &'static str) -> Self {
            let lock = env_lock().lock().expect("env lock should not be poisoned");
            let prior = std::env::var(key).ok();
            std::env::remove_var(key);
            Self {
                key,
                prior,
                _lock: lock,
            }
        }
    }

    impl Drop for EnvVarGuard {
        fn drop(&mut self) {
            match &self.prior {
                Some(v) => std::env::set_var(self.key, v),
                None => std::env::remove_var(self.key),
            }
        }
    }

    fn test_config() -> Config {
        let mut profiles = HashMap::new();
        profiles.insert(
            "work".to_string(),
            ProfileConfig {
                model: Some("anthropic:claude-sonnet".to_string()),
                permission_profile: Some("read-only".to_string()),
                provider: Some("anthropic".to_string()),
            },
        );
        profiles.insert(
            "default".to_string(),
            ProfileConfig {
                model: None,
                permission_profile: None,
                provider: None,
            },
        );

        Config {
            model: crate::config::ModelConfig {
                default: "openai:gpt-5.5".to_string(),
                aliases: [("gpt5".to_string(), "openai:gpt-5.5".to_string())]
                    .into_iter()
                    .collect(),
            },
            providers: HashMap::new(),
            routing: Default::default(),
            profiles,
            mcp: Default::default(),
            safety: crate::config::SafetyConfig {
                permission_profile: "workspace-write".to_string(),
                ..Default::default()
            },
            logging: Default::default(),
        }
    }

    #[test]
    fn test_resolve_default_profile() {
        let guard = EnvVarGuard::unset("CHATBOT_PROFILE");
        let config = test_config();
        let resolver = ProfileResolver::new(config, None);

        let profile = resolver.resolve_profile();
        assert!(profile.model.is_none());
        drop(guard);
    }

    #[test]
    fn test_resolve_cli_profile() {
        let config = test_config();
        let resolver = ProfileResolver::new(config, Some("work".to_string()));

        let profile = resolver.resolve_profile();
        assert_eq!(profile.model.as_ref().unwrap(), "anthropic:claude-sonnet");
        assert_eq!(profile.permission_profile.as_ref().unwrap(), "read-only");
    }

    #[test]
    fn test_resolved_model_default() {
        let guard = EnvVarGuard::unset("CHATBOT_PROFILE");
        let config = test_config();
        let resolver = ProfileResolver::new(config, None);

        assert_eq!(resolver.resolved_model(), "openai:gpt-5.5");
        drop(guard);
    }

    #[test]
    fn test_resolved_model_from_profile() {
        let config = test_config();
        let resolver = ProfileResolver::new(config, Some("work".to_string()));

        assert_eq!(resolver.resolved_model(), "anthropic:claude-sonnet");
    }

    #[test]
    fn test_resolved_permission_profile() {
        let config = test_config();
        let resolver = ProfileResolver::new(config, Some("work".to_string()));

        assert_eq!(resolver.resolved_permission_profile(), "read-only");
    }

    #[test]
    fn test_resolved_permission_profile_fallback() {
        let guard = EnvVarGuard::unset("CHATBOT_PROFILE");
        let config = test_config();
        let resolver = ProfileResolver::new(config, None);

        assert_eq!(resolver.resolved_permission_profile(), "workspace-write");
        drop(guard);
    }

    #[test]
    fn test_resolve_model_from_alias() {
        let config = test_config();
        assert_eq!(
            resolve_model_from_aliases("gpt5", &config),
            Some("openai:gpt-5.5".to_string())
        );
    }

    #[test]
    fn test_env_profile_override() {
        let guard = EnvVarGuard::set("CHATBOT_PROFILE", "work");
        let config = test_config();
        let resolver = ProfileResolver::new(config, None);

        assert_eq!(resolver.resolved_model(), "anthropic:claude-sonnet");
        drop(guard);
    }

    #[test]
    fn test_cli_profile_overrides_env() {
        let guard = EnvVarGuard::set("CHATBOT_PROFILE", "default");
        let config = test_config();
        let resolver = ProfileResolver::new(config, Some("work".to_string()));

        assert_eq!(resolver.resolved_model(), "anthropic:claude-sonnet");
        drop(guard);
    }
}
