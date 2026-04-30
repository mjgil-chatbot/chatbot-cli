//! Protocol types crate for chatbot.
//!
//! Owns: MCP CLI bindings, MCP client, MCP types, protocol schemas, SDK types.
//! Must NOT own: transport execution, session storage.

pub mod acp_server;
pub mod error;
pub mod mcp_cli;
#[allow(dead_code, clippy::manual_strip)]
pub mod mcp_client;
pub mod mcp_types;
pub mod protocol_schemas;
pub mod sdk;
pub mod wire_sdk;
pub mod wire_transport;

pub use acp_server::{AcpError, AcpRequest, AcpResponse, AcpServer};
pub use error::{Error, Result};
pub use mcp_cli::{
    McpAddOptions, McpAuthConfig, McpConfigManager, McpServerInfo, ServerEntry, TransportConfig,
};
pub use mcp_client::{
    ApprovalMode, McpClient, McpClientManager, McpServerConfig, McpTransport, McpTransportType,
};
pub use mcp_types::*;
pub use protocol_schemas::{
    ApprovalDecision, ApprovalLifecycleEvent, ApprovalRequest, ApprovalResponse, CancelRequest,
    CancelResponse, CompletionEvent, JsonRpcRequest, JsonRpcResponse, PromptSendRequest,
    PromptSendResponse, ReasoningDeltaEvent, SessionCreateRequest, SessionCreateResponse,
    SessionResumeRequest, SessionResumeResponse, StreamEvent, StreamEventType, ToolCallEvent,
    UsageInfo, WireError,
};
pub use wire_sdk::{SdkConfig, WireSdk, WireSession};
pub use wire_transport::WireTransport;
