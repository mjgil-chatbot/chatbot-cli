//! Interactive terminal emulation for PTY-based tool execution.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Terminal size.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct TerminalSize {
    /// Number of rows.
    pub rows: u16,
    /// Number of columns.
    pub cols: u16,
}

impl Default for TerminalSize {
    fn default() -> Self {
        Self { rows: 24, cols: 80 }
    }
}

/// ANSI escape code handling.
#[derive(Debug, Clone)]
pub struct AnsiCode {
    /// Code type.
    pub code_type: AnsiCodeType,
    /// Parameters.
    pub params: Vec<u8>,
}

#[derive(Debug, Clone, Copy)]
pub enum AnsiCodeType {
    /// Cursor movement.
    CursorMove,
    /// Erase display/line.
    Erase,
    /// Set graphics mode (colors).
    GraphicsMode,
    /// Set screen mode.
    ScreenMode,
    /// Keyboard escape sequences.
    Keyboard,
    /// Unknown.
    Unknown,
}

/// Terminal event types.
#[derive(Debug, Clone)]
pub enum TerminalEvent {
    /// Output data.
    Output(Vec<u8>),
    /// Resize event.
    Resize(TerminalSize),
    /// Input event.
    Input(Vec<u8>),
    /// Error event.
    Error(String),
    /// Exit event with code.
    Exit(i32),
}

/// Interactive terminal state.
#[derive(Debug, Clone)]
pub struct InteractiveTerminal {
    /// Terminal ID.
    pub id: String,
    /// Working directory.
    pub cwd: PathBuf,
    /// Environment variables.
    pub env: HashMap<String, String>,
    /// Terminal size.
    pub size: TerminalSize,
    /// Whether the terminal is running.
    pub is_running: bool,
    /// Command being executed.
    pub command: Option<String>,
    /// PID of the child process (if applicable).
    pub pid: Option<u32>,
}

impl InteractiveTerminal {
    /// Create a new interactive terminal.
    pub fn new(id: String) -> Self {
        Self {
            id,
            cwd: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            env: std::env::vars().collect(),
            size: TerminalSize::default(),
            is_running: false,
            command: None,
            pid: None,
        }
    }

    /// Set the working directory.
    pub fn with_cwd(mut self, cwd: PathBuf) -> Self {
        self.cwd = cwd;
        self
    }

    /// Set environment variables.
    pub fn with_env(mut self, env: HashMap<String, String>) -> Self {
        self.env = env;
        self
    }

    /// Set terminal size.
    pub fn with_size(mut self, rows: u16, cols: u16) -> Self {
        self.size = TerminalSize { rows, cols };
        self
    }

    /// Set the command to execute.
    pub fn with_command(mut self, command: impl Into<String>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Start the terminal (marks as running).
    pub fn start(&mut self, pid: u32) {
        self.pid = Some(pid);
        self.is_running = true;
    }

    /// Stop the terminal.
    pub fn stop(&mut self) {
        self.is_running = false;
        self.pid = None;
    }

    /// Resize the terminal.
    pub fn resize(&mut self, rows: u16, cols: u16) {
        self.size = TerminalSize { rows, cols };
    }

    /// Check if the terminal is active.
    pub fn is_active(&self) -> bool {
        self.is_running
    }
}

/// Terminal input handler for forwarding user input.
#[derive(Debug, Clone)]
pub struct TerminalInputHandler {
    /// Input buffer.
    buffer: Vec<u8>,
    /// Echo enabled.
    echo: bool,
}

impl TerminalInputHandler {
    /// Create a new input handler.
    pub fn new() -> Self {
        Self {
            buffer: Vec::new(),
            echo: true,
        }
    }

    /// Enable/disable echo.
    pub fn set_echo(&mut self, enabled: bool) {
        self.echo = enabled;
    }

    /// Add input bytes.
    pub fn write(&mut self, data: &[u8]) {
        self.buffer.extend_from_slice(data);
    }

    /// Read and clear buffered input.
    pub fn read(&mut self) -> Vec<u8> {
        let data = self.buffer.clone();
        self.buffer.clear();
        data
    }

    /// Process ANSI escape sequences from input.
    pub fn process_escape_sequence(&self, data: &[u8]) -> Option<AnsiCode> {
        if data.len() < 2 || data[0] != 0x1b {
            return None;
        }

        // CSI sequence: ESC [
        if data.len() >= 3 && data[1] == b'[' {
            let params_start = 2;
            let params = Vec::new();

            for &byte in &data[params_start..] {
                if byte.is_ascii_digit() || byte == b':' || byte == b';' {
                    continue;
                }
                if let Some(c) = char::from_u32(byte as u32) {
                    let code_type = match c {
                        'A' => AnsiCodeType::CursorMove,   // Cursor up
                        'B' => AnsiCodeType::CursorMove,   // Cursor down
                        'C' => AnsiCodeType::CursorMove,   // Cursor forward
                        'D' => AnsiCodeType::CursorMove,   // Cursor back
                        'H' => AnsiCodeType::CursorMove,   // Cursor position
                        'J' => AnsiCodeType::Erase,        // Erase in display
                        'K' => AnsiCodeType::Erase,        // Erase in line
                        'm' => AnsiCodeType::GraphicsMode, // SGR
                        _ => AnsiCodeType::Unknown,
                    };
                    return Some(AnsiCode { code_type, params });
                }
            }
        }

        None
    }

    /// Check if input is ready.
    pub fn has_input(&self) -> bool {
        !self.buffer.is_empty()
    }

    /// Clear the buffer.
    pub fn clear(&mut self) {
        self.buffer.clear();
    }
}

impl Default for TerminalInputHandler {
    fn default() -> Self {
        Self::new()
    }
}

/// PTY allocator for terminal emulation.
#[derive(Debug, Clone)]
pub struct PtyAllocator {
    /// Allocated PTYs.
    allocated: HashMap<String, PtyInstance>,
}

/// A PTY instance.
#[derive(Debug, Clone)]
pub struct PtyInstance {
    /// PTY ID.
    pub id: String,
    /// Master file descriptor (placeholder - would be actual fd in real impl).
    pub master_fd: Option<i32>,
    /// Slave file descriptor (placeholder - would be actual fd in real impl).
    pub slave_fd: Option<i32>,
    /// PTY path (e.g., /dev/pts/1).
    pub path: Option<PathBuf>,
}

impl PtyAllocator {
    /// Create a new PTY allocator.
    pub fn new() -> Self {
        Self {
            allocated: HashMap::new(),
        }
    }

    /// Allocate a new PTY pair.
    pub fn allocate(&mut self, id: String) -> PtyInstance {
        let instance = PtyInstance {
            id: id.clone(),
            master_fd: None,
            slave_fd: None,
            path: Some(PathBuf::from(format!("/dev/pts/{}", id))),
        };
        self.allocated.insert(id.clone(), instance.clone());
        instance
    }

    /// Release a PTY.
    pub fn release(&mut self, id: &str) -> Option<PtyInstance> {
        self.allocated.remove(id)
    }

    /// Get a PTY by ID.
    pub fn get(&self, id: &str) -> Option<&PtyInstance> {
        self.allocated.get(id)
    }

    /// List all allocated PTYs.
    pub fn list(&self) -> Vec<&PtyInstance> {
        self.allocated.values().collect()
    }
}

impl Default for PtyAllocator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_terminal_size_default() {
        let size = TerminalSize::default();
        assert_eq!(size.rows, 24);
        assert_eq!(size.cols, 80);
    }

    #[test]
    fn test_interactive_terminal_new() {
        let term = InteractiveTerminal::new("term-1".to_string());
        assert_eq!(term.id, "term-1");
        assert!(!term.is_running);
    }

    #[test]
    fn test_interactive_terminal_start_stop() {
        let mut term = InteractiveTerminal::new("term-1".to_string());
        assert!(!term.is_active());

        term.start(12345);
        assert!(term.is_active());
        assert_eq!(term.pid, Some(12345));

        term.stop();
        assert!(!term.is_active());
        assert_eq!(term.pid, None);
    }

    #[test]
    fn test_interactive_terminal_resize() {
        let mut term = InteractiveTerminal::new("term-1".to_string());
        term.resize(40, 120);
        assert_eq!(term.size.rows, 40);
        assert_eq!(term.size.cols, 120);
    }

    #[test]
    fn test_interactive_terminal_builder() {
        let term = InteractiveTerminal::new("term-1".to_string())
            .with_cwd(PathBuf::from("/tmp"))
            .with_size(30, 100)
            .with_command("bash");

        assert_eq!(term.id, "term-1");
        assert!(term.cwd.ends_with("tmp"));
        assert_eq!(term.size.rows, 30);
        assert_eq!(term.command, Some("bash".to_string()));
    }

    #[test]
    fn test_terminal_input_handler_new() {
        let handler = TerminalInputHandler::new();
        assert!(!handler.has_input());
        assert!(handler.echo);
    }

    #[test]
    fn test_terminal_input_handler_write_read() {
        let mut handler = TerminalInputHandler::new();
        handler.write(b"hello");

        assert!(handler.has_input());

        let data = handler.read();
        assert_eq!(data, b"hello");
        assert!(!handler.has_input());
    }

    #[test]
    fn test_terminal_input_handler_echo() {
        let mut handler = TerminalInputHandler::new();
        handler.set_echo(false);
        assert!(!handler.echo);

        handler.set_echo(true);
        assert!(handler.echo);
    }

    #[test]
    fn test_terminal_input_handler_clear() {
        let mut handler = TerminalInputHandler::new();
        handler.write(b"test");
        handler.clear();
        assert!(!handler.has_input());
    }

    #[test]
    fn test_pty_allocator_new() {
        let allocator = PtyAllocator::new();
        assert!(allocator.list().is_empty());
    }

    #[test]
    fn test_pty_allocator_allocate() {
        let mut allocator = PtyAllocator::new();
        let pty = allocator.allocate("pty-1".to_string());

        assert_eq!(pty.id, "pty-1");
        assert!(allocator.get("pty-1").is_some());
    }

    #[test]
    fn test_pty_allocator_release() {
        let mut allocator = PtyAllocator::new();
        allocator.allocate("pty-1".to_string());

        let released = allocator.release("pty-1");
        assert!(released.is_some());
        assert!(allocator.get("pty-1").is_none());
    }

    #[test]
    fn test_pty_allocator_list() {
        let mut allocator = PtyAllocator::new();
        allocator.allocate("pty-1".to_string());
        allocator.allocate("pty-2".to_string());

        let list = allocator.list();
        assert_eq!(list.len(), 2);
    }
}
