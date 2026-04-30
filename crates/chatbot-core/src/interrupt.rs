use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum InterruptReason {
    UserCancel,
    Timeout,
    ResourceExceeded,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InterruptState {
    Idle,
    Pending,
    Handled,
}

pub struct InterruptHandler {
    interrupted: Arc<AtomicBool>,
    reason: std::sync::Mutex<Option<InterruptReason>>,
    state: std::sync::Mutex<InterruptState>,
}

impl InterruptHandler {
    pub fn new() -> Self {
        Self {
            interrupted: Arc::new(AtomicBool::new(false)),
            reason: std::sync::Mutex::new(None),
            state: std::sync::Mutex::new(InterruptState::Idle),
        }
    }

    pub fn request_interrupt(&self, reason: InterruptReason) {
        self.interrupted.store(true, Ordering::SeqCst);
        *self.reason.lock().unwrap() = Some(reason);
        *self.state.lock().unwrap() = InterruptState::Pending;
    }

    pub fn is_interrupted(&self) -> bool {
        self.interrupted.load(Ordering::SeqCst)
    }

    pub fn check(&self) -> Option<InterruptReason> {
        if self.interrupted.load(Ordering::SeqCst) {
            self.reason.lock().unwrap().clone()
        } else {
            None
        }
    }

    pub fn acknowledge(&self) {
        *self.state.lock().unwrap() = InterruptState::Handled;
    }

    pub fn reset(&self) {
        self.interrupted.store(false, Ordering::SeqCst);
        *self.reason.lock().unwrap() = None;
        *self.state.lock().unwrap() = InterruptState::Idle;
    }

    pub fn get_state(&self) -> InterruptState {
        *self.state.lock().unwrap()
    }
}

impl Default for InterruptHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_interrupt_handler_new() {
        let handler = InterruptHandler::new();
        assert!(!handler.is_interrupted());
        assert!(handler.check().is_none());
        assert_eq!(handler.get_state(), InterruptState::Idle);
    }

    #[test]
    fn test_request_interrupt() {
        let handler = InterruptHandler::new();
        handler.request_interrupt(InterruptReason::UserCancel);
        assert!(handler.is_interrupted());
        assert_eq!(handler.check(), Some(InterruptReason::UserCancel));
        assert_eq!(handler.get_state(), InterruptState::Pending);
    }

    #[test]
    fn test_acknowledge_interrupt() {
        let handler = InterruptHandler::new();
        handler.request_interrupt(InterruptReason::Timeout);
        handler.acknowledge();
        assert_eq!(handler.get_state(), InterruptState::Handled);
    }

    #[test]
    fn test_reset_interrupt() {
        let handler = InterruptHandler::new();
        handler.request_interrupt(InterruptReason::Error);
        handler.reset();
        assert!(!handler.is_interrupted());
        assert!(handler.check().is_none());
        assert_eq!(handler.get_state(), InterruptState::Idle);
    }

    #[test]
    fn test_interrupt_reason_serialization() {
        let reason = InterruptReason::UserCancel;
        let json = serde_json::to_string(&reason).unwrap();
        assert!(json.contains("UserCancel"));
    }
}
