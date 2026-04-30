use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullAccessWarning {
    pub message: String,
    pub risks: Vec<String>,
    pub acknowledgments_required: Vec<String>,
    pub min_confirmation_length: usize,
}

impl FullAccessWarning {
    pub fn new() -> Self {
        Self {
            message: "WARNING: Full-Access Mode".to_string(),
            risks: vec![
                "Unrestricted file system access".to_string(),
                "Execution of arbitrary shell commands".to_string(),
                "Network access without restrictions".to_string(),
                "Potential for data loss or corruption".to_string(),
                "No protection against destructive operations".to_string(),
            ],
            acknowledgments_required: vec![
                "I understand that full-access mode bypasses all safety controls".to_string(),
                "I accept responsibility for any data loss or system damage".to_string(),
                "I will use full-access mode only when absolutely necessary".to_string(),
            ],
            min_confirmation_length: 10,
        }
    }

    pub fn get_warning_text(&self) -> String {
        let mut text = format!("\n{}\n", "=".repeat(60));
        text.push_str(&format!("{} {}\n", "⚠️", self.message));
        text.push_str(&format!("{}\n\n", "=".repeat(60)));
        text.push_str("RISKS:\n");
        for (i, risk) in self.risks.iter().enumerate() {
            text.push_str(&format!("  {}. {}\n", i + 1, risk));
        }
        text.push_str("\nREQUIRED ACKNOWLEDGMENTS:\n");
        for (i, ack) in self.acknowledgments_required.iter().enumerate() {
            text.push_str(&format!("  {}. {}\n", i + 1, ack));
        }
        text.push('\n');
        text
    }

    pub fn validate_confirmation(&self, confirmation: &str) -> bool {
        let trimmed = confirmation.trim();
        if trimmed.len() < self.min_confirmation_length {
            return false;
        }
        let lower = trimmed.to_lowercase();
        self.acknowledgments_required.iter().all(|ack| {
            let ack_lower = ack.to_lowercase();
            lower.contains(&ack_lower) || ack_lower.contains(&lower)
        })
    }
}

impl Default for FullAccessWarning {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct FullAccessGate {
    enabled: bool,
    requires_explicit_opt_in: bool,
    session_history: Vec<String>,
}

impl FullAccessGate {
    pub fn new() -> Self {
        Self {
            enabled: false,
            requires_explicit_opt_in: true,
            session_history: Vec::new(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn enable(&mut self, confirmation: &str, warning: &FullAccessWarning) -> crate::Result<()> {
        if self.requires_explicit_opt_in && !warning.validate_confirmation(confirmation) {
            return Err(crate::error::Error::Safety(
                "Full-access mode requires explicit confirmation with all acknowledgments"
                    .to_string(),
            ));
        }
        self.enabled = true;
        self.session_history.push(format!(
            "enabled at {}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
        ));
        Ok(())
    }

    pub fn disable(&mut self) {
        self.enabled = false;
        self.session_history.push(format!(
            "disabled at {}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
        ));
    }

    pub fn get_session_history(&self) -> &[String] {
        &self.session_history
    }
}

impl Default for FullAccessGate {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_access_warning_text() {
        let warning = FullAccessWarning::new();
        let text = warning.get_warning_text();
        assert!(text.contains("WARNING"));
        assert!(text.contains("RISKS"));
    }

    #[test]
    fn test_validate_confirmation_short() {
        let warning = FullAccessWarning::new();
        assert!(!warning.validate_confirmation("yes"));
    }

    #[test]
    fn test_validate_confirmation_long_enough() {
        let warning = FullAccessWarning::new();
        let all_acks = warning.acknowledgments_required.join(" ");
        assert!(warning.validate_confirmation(&all_acks));
    }

    #[test]
    fn test_full_access_gate_starts_disabled() {
        let gate = FullAccessGate::new();
        assert!(!gate.is_enabled());
    }

    #[test]
    fn test_full_access_gate_enable_requires_confirmation() {
        let mut gate = FullAccessGate::new();
        let warning = FullAccessWarning::new();
        let all_acks = warning.acknowledgments_required.join(" ");
        let result = gate.enable(&all_acks, &warning);
        assert!(result.is_ok());
        assert!(gate.is_enabled());
    }

    #[test]
    fn test_full_access_gate_enable_fails_without_proper_confirmation() {
        let mut gate = FullAccessGate::new();
        let warning = FullAccessWarning::new();
        let result = gate.enable("invalid", &warning);
        assert!(result.is_err());
        assert!(!gate.is_enabled());
    }

    // Task 126: Enforce full-access opt-in

    #[test]
    fn test_full_access_cannot_be_enabled_via_config_only() {
        // FullAccessGate requires explicit opt-in regardless of config
        // Simply creating a gate and enabling it via config without
        // explicit user confirmation should fail
        let mut gate = FullAccessGate::new();
        let warning = FullAccessWarning::new();

        // Try to enable with minimal confirmation that doesn't meet requirements
        let result = gate.enable("", &warning);
        assert!(result.is_err());
        assert!(!gate.is_enabled());
    }

    #[test]
    fn test_full_access_requires_explicit_confirmation_text() {
        let mut gate = FullAccessGate::new();
        let warning = FullAccessWarning::new();

        // Short confirmation should fail
        assert!(gate.enable("yes", &warning).is_err());
        assert!(!gate.is_enabled());

        // Random words should fail
        assert!(gate.enable("I agree to something", &warning).is_err());
        assert!(!gate.is_enabled());
    }

    #[test]
    fn test_full_access_valid_confirmation_enables_gate() {
        let mut gate = FullAccessGate::new();
        let warning = FullAccessWarning::new();

        // Combine all acknowledgments
        let all_acks = warning.acknowledgments_required.join(" and ");
        let result = gate.enable(&all_acks, &warning);

        assert!(result.is_ok());
        assert!(gate.is_enabled());
    }

    #[test]
    fn test_full_access_confirmation_must_contain_acknowledgments() {
        let mut gate = FullAccessGate::new();
        let warning = FullAccessWarning::new();

        // Partial acknowledgment should fail
        let partial = "I understand that full-access mode bypasses all safety controls";
        assert!(gate.enable(partial, &warning).is_err());
        assert!(!gate.is_enabled());
    }

    #[test]
    fn test_full_access_tracks_enabling_history() {
        let mut gate = FullAccessGate::new();
        let warning = FullAccessWarning::new();

        let all_acks = warning.acknowledgments_required.join(" ");
        gate.enable(&all_acks, &warning).unwrap();

        let history = gate.get_session_history();
        assert!(!history.is_empty());
        assert!(history.iter().any(|h| h.contains("enabled")));
    }

    #[test]
    fn test_full_access_can_be_disabled() {
        let mut gate = FullAccessGate::new();
        let warning = FullAccessWarning::new();

        let all_acks = warning.acknowledgments_required.join(" ");
        gate.enable(&all_acks, &warning).unwrap();
        assert!(gate.is_enabled());

        gate.disable();
        assert!(!gate.is_enabled());
    }

    #[test]
    fn test_full_access_disable_tracks_history() {
        let mut gate = FullAccessGate::new();
        let warning = FullAccessWarning::new();

        let all_acks = warning.acknowledgments_required.join(" ");
        gate.enable(&all_acks, &warning).unwrap();
        gate.disable();

        let history = gate.get_session_history();
        assert!(history.iter().any(|h| h.contains("disabled")));
    }

    #[test]
    fn test_full_access_requires_minimum_confirmation_length() {
        let mut gate = FullAccessGate::new();
        let warning = FullAccessWarning::new();

        // Confirmation shorter than min_confirmation_length (10 chars) should fail
        assert!(gate.enable("I agree", &warning).is_err());
    }

    #[test]
    fn test_full_access_confirmation_case_insensitive() {
        let mut gate = FullAccessGate::new();
        let warning = FullAccessWarning::new();

        // Use all uppercase acknowledgments
        let all_acks_upper = warning
            .acknowledgments_required
            .iter()
            .map(|ack| ack.to_uppercase())
            .collect::<Vec<_>>()
            .join(" ");

        let result = gate.enable(&all_acks_upper, &warning);
        assert!(result.is_ok());
        assert!(gate.is_enabled());
    }

    #[test]
    fn test_full_access_warning_validate_confirmation_partial_match() {
        let warning = FullAccessWarning::new();

        // The confirmation must contain OR be contained by EACH acknowledgment.
        // "I understand" is contained in the first acknowledgment but not the others,
        // so it fails the .all() check.
        // Use a longer phrase that appears in all acknowledgments' key concepts.
        let result = warning.validate_confirmation("I accept responsibility");
        // "i accept responsibility" is contained in "I accept responsibility for any data loss or system damage"
        // but NOT in the other two acknowledgments, so it fails.
        // This test verifies that partial recognition of just one ack is insufficient.
        assert!(!result); // Should fail because not all acknowledgments are covered
    }

    #[test]
    fn test_full_access_warning_validate_all_acknowledgments_present() {
        let warning = FullAccessWarning::new();

        // Using all three acknowledgments together should pass
        let all_acks = warning
            .acknowledgments_required
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(" ");

        let result = warning.validate_confirmation(&all_acks);
        assert!(result);
    }
}
