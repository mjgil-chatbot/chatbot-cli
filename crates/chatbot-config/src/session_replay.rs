//! Session replay system for debugging and testing.
//!
//! Provides replay command configuration, timing simulation,
//! and variable substitution for session playback.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// Replay command configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayCommand {
    /// Session ID to replay.
    pub session_id: String,
    /// Path to transcript file (if not using session store).
    pub transcript_path: Option<PathBuf>,
    /// Replay speed multiplier (1.0 = real-time, 2.0 = 2x speed, 0.5 = half speed).
    pub speed: f64,
    /// Whether to skip tool executions.
    pub skip_tools: bool,
    /// Whether to skip approvals (auto-deny).
    pub skip_approvals: bool,
    /// Variable substitutions to apply.
    pub variables: HashMap<String, String>,
    /// Start from a specific message index.
    pub start_index: Option<usize>,
    /// End at a specific message index.
    pub end_index: Option<usize>,
    /// Whether to include timestamps in output.
    pub show_timestamps: bool,
}

impl Default for ReplayCommand {
    fn default() -> Self {
        Self {
            session_id: String::new(),
            transcript_path: None,
            speed: 1.0,
            skip_tools: false,
            skip_approvals: false,
            variables: HashMap::new(),
            start_index: None,
            end_index: None,
            show_timestamps: false,
        }
    }
}

impl ReplayCommand {
    /// Create a new replay command for a session.
    pub fn for_session(session_id: impl Into<String>) -> Self {
        Self {
            session_id: session_id.into(),
            ..Default::default()
        }
    }

    /// Set replay speed.
    pub fn with_speed(mut self, speed: f64) -> Self {
        self.speed = speed;
        self
    }

    /// Skip tool executions.
    pub fn skip_tools(mut self) -> Self {
        self.skip_tools = true;
        self
    }

    /// Skip approvals (auto-deny).
    pub fn skip_approvals(mut self) -> Self {
        self.skip_approvals = true;
        self
    }

    /// Add a variable substitution.
    pub fn with_variable(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.variables.insert(key.into(), value.into());
        self
    }

    /// Set start index.
    pub fn from_index(mut self, index: usize) -> Self {
        self.start_index = Some(index);
        self
    }

    /// Set end index.
    pub fn to_index(mut self, index: usize) -> Self {
        self.end_index = Some(index);
        self
    }

    /// Show timestamps in output.
    pub fn show_timestamps(mut self) -> Self {
        self.show_timestamps = true;
        self
    }

    /// Get the effective replay speed.
    pub fn effective_speed(&self) -> f64 {
        if self.speed <= 0.0 {
            1.0 // Default to real-time if invalid
        } else {
            self.speed
        }
    }

    /// Calculate delay for a given original duration.
    pub fn calculate_delay(&self, original_duration: Duration) -> Duration {
        let speed = self.effective_speed();
        let nanos = original_duration.as_nanos();
        let adjusted = (nanos as f64 / speed) as u64;
        Duration::from_nanos(adjusted)
    }
}

/// Replay variable substitution.
#[derive(Debug, Clone)]
pub struct VariableSubstitution {
    /// Variable name.
    pub name: String,
    /// Original pattern to match.
    pub pattern: String,
    /// Replacement value.
    pub replacement: String,
    /// Whether to replace globally.
    pub global: bool,
}

impl VariableSubstitution {
    /// Create a new substitution.
    pub fn new(name: impl Into<String>, replacement: impl Into<String>) -> Self {
        let name_str = name.into();
        Self {
            name: name_str.clone(),
            pattern: format!("${{{name_str}}}"),
            replacement: replacement.into(),
            global: true,
        }
    }

    /// Apply substitution to a string.
    pub fn apply(&self, input: &str) -> String {
        if self.global {
            input.replace(&self.pattern, &self.replacement)
        } else {
            if let Some(idx) = input.find(&self.pattern) {
                let mut result = input.to_string();
                result.replace_range(idx..idx + self.pattern.len(), &self.replacement);
                result
            } else {
                input.to_string()
            }
        }
    }
}

/// Replay timing simulation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimingSimulation {
    /// Base delay between messages (milliseconds).
    pub base_delay_ms: u64,
    /// Variable delay jitter (milliseconds).
    pub jitter_ms: u64,
    /// Enable timing simulation.
    pub enabled: bool,
}

impl Default for TimingSimulation {
    fn default() -> Self {
        Self {
            base_delay_ms: 100,
            jitter_ms: 50,
            enabled: false,
        }
    }
}

impl TimingSimulation {
    /// Create a timing simulation with base delay.
    pub fn with_base_delay(mut self, ms: u64) -> Self {
        self.base_delay_ms = ms;
        self
    }

    /// Set jitter range.
    pub fn with_jitter(mut self, ms: u64) -> Self {
        self.jitter_ms = ms;
        self
    }

    /// Enable timing simulation.
    pub fn enabled(mut self) -> Self {
        self.enabled = true;
        self
    }

    /// Calculate next delay based on original timing.
    pub fn calculate_delay(&self, original_ms: u64) -> Duration {
        let base = original_ms * self.base_delay_ms / 100;
        let jitter = (self.jitter_ms as f64 * rand_float()).ceil() as u64;
        Duration::from_millis(base.saturating_add(jitter))
    }
}

/// Simple random float [0, 1).
fn rand_float() -> f64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let val = COUNTER.fetch_add(1, Ordering::Relaxed);
    // Simple hash to get pseudo-random float
    let hash = val.wrapping_mul(1103515245).wrapping_add(12345);
    ((hash >> 16) as f64) / (u16::MAX as f64 + 1.0)
}

/// Replay event with timing info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimedEvent {
    /// Event type.
    pub event_type: String,
    /// Original timestamp.
    pub timestamp: String,
    /// Delay since last event (milliseconds).
    pub delay_ms: u64,
    /// Content after variable substitution.
    pub content: String,
}

impl TimedEvent {
    /// Create a new timed event.
    pub fn new(event_type: impl Into<String>, timestamp: impl Into<String>, delay_ms: u64) -> Self {
        Self {
            event_type: event_type.into(),
            timestamp: timestamp.into(),
            delay_ms,
            content: String::new(),
        }
    }

    /// Set content after substitution.
    pub fn with_content(mut self, content: impl Into<String>) -> Self {
        self.content = content.into();
        self
    }
}

/// Replay state machine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ReplayState {
    /// Not started.
    #[default]
    Idle,
    /// Replaying messages.
    Replaying,
    /// Waiting for tool result.
    WaitingForTool,
    /// Waiting for approval.
    WaitingForApproval,
    /// Paused.
    Paused,
    /// Completed.
    Completed,
    /// Failed with error message.
    Failed(String),
}

/// Replay progress tracking.
#[derive(Debug, Clone, Default)]
pub struct ReplayProgress {
    /// Current state.
    pub state: ReplayState,
    /// Current message index.
    pub current_index: usize,
    /// Total messages.
    pub total_messages: usize,
    /// Messages replayed.
    pub messages_replayed: usize,
    /// Tools executed.
    pub tools_executed: usize,
    /// Approvals processed.
    pub approvals_processed: usize,
}

impl ReplayProgress {
    /// Create new progress tracker.
    pub fn new(total_messages: usize) -> Self {
        Self {
            state: ReplayState::Idle,
            current_index: 0,
            total_messages,
            messages_replayed: 0,
            tools_executed: 0,
            approvals_processed: 0,
        }
    }

    /// Start replay.
    pub fn start(&mut self) {
        self.state = ReplayState::Replaying;
    }

    /// Advance to next message.
    pub fn advance(&mut self) {
        self.current_index += 1;
        self.messages_replayed += 1;
    }

    /// Record tool execution.
    pub fn record_tool(&mut self) {
        self.tools_executed += 1;
    }

    /// Record approval.
    pub fn record_approval(&mut self) {
        self.approvals_processed += 1;
    }

    /// Calculate completion percentage.
    pub fn percent_complete(&self) -> f64 {
        if self.total_messages == 0 {
            100.0
        } else {
            (self.messages_replayed as f64 / self.total_messages as f64) * 100.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_replay_command_default() {
        let cmd = ReplayCommand::default();
        assert!(cmd.session_id.is_empty());
        assert_eq!(cmd.speed, 1.0);
        assert!(!cmd.skip_tools);
        assert!(!cmd.skip_approvals);
    }

    #[test]
    fn test_replay_command_for_session() {
        let cmd = ReplayCommand::for_session("sess-123");
        assert_eq!(cmd.session_id, "sess-123");
    }

    #[test]
    fn test_replay_command_builder() {
        let cmd = ReplayCommand::for_session("sess-123")
            .with_speed(2.0)
            .skip_tools()
            .skip_approvals()
            .with_variable("PROJECT", "/workspace")
            .from_index(5)
            .to_index(20)
            .show_timestamps();

        assert_eq!(cmd.session_id, "sess-123");
        assert_eq!(cmd.speed, 2.0);
        assert!(cmd.skip_tools);
        assert!(cmd.skip_approvals);
        assert_eq!(
            cmd.variables.get("PROJECT"),
            Some(&"/workspace".to_string())
        );
        assert_eq!(cmd.start_index, Some(5));
        assert_eq!(cmd.end_index, Some(20));
        assert!(cmd.show_timestamps);
    }

    #[test]
    fn test_replay_command_effective_speed() {
        let cmd = ReplayCommand::default();
        assert_eq!(cmd.effective_speed(), 1.0);

        let cmd2 = ReplayCommand::default().with_speed(0.0);
        assert_eq!(cmd2.effective_speed(), 1.0); // Invalid speed defaults to 1.0

        let cmd3 = ReplayCommand::default().with_speed(2.5);
        assert_eq!(cmd3.effective_speed(), 2.5);
    }

    #[test]
    fn test_replay_command_calculate_delay() {
        let cmd = ReplayCommand::default().with_speed(2.0);
        let duration = Duration::from_millis(200);
        let delayed = cmd.calculate_delay(duration);
        assert_eq!(delayed, Duration::from_millis(100)); // Half duration at 2x speed
    }

    #[test]
    fn test_variable_substitution_new() {
        let sub = VariableSubstitution::new("USER", "Alice");
        assert_eq!(sub.name, "USER");
        assert_eq!(sub.pattern, "${USER}");
        assert_eq!(sub.replacement, "Alice");
    }

    #[test]
    fn test_variable_substitution_apply() {
        let sub = VariableSubstitution::new("NAME", "Bob");
        let input = "Hello ${NAME}, how are you?";
        let result = sub.apply(input);
        assert_eq!(result, "Hello Bob, how are you?");
    }

    #[test]
    fn test_variable_substitution_apply_all() {
        let sub = VariableSubstitution::new("X", "Y");
        let input = "${X} and ${X} and ${X}";
        let result = sub.apply(input);
        assert_eq!(result, "Y and Y and Y");
    }

    #[test]
    fn test_timing_simulation_default() {
        let sim = TimingSimulation::default();
        assert_eq!(sim.base_delay_ms, 100);
        assert_eq!(sim.jitter_ms, 50);
        assert!(!sim.enabled);
    }

    #[test]
    fn test_timing_simulation_builder() {
        let sim = TimingSimulation::default()
            .with_base_delay(200)
            .with_jitter(100)
            .enabled();

        assert_eq!(sim.base_delay_ms, 200);
        assert_eq!(sim.jitter_ms, 100);
        assert!(sim.enabled);
    }

    #[test]
    fn test_replay_progress_new() {
        let progress = ReplayProgress::new(10);
        assert_eq!(progress.total_messages, 10);
        assert_eq!(progress.state, ReplayState::Idle);
    }

    #[test]
    fn test_replay_progress_advance() {
        let mut progress = ReplayProgress::new(10);
        progress.start();
        progress.advance();
        assert_eq!(progress.current_index, 1);
        assert_eq!(progress.messages_replayed, 1);
    }

    #[test]
    fn test_replay_progress_percent_complete() {
        let mut progress = ReplayProgress::new(10);
        progress.messages_replayed = 5;
        assert_eq!(progress.percent_complete(), 50.0);

        progress.messages_replayed = 10;
        assert_eq!(progress.percent_complete(), 100.0);
    }

    #[test]
    fn test_replay_state_default() {
        assert_eq!(ReplayState::default(), ReplayState::Idle);
    }

    #[test]
    fn test_timed_event_new() {
        let event = TimedEvent::new("message", "2024-01-01T00:00:00Z", 100);
        assert_eq!(event.event_type, "message");
        assert_eq!(event.timestamp, "2024-01-01T00:00:00Z");
        assert_eq!(event.delay_ms, 100);
    }

    #[test]
    fn test_timed_event_with_content() {
        let event =
            TimedEvent::new("message", "2024-01-01T00:00:00Z", 100).with_content("Hello world");

        assert_eq!(event.content, "Hello world");
    }
}
