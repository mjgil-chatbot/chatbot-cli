use crate::telemetry::config::TelemetryConfig;
use crate::telemetry::event::{TelemetryData, TelemetryEvent, TelemetryEventType};
use regex::Regex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

pub static TELEMETRY_ENABLED: AtomicBool = AtomicBool::new(false);

pub fn is_telemetry_enabled() -> bool {
    TELEMETRY_ENABLED.load(Ordering::SeqCst)
}

pub fn set_telemetry_enabled(enabled: bool) {
    TELEMETRY_ENABLED.store(enabled, Ordering::SeqCst);
}

pub struct TelemetryCollector {
    config: TelemetryConfig,
    redaction_patterns: Vec<(String, String)>,
}

impl Default for TelemetryCollector {
    fn default() -> Self {
        Self::new(TelemetryConfig::default())
    }
}

impl TelemetryCollector {
    pub fn new(config: TelemetryConfig) -> Self {
        let mut collector = Self {
            config,
            redaction_patterns: Vec::new(),
        };
        collector.init_redaction_patterns();
        collector
    }

    fn init_redaction_patterns(&mut self) {
        self.redaction_patterns
            .push((r"sk-[a-zA-Z0-9]{20,}".to_string(), "[REDACTED]".to_string()));
        self.redaction_patterns
            .push((r"ghp_[a-zA-Z0-9]{36}".to_string(), "[REDACTED]".to_string()));
        self.redaction_patterns.push((
            r" Bearer [a-zA-Z0-9\-_]+".to_string(),
            " Bearer [REDACTED]".to_string(),
        ));
        self.redaction_patterns.push((
            r"password\s*=\s*[^ ]+".to_string(),
            "password=[REDACTED]".to_string(),
        ));
        self.redaction_patterns.push((
            r#"\"content\":\s*\"[^\"]+\""#.to_string(),
            "\"content\":\"[REDACTED]\"".to_string(),
        ));
    }

    pub fn update_config(&mut self, config: TelemetryConfig) {
        self.config = config;
    }

    pub fn is_enabled(&self) -> bool {
        TELEMETRY_ENABLED.load(Ordering::SeqCst) || self.config.is_enabled()
    }

    #[cfg(test)]
    pub fn reset_global_state() {
        TELEMETRY_ENABLED.store(false, Ordering::SeqCst);
    }

    pub fn enable(&self) {
        TELEMETRY_ENABLED.store(true, Ordering::SeqCst);
    }

    pub fn disable(&self) {
        TELEMETRY_ENABLED.store(false, Ordering::SeqCst);
    }

    pub fn collect(&self, event: TelemetryEvent) -> Option<TelemetryEvent> {
        if !self.is_enabled() {
            return None;
        }

        if !self.config.collect_commands {
            if matches!(event.event_type, TelemetryEventType::CommandExecuted) {
                return None;
            }
        }

        if !self.config.collect_failures {
            if matches!(
                event.event_type,
                TelemetryEventType::ModelFailure | TelemetryEventType::ToolFailure
            ) {
                return None;
            }
        }

        Some(event)
    }

    fn redact_string(&self, input: &str) -> String {
        let mut result = input.to_string();
        for (pattern, replacement) in &self.redaction_patterns {
            if let Ok(re) = Regex::new(pattern) {
                result = re.replace_all(&result, replacement).to_string();
            }
        }
        result
    }

    pub fn redact_event(&self, mut event: TelemetryEvent) -> TelemetryEvent {
        if self.config.redact_prompts {
            if let Some(ref cmd) = event.data.command {
                event.data.command = Some(self.redact_string(cmd));
            }
        }

        if self.config.redact_code {
            for (key, value) in event.data.metadata.iter_mut() {
                if key.contains("code") || key.contains("content") {
                    *value = self.redact_string(value);
                }
            }
        }

        event.redacted = true;
        event
    }

    pub fn record_command(&self, session_id: &str, command: &str) -> Option<TelemetryEvent> {
        if !self.config.collect_commands {
            return None;
        }

        let event = TelemetryEvent {
            event_type: TelemetryEventType::CommandExecuted,
            timestamp: chrono::Utc::now(),
            session_id: session_id.to_string(),
            data: TelemetryData::new().with_command(command),
            redacted: false,
        };

        self.collect(event)
    }

    pub fn record_failure(
        &self,
        session_id: &str,
        failure_type: &str,
        tool_name: Option<&str>,
    ) -> Option<TelemetryEvent> {
        if !self.config.collect_failures {
            return None;
        }

        let mut data = TelemetryData::new().with_error(failure_type);
        if let Some(tool) = tool_name {
            data = data.with_tool(tool);
        }

        let event = TelemetryEvent {
            event_type: if failure_type == "model" {
                TelemetryEventType::ModelFailure
            } else {
                TelemetryEventType::ToolFailure
            },
            timestamp: chrono::Utc::now(),
            session_id: session_id.to_string(),
            data,
            redacted: false,
        };

        self.collect(event)
    }

    pub fn record_latency(
        &self,
        session_id: &str,
        provider: &str,
        model: &str,
        latency_ms: u64,
    ) -> Option<TelemetryEvent> {
        if !self.config.collect_latency {
            return None;
        }

        let event = TelemetryEvent {
            event_type: TelemetryEventType::LatencyMeasurement,
            timestamp: chrono::Utc::now(),
            session_id: session_id.to_string(),
            data: TelemetryData::new()
                .with_provider(provider, model)
                .with_latency(latency_ms),
            redacted: false,
        };

        self.collect(event)
    }

    pub fn record_provider_selection(
        &self,
        session_id: &str,
        provider: &str,
        model: &str,
    ) -> Option<TelemetryEvent> {
        if !self.config.collect_provider_category {
            return None;
        }

        let event = TelemetryEvent {
            event_type: TelemetryEventType::ProviderSelected,
            timestamp: chrono::Utc::now(),
            session_id: session_id.to_string(),
            data: TelemetryData::new().with_provider(provider, model),
            redacted: false,
        };

        self.collect(event)
    }

    pub fn record_policy_violation(
        &self,
        session_id: &str,
        policy_name: &str,
        action: &str,
    ) -> Option<TelemetryEvent> {
        let event = TelemetryEvent {
            event_type: TelemetryEventType::PolicyViolation,
            timestamp: chrono::Utc::now(),
            session_id: session_id.to_string(),
            data: TelemetryData {
                policy_violated: Some(policy_name.to_string()),
                metadata: {
                    let mut m = HashMap::new();
                    m.insert("action".to_string(), action.to_string());
                    m
                },
                ..Default::default()
            },
            redacted: false,
        };

        self.collect(event)
    }
}
