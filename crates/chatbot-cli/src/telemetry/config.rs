use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryConfig {
    pub enabled: bool,
    pub collect_commands: bool,
    pub collect_failures: bool,
    pub collect_latency: bool,
    pub collect_provider_category: bool,
    pub redact_prompts: bool,
    pub redact_code: bool,
    pub redact_secrets: bool,
    pub opt_in_required: bool,
    pub endpoint: Option<String>,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            collect_commands: false,
            collect_failures: false,
            collect_latency: false,
            collect_provider_category: true,
            redact_prompts: true,
            redact_code: true,
            redact_secrets: true,
            opt_in_required: true,
            endpoint: None,
        }
    }
}

impl TelemetryConfig {
    pub fn is_enabled(&self) -> bool {
        self.enabled && !self.opt_in_required
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
}
