use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryEvent {
    pub event_type: TelemetryEventType,
    pub timestamp: DateTime<Utc>,
    pub session_id: String,
    pub data: TelemetryData,
    pub redacted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TelemetryEventType {
    CommandExecuted,
    ModelFailure,
    ToolFailure,
    LatencyMeasurement,
    ProviderSelected,
    SessionStart,
    SessionEnd,
    PolicyViolation,
}

impl TelemetryEventType {
    pub fn as_str(&self) -> &'static str {
        match self {
            TelemetryEventType::CommandExecuted => "command_executed",
            TelemetryEventType::ModelFailure => "model_failure",
            TelemetryEventType::ToolFailure => "tool_failure",
            TelemetryEventType::LatencyMeasurement => "latency",
            TelemetryEventType::ProviderSelected => "provider_selection",
            TelemetryEventType::SessionStart => "session_start",
            TelemetryEventType::SessionEnd => "session_end",
            TelemetryEventType::PolicyViolation => "policy_violation",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TelemetryBatch {
    pub session_id: String,
    pub events: Vec<TelemetryEvent>,
}

impl TelemetryBatch {
    pub fn new(session_id: impl Into<String>) -> Self {
        Self {
            session_id: session_id.into(),
            events: Vec::new(),
        }
    }

    pub fn add(&mut self, event: TelemetryEvent) {
        self.events.push(event);
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryData {
    pub command: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub latency_ms: Option<u64>,
    pub error_type: Option<String>,
    pub tool_name: Option<String>,
    pub policy_violated: Option<String>,
    pub metadata: HashMap<String, String>,
}

impl Default for TelemetryData {
    fn default() -> Self {
        Self {
            command: None,
            provider: None,
            model: None,
            latency_ms: None,
            error_type: None,
            tool_name: None,
            policy_violated: None,
            metadata: HashMap::new(),
        }
    }
}

impl TelemetryData {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_command(mut self, command: impl Into<String>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn with_provider(mut self, provider: impl Into<String>, model: impl Into<String>) -> Self {
        self.provider = Some(provider.into());
        self.model = Some(model.into());
        self
    }

    pub fn with_latency(mut self, latency_ms: u64) -> Self {
        self.latency_ms = Some(latency_ms);
        self
    }

    pub fn with_error(mut self, error_type: impl Into<String>) -> Self {
        self.error_type = Some(error_type.into());
        self
    }

    pub fn with_tool(mut self, tool_name: impl Into<String>) -> Self {
        self.tool_name = Some(tool_name.into());
        self
    }

    pub fn with_policy(mut self, policy: impl Into<String>) -> Self {
        self.policy_violated = Some(policy.into());
        self
    }

    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }
}
