//! Web/websocket integration crate for chatbot.
//!
//! Owns: web socket management, web event types.
//! Must NOT own: provider transport, session storage.

pub mod error;
pub mod web;

pub use error::{Error, Result};
pub use web::{
    SessionFork, SessionForkManager, WebEvent, WebEventType, WebSocketManager, WebUIManager,
};
