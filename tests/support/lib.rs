//! Shared test utilities for the chatbot workspace.
//!
//! This crate provides common test fixtures including:
//! - Temp directory creation and cleanup
//! - Mock providers
//! - Mock MCP servers
//! - Transcript fixtures

pub mod mock_provider;
pub mod temp_dir;
pub mod transcript_fixtures;

pub use mock_provider::MockProvider;
pub use temp_dir::TempWorkspace;
