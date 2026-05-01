//! Canonical `chatbot` binary crate.
//!
//! Owns: clap parsing, subcommand dispatch, shell completions, exit-code mapping.
//! Must NOT own: provider logic, persistence internals, policy internals.

pub mod acp;
pub mod agents;
pub mod app_dirs;
pub mod audit;
pub mod checkpoint;
pub mod ci_policy;
pub mod clean_room;
pub mod cli_entry;
pub mod config;
#[cfg(test)]
pub mod docs_tests;
pub mod doctor;
pub mod error;
#[allow(clippy::cmp_owned)]
pub mod eval;
pub mod exit_codes;
pub mod implement;
pub mod license_policy;
pub mod logging;
pub mod mcp;
mod mcp_tools;
pub mod permissions;
pub mod plan;
pub mod plugin;
pub mod policy;
pub mod profile_resolver;
pub mod provider_catalog;
pub mod release;
pub mod resume;
pub mod review;
#[allow(
    clippy::collapsible_str_replace,
    clippy::derivable_impls,
    clippy::field_reassign_with_default,
    clippy::no_effect_replace,
    clippy::useless_format
)]
pub mod review_output;
pub mod run;
mod run_context;
mod run_workflow;
#[cfg_attr(test, allow(clippy::field_reassign_with_default))]
pub mod security_integration;
pub mod session_cmd;
pub mod skills;
#[allow(clippy::collapsible_if, clippy::field_reassign_with_default)]
pub mod telemetry;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const NAME: &str = "chatbot-cli";
