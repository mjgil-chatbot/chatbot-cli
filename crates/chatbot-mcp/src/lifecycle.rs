//! MCP process lifecycle management.
//!
//! Handles starting, stopping, and monitoring MCP server processes.

use std::process::Stdio;
use tokio::process::{Child, Command};
use tracing::{info, warn};

use crate::{McpError, Result};

/// Represents the state of an MCP server process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessState {
    /// Process has not been started yet.
    NotStarted,
    /// Process is currently running.
    Running,
    /// Process has exited.
    Exited,
    /// Process failed to start.
    Failed,
}

/// Manages the lifecycle of an MCP server process.
pub struct ProcessLifecycle {
    /// Name of the server this lifecycle manages.
    name: String,
    /// Current state of the process.
    state: ProcessState,
    /// Child process handle.
    child: Option<Child>,
}

impl ProcessLifecycle {
    /// Create a new process lifecycle manager.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            state: ProcessState::NotStarted,
            child: None,
        }
    }

    /// Get the current process state.
    pub fn state(&self) -> ProcessState {
        self.state
    }

    /// Start the MCP server process.
    pub async fn start(
        &mut self,
        command: &str,
        args: &[String],
        env: &[(&str, &str)],
    ) -> Result<()> {
        if self.state == ProcessState::Running {
            return Err(McpError::ProcessStart("already running".into()));
        }

        info!(
            "Starting MCP server '{}' with command: {} {:?}",
            self.name, command, args
        );

        let mut cmd = Command::new(command);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        for (k, v) in env {
            cmd.env(k, v);
        }

        let child = cmd
            .spawn()
            .map_err(|e| McpError::ProcessStart(e.to_string()))?;

        self.child = Some(child);
        self.state = ProcessState::Running;

        Ok(())
    }

    /// Stop the MCP server process.
    pub async fn stop(&mut self) -> Result<()> {
        if let Some(mut child) = self.child.take() {
            info!("Stopping MCP server '{}'", self.name);
            child
                .kill()
                .await
                .map_err(|e| McpError::ProcessExit(e.to_string()))?;
        }
        self.state = ProcessState::Exited;
        Ok(())
    }

    /// Check if the process is still running.
    pub async fn is_alive(&mut self) -> bool {
        if let Some(ref mut child) = self.child {
            match child.try_wait() {
                Ok(Some(_)) => {
                    self.state = ProcessState::Exited;
                    false
                }
                Ok(None) => {
                    self.state = ProcessState::Running;
                    true
                }
                Err(e) => {
                    warn!("Error checking process state: {}", e);
                    self.state = ProcessState::Failed;
                    false
                }
            }
        } else {
            false
        }
    }
}

impl Drop for ProcessLifecycle {
    fn drop(&mut self) {
        if self.state == ProcessState::Running {
            warn!("ProcessLifecycle for '{}' dropped while running", self.name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_lifecycle() {
        let lifecycle = ProcessLifecycle::new("test-server");
        assert_eq!(lifecycle.state(), ProcessState::NotStarted);
    }

    #[test]
    fn test_lifecycle_name() {
        let lifecycle = ProcessLifecycle::new("my-server");
        // State should be NotStarted for new lifecycle
        assert_eq!(lifecycle.state(), ProcessState::NotStarted);
    }
}
