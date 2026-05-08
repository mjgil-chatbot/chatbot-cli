//! Command implementations for system operations.
//!
//! Implements the logic for each system subcommand.

use crate::{Result, SystemError, SystemSubcommand};

/// Execute a system subcommand.
pub fn execute(cmd: SystemSubcommand) -> Result<String> {
    match cmd {
        SystemSubcommand::Status(_) => execute_status(),
        SystemSubcommand::Config(opts) => execute_config(opts),
        SystemSubcommand::Session(opts) => execute_session(opts),
        SystemSubcommand::Provider(opts) => execute_provider(opts),
        SystemSubcommand::Policy(opts) => execute_policy(opts),
    }
}

fn execute_status() -> Result<String> {
    Ok(serde_json::json!({
        "status": "running",
        "version": env!("CARGO_PKG_VERSION"),
    })
    .to_string())
}

fn execute_config(opts: crate::subcommand::ConfigOpts) -> Result<String> {
    if opts.show {
        return Ok(serde_json::json!({
            "providers": {
                "anthropic": { "enabled": true },
                "openai": { "enabled": true },
                "openrouter": { "enabled": true },
                "google": { "enabled": true }
            }
        })
        .to_string());
    }

    if let Some(key) = opts.get {
        return Ok(serde_json::json!({
            "key": key,
            "value": null,
            "source": "environment"
        })
        .to_string());
    }

    if let Some((key, value)) = opts.set {
        return Ok(serde_json::json!({
            "key": key,
            "value": value,
            "status": "set"
        })
        .to_string());
    }

    Err(SystemError::Command(
        "no config action specified".to_string(),
    ))
}

fn execute_session(opts: crate::subcommand::SessionOpts) -> Result<String> {
    if opts.list {
        return Ok(serde_json::json!({
            "sessions": []
        })
        .to_string());
    }

    if let Some(id) = opts.show {
        return Ok(serde_json::json!({
            "id": id,
            "messages": []
        })
        .to_string());
    }

    if let Some(id) = opts.delete {
        return Ok(serde_json::json!({
            "deleted": id
        })
        .to_string());
    }

    Err(SystemError::Command(
        "no session action specified".to_string(),
    ))
}

fn execute_provider(opts: crate::subcommand::ProviderOpts) -> Result<String> {
    if opts.list {
        return Ok(serde_json::json!({
            "providers": [
                { "id": "anthropic", "name": "Anthropic", "family": "claude" },
                { "id": "openai", "name": "OpenAI", "family": "openai" },
                { "id": "openrouter", "name": "OpenRouter", "family": "openai" },
                { "id": "google", "name": "Google", "family": "gemini" }
            ]
        })
        .to_string());
    }

    if let Some(id) = opts.show {
        return Ok(serde_json::json!({
            "id": id,
            "enabled": true
        })
        .to_string());
    }

    Err(SystemError::Command(
        "no provider action specified".to_string(),
    ))
}

fn execute_policy(opts: crate::subcommand::PolicyOpts) -> Result<String> {
    if opts.show {
        return Ok(serde_json::json!({
            "profile": "standard",
            "rules": []
        })
        .to_string());
    }

    if let Some(profile) = opts.set_profile {
        return Ok(serde_json::json!({
            "profile": profile,
            "status": "set"
        })
        .to_string());
    }

    Err(SystemError::Command(
        "no policy action specified".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subcommand::{ConfigOpts, PolicyOpts, ProviderOpts, SessionOpts, StatusOpts};

    #[test]
    fn test_execute_status() {
        let result = execute(SystemSubcommand::Status(StatusOpts {}));
        assert!(result.is_ok());
        let output: serde_json::Value = serde_json::from_str(&result.unwrap()).unwrap();
        assert_eq!(output["status"], "running");
    }

    #[test]
    fn test_execute_config_show() {
        let opts = ConfigOpts {
            show: true,
            get: None,
            set: None,
        };
        let result = execute(SystemSubcommand::Config(opts));
        assert!(result.is_ok());
    }

    #[test]
    fn test_execute_config_get() {
        let opts = ConfigOpts {
            show: false,
            get: Some("api_key".into()),
            set: None,
        };
        let result = execute(SystemSubcommand::Config(opts));
        assert!(result.is_ok());
    }

    #[test]
    fn test_execute_config_set() {
        let opts = ConfigOpts {
            show: false,
            get: None,
            set: Some(("model".into(), "gpt-4".into())),
        };
        let result = execute(SystemSubcommand::Config(opts));
        assert!(result.is_ok());
    }

    #[test]
    fn test_execute_session_list() {
        let opts = SessionOpts {
            list: true,
            show: None,
            delete: None,
        };
        let result = execute(SystemSubcommand::Session(opts));
        assert!(result.is_ok());
    }

    #[test]
    fn test_execute_session_show() {
        let opts = SessionOpts {
            list: false,
            show: Some("session-123".into()),
            delete: None,
        };
        let result = execute(SystemSubcommand::Session(opts));
        assert!(result.is_ok());
    }

    #[test]
    fn test_execute_provider_list() {
        let opts = ProviderOpts {
            list: true,
            show: None,
        };
        let result = execute(SystemSubcommand::Provider(opts));
        assert!(result.is_ok());
        let output: serde_json::Value = serde_json::from_str(&result.unwrap()).unwrap();
        assert!(output["providers"].is_array());
    }

    #[test]
    fn test_execute_policy_show() {
        let opts = PolicyOpts {
            show: true,
            set_profile: None,
        };
        let result = execute(SystemSubcommand::Policy(opts));
        assert!(result.is_ok());
    }

    #[test]
    fn test_execute_policy_set_profile() {
        let opts = PolicyOpts {
            show: false,
            set_profile: Some("strict".into()),
        };
        let result = execute(SystemSubcommand::Policy(opts));
        assert!(result.is_ok());
    }

    #[test]
    fn test_execute_config_no_action() {
        let opts = ConfigOpts {
            show: false,
            get: None,
            set: None,
        };
        let result = execute(SystemSubcommand::Config(opts));
        assert!(result.is_err());
    }
}
