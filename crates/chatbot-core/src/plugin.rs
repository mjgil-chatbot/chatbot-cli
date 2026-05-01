//! Plugin architecture for chatbot-cli.
//!
//! Provides a formal plugin trait and registry for extending the chatbot
//! with custom tools, providers, and other components.
//!
//! This module is now split into submodules for better organization:
//! - error: PluginError and PluginResult types
//! - metadata: PluginMetadata struct
//! - lifecycle: PluginPhase enum and Plugin trait
//! - registry: PluginRegistry for managing plugins
//! - sandbox: Sandbox and related types for plugin isolation
//! - tool: ToolPlugin trait for plugins that provide tools
//! - provider: ProviderPlugin trait and ProviderInstance for plugins that provide model providers
//! - basic: BasicPlugin and BasicProviderInstance for simple plugin implementations

pub mod basic;
pub mod error;
pub mod lifecycle;
pub mod metadata;
pub mod provider;
pub mod registry;
pub mod sandbox;
pub mod tool;

// Re-export key types for convenience
pub use basic::{BasicPlugin, BasicProviderInstance};
pub use error::{PluginError, PluginResult};
pub use lifecycle::{Plugin, PluginPhase};
pub use metadata::PluginMetadata;
pub use provider::{ProviderCapabilities, ProviderConfig, ProviderInstance, ProviderPlugin};
pub use registry::PluginRegistry;
pub use sandbox::{verify_isolation, IsolationResult, Sandbox, SandboxConfig, SandboxUsage};
pub use tool::{ToolExecutionResult, ToolPlugin};
