//! MCP client crate for Model Context Protocol integration.
//!
//! Owns: MCP config loading, process lifecycle, discovery, dispatch, schema translation.
//! Must NOT own: provider family logic, session storage.

use thiserror::Error;

pub mod config;
pub mod discovery;
pub mod dispatch;
pub mod lifecycle;
pub mod mcp_integration_tests;
pub mod privilege;
pub mod prompt_template;
pub mod resource_template;
pub mod sampling;
pub mod schema;
pub mod server;
pub mod stdio_transport;
pub mod transport;

pub use config::{McpConfig, McpServerConfig, StdioServerConfig};
pub use discovery::ServerDiscovery;
pub use dispatch::{McpDispatcher, McpRequest, McpResponse};
pub use lifecycle::{ProcessLifecycle, ProcessState};
pub use privilege::{
    ElevationRequest, ElevationStatus, EscalationAuditEntry, EscalationError, EscalationHandler,
    EscalationRequest, PrivilegeLevel, PrivilegedToolCall,
};
pub use prompt_template::{PromptError, PromptRenderer, PromptTemplate, TemplateArgument};
pub use resource_template::{ResourceError, ResourceTemplate, ResourceUri, TemplateContext};
pub use sampling::{
    SamplingContent, SamplingError, SamplingHandler, SamplingMessage, SamplingParams,
    SamplingQueueManager, SamplingRequest, SamplingResponse, SamplingUsage,
};
pub use schema::SchemaTranslator;
pub use server::{
    McpResource, McpServer, ResourceAnnotations, ResourceChangeEvent, ResourceChangeType,
    ResourceSubscription, ServerCapabilities, SubscriptionManager,
};
pub use stdio_transport::{
    JsonRpcError, JsonRpcRequest, JsonRpcResponse, StdioServerTransport,
    StdioServerTransportConfig, TransportError, TransportState,
};
pub use transport::{spawn_server, Transport};

/// Errors that can occur in MCP operations.
#[derive(Error, Debug)]
pub enum McpError {
    #[error("Config parse error: {0}")]
    ConfigParse(String),

    #[error("Process start failed: {0}")]
    ProcessStart(String),

    #[error("Process exited: {0}")]
    ProcessExit(String),

    #[error("Discovery failed: {0}")]
    Discovery(String),

    #[error("Dispatch error: {0}")]
    Dispatch(String),

    #[error("Schema translation error: {0}")]
    SchemaTranslation(String),
}

/// Result type for MCP operations.
pub type Result<T> = std::result::Result<T, McpError>;

/// Alias for the JSON-RPC request/response format used by MCP.
pub type JsonRpc = serde_json::Value;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mcp_error_display() {
        let err = McpError::ConfigParse("invalid json".into());
        assert!(err.to_string().contains("Config parse error"));
    }

    #[test]
    fn test_mcp_result_is_ok() {
        let result: Result<i32> = Ok(42);
        assert!(result.is_ok());
    }

    #[test]
    fn test_mcp_result_is_err() {
        let result: Result<i32> = Err(McpError::ProcessStart("crashed".into()));
        assert!(result.is_err());
    }
}
