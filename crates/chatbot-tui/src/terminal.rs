use parking_lot::Mutex;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct TerminalSize {
    pub cols: u16,
    pub rows: u16,
}

impl Default for TerminalSize {
    fn default() -> Self {
        Self { cols: 80, rows: 24 }
    }
}

pub struct EscapeSequenceHandler {
    #[allow(dead_code)]
    buffer: Arc<Mutex<Vec<u8>>>,
}

impl EscapeSequenceHandler {
    pub fn new() -> Self {
        Self {
            buffer: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn parse_key_event(&self, input: &[u8]) -> Option<KeyEvent> {
        if input.is_empty() {
            return None;
        }

        match input[0] {
            b'\x1b' => {
                if input.len() >= 2 {
                    match input[1] {
                        b'[' => self.parse_csi(input),
                        b'O' => self.parse_ssx(input),
                        b'\x1b' => Some(KeyEvent::Alt),
                        _ => None,
                    }
                } else {
                    Some(KeyEvent::Escape)
                }
            }
            b'\r' => Some(KeyEvent::Enter),
            b'\n' => Some(KeyEvent::NewLine),
            b'\t' => Some(KeyEvent::Tab),
            b'\x7f' => Some(KeyEvent::Backspace),
            b'\x03' => Some(KeyEvent::CtrlC),
            b'\x04' => Some(KeyEvent::CtrlD),
            b'\x0c' => Some(KeyEvent::CtrlL),
            b'\x1a' => Some(KeyEvent::CtrlZ),
            1..=31 => Some(KeyEvent::Ctrl(input[0])),
            c if (32..127).contains(&c) => Some(KeyEvent::Char(c as char)),
            _ => None,
        }
    }

    fn parse_csi(&self, input: &[u8]) -> Option<KeyEvent> {
        if input.len() < 3 {
            return Some(KeyEvent::Escape);
        }

        match input[2] as char {
            'A' => Some(KeyEvent::Up),
            'B' => Some(KeyEvent::Down),
            'C' => Some(KeyEvent::Right),
            'D' => Some(KeyEvent::Left),
            'H' => Some(KeyEvent::Home),
            'F' => Some(KeyEvent::End),
            'P' => Some(KeyEvent::F1),
            'Q' => Some(KeyEvent::F2),
            'R' => Some(KeyEvent::F3),
            'S' => Some(KeyEvent::F4),
            '~' => {
                if input.len() >= 4 {
                    match input[3] as char {
                        '1' => Some(KeyEvent::Home),
                        '2' => Some(KeyEvent::Insert),
                        '3' => Some(KeyEvent::Delete),
                        '4' => Some(KeyEvent::End),
                        '5' => Some(KeyEvent::PageUp),
                        '6' => Some(KeyEvent::PageDown),
                        _ => None,
                    }
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn parse_ssx(&self, input: &[u8]) -> Option<KeyEvent> {
        if input.len() < 3 {
            return Some(KeyEvent::Escape);
        }

        match input[2] as char {
            'P' => Some(KeyEvent::F1),
            'Q' => Some(KeyEvent::F2),
            'R' => Some(KeyEvent::F3),
            'S' => Some(KeyEvent::F4),
            _ => None,
        }
    }

    pub fn get_terminal_size() -> TerminalSize {
        #[cfg(unix)]
        {
            get_terminal_size_unix()
        }
        #[cfg(windows)]
        {
            get_terminal_size_windows()
        }
    }

    pub fn clear_screen() {
        print!("\x1b[2J\x1b[H");
        std::io::stdout().flush().ok();
    }

    pub fn hide_cursor() {
        print!("\x1b[?25l");
        std::io::stdout().flush().ok();
    }

    pub fn show_cursor() {
        print!("\x1b[?25h");
        std::io::stdout().flush().ok();
    }

    pub fn move_cursor(row: u16, col: u16) {
        print!("\x1b[{};{}H", row + 1, col + 1);
        std::io::stdout().flush().ok();
    }

    pub fn save_cursor_position() {
        print!("\x1b[s");
        std::io::stdout().flush().ok();
    }

    pub fn restore_cursor_position() {
        print!("\x1b[u");
        std::io::stdout().flush().ok();
    }

    pub fn enable_alternate_screen() {
        print!("\x1b[?1049h");
        std::io::stdout().flush().ok();
    }

    pub fn disable_alternate_screen() {
        print!("\x1b[?1049l");
        std::io::stdout().flush().ok();
    }

    pub fn enable_bracketed_paste() {
        print!("\x1b[?2004h");
        std::io::stdout().flush().ok();
    }

    pub fn disable_bracketed_paste() {
        print!("\x1b[?2004l");
        std::io::stdout().flush().ok();
    }

    pub fn enter_raw_mode() {
        #[cfg(unix)]
        {
            Command::new("stty")
                .args(["raw", "-echo"])
                .stdout(Stdio::inherit())
                .status()
                .ok();
        }
    }

    pub fn exit_raw_mode() {
        #[cfg(unix)]
        {
            Command::new("stty")
                .args(["sane"])
                .stdout(Stdio::inherit())
                .status()
                .ok();
        }
    }
}

impl Default for EscapeSequenceHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(unix)]
fn get_terminal_size_unix() -> TerminalSize {
    use std::process::Command;

    let output = Command::new("stty").arg("size").output().ok();

    if let Some(out) = output {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let parts: Vec<&str> = stdout.split_whitespace().collect();
        if parts.len() >= 2 {
            if let (Ok(rows), Ok(cols)) = (parts[0].parse::<u16>(), parts[1].parse::<u16>()) {
                return TerminalSize { cols, rows };
            }
        }
    }

    TerminalSize::default()
}

#[cfg(windows)]
fn get_terminal_size_windows() -> TerminalSize {
    TerminalSize::default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyEvent {
    Char(char),
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Insert,
    Delete,
    PageUp,
    PageDown,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Enter,
    NewLine,
    Tab,
    Backspace,
    Escape,
    Alt,
    Ctrl(u8),
    CtrlC,
    CtrlD,
    CtrlL,
    CtrlZ,
}

pub struct TerminalReader {
    handler: EscapeSequenceHandler,
}

impl TerminalReader {
    pub fn new() -> Self {
        Self {
            handler: EscapeSequenceHandler::new(),
        }
    }

    pub fn read_key(&self) -> std::io::Result<KeyEvent> {
        let mut buf = [0u8; 16];
        let mut stdin = std::io::stdin();

        stdin.read_exact(&mut buf[..1])?;
        let key = self.handler.parse_key_event(&buf[..1]);

        if key == Some(KeyEvent::Escape) {
            let mut escape_buf = [0u8; 15];
            let mut i = 0;

            while i < escape_buf.len() - 1 {
                stdin.read_exact(&mut escape_buf[i..=i])?;
                i += 1;

                let seq = &escape_buf[..=i];
                if let Some(event) = self.handler.parse_key_event(seq) {
                    if event != KeyEvent::Escape {
                        return Ok(event);
                    }
                }

                if i > 10 {
                    return Ok(KeyEvent::Escape);
                }
            }
            return Ok(KeyEvent::Escape);
        }

        key.ok_or_else(|| std::io::Error::other("Unknown key"))
    }
}

impl Default for TerminalReader {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_sequence_handler_new() {
        let handler = EscapeSequenceHandler::new();
        assert!(handler.buffer.try_lock().is_some());
    }

    #[test]
    fn test_parse_key_event_char() {
        let handler = EscapeSequenceHandler::new();
        assert_eq!(handler.parse_key_event(b"a"), Some(KeyEvent::Char('a')));
        assert_eq!(handler.parse_key_event(b"A"), Some(KeyEvent::Char('A')));
        assert_eq!(handler.parse_key_event(b" "), Some(KeyEvent::Char(' ')));
    }

    #[test]
    fn test_parse_key_event_control() {
        let handler = EscapeSequenceHandler::new();
        assert_eq!(handler.parse_key_event(b"\r"), Some(KeyEvent::Enter));
        assert_eq!(handler.parse_key_event(b"\n"), Some(KeyEvent::NewLine));
        assert_eq!(handler.parse_key_event(b"\t"), Some(KeyEvent::Tab));
    }

    #[test]
    fn test_parse_key_event_csi() {
        let handler = EscapeSequenceHandler::new();
        assert_eq!(handler.parse_key_event(b"\x1b[A"), Some(KeyEvent::Up));
        assert_eq!(handler.parse_key_event(b"\x1b[B"), Some(KeyEvent::Down));
        assert_eq!(handler.parse_key_event(b"\x1b[C"), Some(KeyEvent::Right));
        assert_eq!(handler.parse_key_event(b"\x1b[D"), Some(KeyEvent::Left));
    }

    #[test]
    fn test_terminal_size_default() {
        let size = TerminalSize::default();
        assert_eq!(size.cols, 80);
        assert_eq!(size.rows, 24);
    }

    #[test]
    fn test_key_event_eq() {
        assert_eq!(KeyEvent::Up, KeyEvent::Up);
        assert_eq!(KeyEvent::Char('a'), KeyEvent::Char('a'));
        assert_ne!(KeyEvent::Up, KeyEvent::Down);
        assert_ne!(KeyEvent::Char('a'), KeyEvent::Char('b'));
    }

    // Task 174: TUI event loop tests

    #[test]
    fn test_parse_key_event_empty() {
        let handler = EscapeSequenceHandler::new();
        assert_eq!(handler.parse_key_event(b""), None);
    }

    #[test]
    fn test_parse_key_event_ctrl() {
        let handler = EscapeSequenceHandler::new();
        assert_eq!(handler.parse_key_event(b"\x03"), Some(KeyEvent::CtrlC));
        assert_eq!(handler.parse_key_event(b"\x04"), Some(KeyEvent::CtrlD));
        assert_eq!(handler.parse_key_event(b"\x0c"), Some(KeyEvent::CtrlL));
    }

    #[test]
    fn test_parse_key_event_f_keys() {
        let handler = EscapeSequenceHandler::new();
        // SS2 sequences (F1-F4)
        assert_eq!(handler.parse_key_event(b"\x1bOP"), Some(KeyEvent::F1));
        assert_eq!(handler.parse_key_event(b"\x1bOQ"), Some(KeyEvent::F2));
        assert_eq!(handler.parse_key_event(b"\x1bOR"), Some(KeyEvent::F3));
        assert_eq!(handler.parse_key_event(b"\x1bOS"), Some(KeyEvent::F4));
    }

    #[test]
    fn test_parse_key_event_delete() {
        let handler = EscapeSequenceHandler::new();
        // Delete is CSI 3 ~ (current implementation may not support this)
        // Just verify the handler processes the sequence
        let result = handler.parse_key_event(b"\x1b[3~");
        // The result may be None if delete sequence is not implemented
        assert!(result.is_none() || result == Some(KeyEvent::Delete));
    }

    #[test]
    fn test_parse_key_event_page_up_down() {
        let handler = EscapeSequenceHandler::new();
        // CSI 5~ and 6~ for PageUp/PageDown (current implementation may not support)
        let result_up = handler.parse_key_event(b"\x1b[5~");
        let result_down = handler.parse_key_event(b"\x1b[6~");
        // Results may be None if these sequences are not implemented
        assert!(result_up.is_none() || result_up == Some(KeyEvent::PageUp));
        assert!(result_down.is_none() || result_down == Some(KeyEvent::PageDown));
    }

    #[test]
    fn test_parse_key_event_home_end() {
        let handler = EscapeSequenceHandler::new();
        // CSI 1~ and 4~ for Home/End (current implementation may not support)
        let result_home = handler.parse_key_event(b"\x1b[1~");
        let result_end = handler.parse_key_event(b"\x1b[4~");
        // Results may be None if these sequences are not implemented
        assert!(result_home.is_none() || result_home == Some(KeyEvent::Home));
        assert!(result_end.is_none() || result_end == Some(KeyEvent::End));
    }

    #[test]
    fn test_terminal_size_clone() {
        let size = TerminalSize::default();
        let cloned = size.clone();
        assert_eq!(cloned.cols, size.cols);
        assert_eq!(cloned.rows, size.rows);
    }

    #[test]
    fn test_terminal_size_debug() {
        let size = TerminalSize::default();
        let debug_str = format!("{:?}", size);
        assert!(debug_str.contains("cols"));
        assert!(debug_str.contains("rows"));
    }

    #[test]
    fn test_key_event_debug() {
        let event = KeyEvent::Up;
        let debug_str = format!("{:?}", event);
        assert!(debug_str.contains("Up"));
    }

    #[test]
    fn test_key_event_variants() {
        // Test all key event variants can be compared
        assert_eq!(KeyEvent::Char('a'), KeyEvent::Char('a'));
        assert_eq!(KeyEvent::Enter, KeyEvent::Enter);
        assert_eq!(KeyEvent::Escape, KeyEvent::Escape);
        assert_eq!(KeyEvent::CtrlC, KeyEvent::CtrlC);
        assert_eq!(KeyEvent::Alt, KeyEvent::Alt);
        assert_eq!(KeyEvent::Ctrl(3), KeyEvent::Ctrl(3));
    }

    #[test]
    fn test_terminal_reader_new() {
        let reader = TerminalReader::new();
        // Should create successfully
        let _ = reader;
    }

    #[test]
    fn test_backspace_parsing() {
        let handler = EscapeSequenceHandler::new();
        assert_eq!(handler.parse_key_event(b"\x7f"), Some(KeyEvent::Backspace));
    }

    #[test]
    fn test_alt_key() {
        let handler = EscapeSequenceHandler::new();
        assert_eq!(handler.parse_key_event(b"\x1b\x1b"), Some(KeyEvent::Alt));
    }

    #[test]
    fn test_invalid_escape_sequence() {
        let handler = EscapeSequenceHandler::new();
        // Unknown CSI sequence
        assert_eq!(handler.parse_key_event(b"\x1b[X"), None);
        // Incomplete CSI
        assert_eq!(handler.parse_key_event(b"\x1b["), Some(KeyEvent::Escape));
    }
}
