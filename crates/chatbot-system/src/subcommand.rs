//! System subcommand definitions.
//!
//! Defines the subcommands available under `chatbot system`.

use serde::{Deserialize, Serialize};

use crate::{Result, SystemError};

/// System command type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SystemCommand {
    Status,
    Config,
    Session,
    Provider,
    Policy,
}

/// System subcommands.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SystemSubcommand {
    /// Show system status.
    Status(StatusOpts),
    /// Manage configuration.
    Config(ConfigOpts),
    /// Manage sessions.
    Session(SessionOpts),
    /// Manage providers.
    Provider(ProviderOpts),
    /// Manage policy.
    Policy(PolicyOpts),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusOpts {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigOpts {
    pub show: bool,
    pub get: Option<String>,
    pub set: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionOpts {
    pub list: bool,
    pub show: Option<String>,
    pub delete: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderOpts {
    pub list: bool,
    pub show: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyOpts {
    pub show: bool,
    pub set_profile: Option<String>,
}

impl SystemSubcommand {
    /// Parse a system subcommand from strings.
    pub fn parse(args: &[&str]) -> Result<Self> {
        let args = args.join(" ").trim().to_lowercase();

        if args.is_empty() || args == "status" {
            return Ok(SystemSubcommand::Status(StatusOpts {}));
        }

        if args.starts_with("config") {
            let rest = args.strip_prefix("config").unwrap_or("").trim();
            let mut opts = ConfigOpts {
                show: false,
                get: None,
                set: None,
            };
            if rest.is_empty() || rest == "--show" {
                opts.show = true;
            } else if rest.starts_with("get ") {
                opts.get = Some(rest.strip_prefix("get ").unwrap_or("").to_string());
            } else if rest.starts_with("set ") {
                let kv = rest.strip_prefix("set ").unwrap_or("");
                let parts: Vec<&str> = kv.splitn(2, ' ').collect();
                if parts.len() == 2 {
                    opts.set = Some((parts[0].to_string(), parts[1].to_string()));
                }
            }
            return Ok(SystemSubcommand::Config(opts));
        }

        if args.starts_with("session") {
            let rest = args.strip_prefix("session").unwrap_or("").trim();
            let opts = SessionOpts {
                list: rest.is_empty() || rest == "--list",
                show: None,
                delete: None,
            };
            return Ok(SystemSubcommand::Session(opts));
        }

        if args.starts_with("provider") || args.starts_with("providers") {
            let opts = ProviderOpts {
                list: true,
                show: None,
            };
            return Ok(SystemSubcommand::Provider(opts));
        }

        if args.starts_with("policy") {
            let opts = PolicyOpts {
                show: true,
                set_profile: None,
            };
            return Ok(SystemSubcommand::Policy(opts));
        }

        Err(SystemError::Parse(format!("unknown subcommand: {}", args)))
    }

    /// Get the command name.
    pub fn name(&self) -> &'static str {
        match self {
            SystemSubcommand::Status(_) => "status",
            SystemSubcommand::Config(_) => "config",
            SystemSubcommand::Session(_) => "session",
            SystemSubcommand::Provider(_) => "provider",
            SystemSubcommand::Policy(_) => "policy",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_status() {
        let result = SystemSubcommand::parse(&["status"]);
        assert!(result.is_ok());
        assert!(matches!(result.unwrap(), SystemSubcommand::Status(_)));
    }

    #[test]
    fn test_parse_config_show() {
        let result = SystemSubcommand::parse(&["config", "--show"]);
        assert!(result.is_ok());
        if let SystemSubcommand::Config(opts) = result.unwrap() {
            assert!(opts.show);
        }
    }

    #[test]
    fn test_parse_config_get() {
        let result = SystemSubcommand::parse(&["config", "get", "api_key"]);
        assert!(result.is_ok());
        if let SystemSubcommand::Config(opts) = result.unwrap() {
            assert_eq!(opts.get, Some("api_key".to_string()));
        }
    }

    #[test]
    fn test_parse_config_set() {
        let result = SystemSubcommand::parse(&["config", "set", "model", "gpt-4"]);
        assert!(result.is_ok());
        if let SystemSubcommand::Config(opts) = result.unwrap() {
            assert_eq!(opts.set, Some(("model".to_string(), "gpt-4".to_string())));
        }
    }

    #[test]
    fn test_parse_session() {
        let result = SystemSubcommand::parse(&["session", "--list"]);
        assert!(result.is_ok());
        assert!(matches!(result.unwrap(), SystemSubcommand::Session(_)));
    }

    #[test]
    fn test_parse_provider() {
        let result = SystemSubcommand::parse(&["provider", "--list"]);
        assert!(result.is_ok());
        assert!(matches!(result.unwrap(), SystemSubcommand::Provider(_)));
    }

    #[test]
    fn test_parse_unknown() {
        let result = SystemSubcommand::parse(&["unknown_command"]);
        assert!(result.is_err());
    }

    #[test]
    fn test_subcommand_name() {
        let cmd = SystemSubcommand::parse(&["status"]).unwrap();
        assert_eq!(cmd.name(), "status");
    }
}
