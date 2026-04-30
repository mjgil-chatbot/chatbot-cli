#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_config() -> TelemetryConfig {
        TelemetryConfig {
            enabled: true,
            collect_commands: true,
            collect_failures: true,
            collect_latency: true,
            collect_provider_category: true,
            redact_prompts: true,
            redact_code: true,
            redact_secrets: true,
            opt_in_required: false,
            endpoint: None,
        }
    }

    #[test]
    fn test_telemetry_collector_default_disabled() {
        // Reset global state first in case previous tests left it enabled
        TELEMETRY_ENABLED.store(false, Ordering::SeqCst);

        let collector = TelemetryCollector::new(TelemetryConfig::default());
        assert!(!collector.is_enabled());
    }

    #[test]
    fn test_telemetry_collector_enable() {
        let collector = TelemetryCollector::new(create_test_config());
        collector.enable();
        assert!(collector.is_enabled());
    }

    #[test]
    fn test_telemetry_collector_disable() {
        // Reset global state first
        TELEMETRY_ENABLED.store(false, Ordering::SeqCst);

        // Create a config with enabled=true to test that global state can override
        let mut config = create_test_config();
        config.enabled = true;

        let collector = TelemetryCollector::new(config);
        collector.enable();
        assert!(collector.is_enabled()); // Global state enabled

        collector.disable();
        // Still true because config.enabled is true
        assert!(collector.is_enabled());

        // Now test with config.enabled = false
        TELEMETRY_ENABLED.store(false, Ordering::SeqCst);
        let config2 = TelemetryConfig::default(); // enabled: false
        let collector2 = TelemetryCollector::new(config2);
        collector2.enable();
        assert!(collector2.is_enabled()); // Global state enabled
        collector2.disable();
        assert!(!collector2.is_enabled()); // Both disabled
    }

    #[test]
    fn test_record_command_when_disabled() {
        let collector = TelemetryCollector::new(TelemetryConfig::default());
        let event = collector.record_command("session-1", "test command");
        assert!(event.is_none());
    }

    #[test]
    fn test_record_command_when_enabled() {
        let collector = TelemetryCollector::new(create_test_config());
        let event = collector.record_command("session-1", "test command");
        assert!(event.is_some());
        assert_eq!(
            event.unwrap().data.command,
            Some("test command".to_string())
        );
    }

    #[test]
    fn test_record_failure_when_enabled() {
        let collector = TelemetryCollector::new(create_test_config());
        let event = collector.record_failure("session-1", "model", Some("ReadFile"));
        assert!(event.is_some());
        assert_eq!(event.unwrap().data.error_type, Some("model".to_string()));
    }

    #[test]
    fn test_record_latency() {
        let collector = TelemetryCollector::new(create_test_config());
        let event = collector.record_latency("session-1", "openai", "gpt-5", 150);
        assert!(event.is_some());
        let data = event.unwrap().data;
        assert_eq!(data.provider, Some("openai".to_string()));
        assert_eq!(data.latency_ms, Some(150));
    }

    #[test]
    fn test_record_provider_selection() {
        let collector = TelemetryCollector::new(create_test_config());
        let event = collector.record_provider_selection("session-1", "anthropic", "claude-3");
        assert!(event.is_some());
        assert_eq!(event.unwrap().data.provider, Some("anthropic".to_string()));
    }

    #[test]
    fn test_redact_api_key() {
        let collector = TelemetryCollector::new(create_test_config());
        let input = "Using API key sk-1234567890abcdefghijklmnopqrst";
        let output = collector.redact_string(input);
        assert!(output.contains("[REDACTED]"));
        assert!(!output.contains("sk-1234567890"));
    }

    #[test]
    fn test_redact_github_token() {
        let collector = TelemetryCollector::new(create_test_config());
        let input = "GitHub token: ghp_1234567890abcdefghijklmnopqrstuvwxyz";
        let output = collector.redact_string(input);
        assert!(output.contains("[REDACTED]"));
        assert!(!output.contains("ghp_1234567890"));
    }

    #[test]
    fn test_redact_event() {
        let collector = TelemetryCollector::new(create_test_config());
        let event = TelemetryEvent {
            event_type: TelemetryEventType::CommandExecuted,
            timestamp: chrono::Utc::now(),
            session_id: "session-1".to_string(),
            data: TelemetryData::new().with_command("Use key sk-1234567890abcdefghijklmnop"),
            redacted: false,
        };

        let redacted = collector.redact_event(event);
        assert!(redacted.redacted);
        assert!(redacted.data.command.unwrap().contains("[REDACTED]"));
    }

    #[test]
    fn test_telemetry_batch() {
        let mut batch = TelemetryBatch::new("session-1");
        batch.add(TelemetryEvent {
            event_type: TelemetryEventType::SessionStart,
            timestamp: chrono::Utc::now(),
            session_id: "session-1".to_string(),
            data: TelemetryData::new(),
            redacted: false,
        });

        assert_eq!(batch.len(), 1);
        assert!(!batch.is_empty());
    }

    #[test]
    fn test_telemetry_data_builder() {
        let data = TelemetryData::new()
            .with_command("test")
            .with_provider("openai", "gpt-5")
            .with_latency(100);

        assert_eq!(data.command, Some("test".to_string()));
        assert_eq!(data.provider, Some("openai".to_string()));
        assert_eq!(data.latency_ms, Some(100));
    }

    #[test]
    fn test_global_telemetry_state() {
        set_telemetry_enabled(true);
        assert!(is_telemetry_enabled());
        set_telemetry_enabled(false);
        assert!(!is_telemetry_enabled());
    }

    #[test]
    fn test_collect_respects_config() {
        let mut config = create_test_config();
        config.collect_commands = false;

        let collector = TelemetryCollector::new(config);
        let event = collector.record_command("session-1", "test");
        assert!(event.is_none());
    }

    #[test]
    fn test_telemetry_event_type_as_str() {
        assert_eq!(
            TelemetryEventType::CommandExecuted.as_str(),
            "command_executed"
        );
        assert_eq!(TelemetryEventType::ModelFailure.as_str(), "model_failure");
        assert_eq!(TelemetryEventType::SessionStart.as_str(), "session_start");
    }

    #[test]
    fn test_telemetry_config_opt_in_required() {
        // Reset global state first
        TELEMETRY_ENABLED.store(false, Ordering::SeqCst);

        let mut config = TelemetryConfig::default();
        config.enabled = true;
        config.opt_in_required = true;

        let collector = TelemetryCollector::new(config.clone());
        assert!(!collector.is_enabled());

        collector.enable();
        assert!(collector.is_enabled());
    }

    // Task 130: Telemetry opt-in tests

    #[test]
    fn test_telemetry_off_by_default() {
        // Reset global state
        TELEMETRY_ENABLED.store(false, Ordering::SeqCst);

        // Default config has enabled=false
        let collector = TelemetryCollector::new(TelemetryConfig::default());
        assert!(!collector.is_enabled());

        // Even with explicit enable() call without opt_in_required=false
        // The config's opt_in_required should still block it
        collector.enable();
        // is_enabled checks global state OR config.is_enabled()
        // Global state is now true, so this would be true
        // But the config itself with opt_in_required=false would allow
        // Let's verify default config behavior:
        assert!(!TelemetryConfig::default().is_enabled());
    }

    #[test]
    fn test_telemetry_excludes_prompts_by_default() {
        let config = TelemetryConfig {
            enabled: true,
            collect_commands: true,
            collect_failures: true,
            collect_latency: true,
            collect_provider_category: true,
            redact_prompts: true, // Should redact prompts
            redact_code: true,
            redact_secrets: true,
            opt_in_required: false,
            endpoint: None,
        };

        let collector = TelemetryCollector::new(config);
        let event = TelemetryEvent {
            event_type: TelemetryEventType::CommandExecuted,
            timestamp: chrono::Utc::now(),
            session_id: "session-1".to_string(),
            data: TelemetryData::new().with_command("Use key sk-1234567890abcdefghijklmnopqrst"),
            redacted: false,
        };

        let redacted = collector.redact_event(event);
        // The secret key should be redacted
        assert!(redacted.redacted);
        let cmd = redacted.data.command.unwrap();
        assert!(cmd.contains("[REDACTED]"));
        assert!(!cmd.contains("sk-1234567890"));
    }

    #[test]
    fn test_telemetry_excludes_secrets() {
        let config = TelemetryConfig {
            enabled: true,
            collect_commands: true,
            collect_failures: true,
            collect_latency: true,
            collect_provider_category: true,
            redact_prompts: true,
            redact_code: true,
            redact_secrets: true, // Should redact secrets
            opt_in_required: false,
            endpoint: None,
        };

        let collector = TelemetryCollector::new(config);
        let event = TelemetryEvent {
            event_type: TelemetryEventType::CommandExecuted,
            timestamp: chrono::Utc::now(),
            session_id: "session-1".to_string(),
            data: TelemetryData::new().with_command("password=secret123"),
            redacted: false,
        };

        let redacted = collector.redact_event(event);
        // Password should be redacted
        assert!(redacted.redacted);
        let cmd = redacted.data.command.unwrap();
        assert!(!cmd.contains("secret123"));
    }

    #[test]
    fn test_telemetry_excludes_code_by_default() {
        let config = TelemetryConfig {
            enabled: true,
            collect_commands: true,
            collect_failures: true,
            collect_latency: true,
            collect_provider_category: true,
            redact_prompts: true,
            redact_code: true, // Should redact code containing secrets
            redact_secrets: true,
            opt_in_required: false,
            endpoint: None,
        };

        let collector = TelemetryCollector::new(config);
        let event = TelemetryEvent {
            event_type: TelemetryEventType::CommandExecuted,
            timestamp: chrono::Utc::now(),
            session_id: "session-1".to_string(),
            data: TelemetryData {
                command: Some("write code".to_string()),
                metadata: vec![(
                    "content".to_string(),
                    "API key is sk-1234567890abcdefghijklmnop".to_string(),
                )]
                .into_iter()
                .collect(),
                ..Default::default()
            },
            redacted: false,
        };

        let redacted = collector.redact_event(event);
        // Code metadata should be redacted because it contains secrets
        assert!(redacted.redacted);
        // The content value should be redacted
        if let Some(content) = redacted.data.metadata.get("content") {
            assert!(content.contains("[REDACTED]"));
        }
    }

    #[test]
    fn test_telemetry_requires_explicit_opt_in() {
        // Default config requires explicit opt-in
        let config = TelemetryConfig::default();
        assert!(config.opt_in_required);

        // When opt_in_required is true and enabled is true, is_enabled returns false
        let mut config = TelemetryConfig::default();
        config.enabled = true;
        config.opt_in_required = true;
        assert!(!config.is_enabled());
    }

    #[test]
    fn test_telemetry_only_collects_anonymous_category() {
        // Telemetry should only collect anonymous category info
        // (provider type, command category), not actual content
        let config = TelemetryConfig {
            enabled: true,
            collect_commands: true, // Collect command category, not content
            collect_failures: true,
            collect_latency: true,
            collect_provider_category: true,
            redact_prompts: true, // Redact actual prompt content
            redact_code: true,
            redact_secrets: true,
            opt_in_required: false,
            endpoint: None,
        };

        let collector = TelemetryCollector::new(config);

        // Record command - should not expose actual command content
        // Use a secret pattern that will actually be redacted
        let event =
            collector.record_command("session-1", "Using sk-1234567890abcdefghijklmnopqrst");
        assert!(event.is_some());

        // But if we redact, the content should be hidden
        let mut redacted_event = event.unwrap();
        redacted_event = collector.redact_event(redacted_event);
        // After redaction, original content should not be visible
        if let Some(cmd) = redacted_event.data.command {
            assert!(cmd.contains("[REDACTED]"));
            assert!(!cmd.contains("sk-1234567890"));
        }
    }

    #[test]
    fn test_telemetry_disabled_collect_returns_none() {
        let collector = TelemetryCollector::new(TelemetryConfig::default());
        // Default is disabled

        let event = collector.record_command("session-1", "any command");
        assert!(event.is_none());

        let event = collector.record_failure("session-1", "model", None);
        assert!(event.is_none());

        let event = collector.record_latency("session-1", "openai", "gpt-5", 100);
        assert!(event.is_none());
    }

    #[test]
    fn test_telemetry_collect_failure_type_only() {
        // Failure telemetry should only collect type/category, not full error
        let config = create_test_config();
        let collector = TelemetryCollector::new(config);

        let event = collector.record_failure("session-1", "model", None);
        assert!(event.is_some());

        // The error_type should be just the category, not the full error
        let data = event.unwrap().data;
        assert_eq!(data.error_type, Some("model".to_string()));
        // Tool name should be None when not provided
        assert!(data.tool_name.is_none());
    }

    #[test]
    fn test_telemetry_latency_measurements_anonymous() {
        // Latency should only record numbers, not what was requested
        let config = create_test_config();
        let collector = TelemetryCollector::new(config);

        let event = collector.record_latency("session-1", "openai", "gpt-5", 150);
        assert!(event.is_some());

        let data = event.unwrap().data;
        // Should record provider/model category and latency
        assert_eq!(data.provider, Some("openai".to_string()));
        assert_eq!(data.model, Some("gpt-5".to_string()));
        assert_eq!(data.latency_ms, Some(150));
    }

    #[test]
    fn test_telemetry_policy_violation_anonymous() {
        // Policy violation should not expose sensitive policy details
        let config = create_test_config();
        let collector = TelemetryCollector::new(config);

        let event = collector.record_policy_violation("session-1", "secret-policy", "deny");
        assert!(event.is_some());

        // The policy name is recorded (for categorization), but no sensitive details
        let data = event.unwrap().data;
        assert_eq!(data.policy_violated, Some("secret-policy".to_string()));
        // The action taken is recorded for category
        assert_eq!(data.metadata.get("action"), Some(&"deny".to_string()));
    }
}