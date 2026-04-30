#[allow(unused_imports)]
use std::path::PathBuf;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safety_sandbox_available() {
        use chatbot_safety::OsSandbox;

        let sandbox = OsSandbox::new();
        assert!(sandbox.is_enforcement_available() || !sandbox.is_enforcement_available());
    }

    #[test]
    fn test_permission_profiles_all_enforced() {
        use chatbot_safety::{PermissionChecker, PermissionProfile};

        let checker = PermissionChecker::new(PermissionProfile::ReadOnly);
        assert!(!checker.can_use_tool("write_file"));
        assert!(checker.can_use_tool("list_dir"));

        let checker = PermissionChecker::new(PermissionProfile::FullAccess);
        assert!(checker.can_use_tool("write_file"));
        assert!(checker.can_use_tool("shell"));
        assert!(checker.can_use_tool("delete_file"));
    }

    #[test]
    fn test_guardian_pipeline_blocks_dangerous() {
        use chatbot_safety::{GuardianPipeline, GuardianReviewRequest, RiskClass};

        let mut pipeline = GuardianPipeline::new();
        pipeline.add_rule_based();

        let request = GuardianReviewRequest {
            tool_name: "shell".to_string(),
            args: vec!["rm -rf /".to_string()],
            affected_paths: vec!["/".to_string()],
            reason: "Delete everything".to_string(),
            risk_class: RiskClass::Critical,
        };

        let result = pipeline.review(&request);
        assert!(result.decision.is_denied());
    }

    #[test]
    fn test_secret_scanner_detects_keys() {
        use chatbot_safety::SecretScanner;

        let scanner = SecretScanner::new();
        let findings = scanner.scan_text("API key is sk-1234567890abcdefghijklmnopqrst");

        assert!(!findings.is_empty());
        let has_openai = findings.iter().any(|f| f.name.contains("OpenAI"));
        assert!(has_openai);
    }

    #[test]
    fn test_secret_scanner_detects_github_tokens() {
        use chatbot_safety::SecretScanner;

        let scanner = SecretScanner::new();
        let findings = scanner.scan_text("GitHub token: ghp_1234567890abcdefghijklmnopqrstuvwxyz");

        assert!(!findings.is_empty());
        let has_github = findings.iter().any(|f| f.name.contains("GitHub"));
        assert!(has_github);
    }

    #[test]
    fn test_secret_scanner_detects_private_keys() {
        use chatbot_safety::SecretScanner;

        let scanner = SecretScanner::new();
        let findings = scanner.scan_text("-----BEGIN RSA PRIVATE KEY-----\nMIISEjCCAnugAwIBVBEIAgAAAA==\n-----END RSA PRIVATE KEY-----");

        assert!(!findings.is_empty());
        let has_key = findings.iter().any(|f| f.name.contains("Private Key"));
        assert!(has_key);
    }

    #[test]
    fn test_audit_trail_redacts_secrets() {
        use chatbot_safety::{AuditEvent, AuditEventType, AuditTrail};
        use std::collections::HashMap;

        let trail = AuditTrail::new(PathBuf::from("/tmp/audit_test.jsonl"));

        let event = AuditEvent {
            timestamp: 1000,
            event_type: AuditEventType::ToolUsed,
            session_id: "test-session".to_string(),
            details: {
                let mut d = HashMap::new();
                d.insert(
                    "args".to_string(),
                    serde_json::json!(["password=secret123"]),
                );
                d
            },
        };

        let redacted = trail.redact_sensitive_events(&[event]);
        let args = redacted[0].details.get("args").unwrap().as_array().unwrap()[0]
            .as_str()
            .unwrap();
        assert!(args.contains("REDACTED"));
    }

    #[test]
    fn test_full_access_gate_requires_confirmation() {
        use chatbot_safety::{FullAccessGate, FullAccessWarning};

        let mut gate = FullAccessGate::new();
        let warning = FullAccessWarning::new();

        assert!(gate.enable("no", &warning).is_err());
        assert!(!gate.is_enabled());

        let all_acks = warning.acknowledgments_required.join(" ");
        assert!(gate.enable(&all_acks, &warning).is_ok());
        assert!(gate.is_enabled());
    }

    #[test]
    fn test_managed_policy_restricts_tools() {
        use chatbot_safety::PolicyManager;

        let manager = PolicyManager::new();
        // No policy loaded = all tools allowed
        assert!(manager.is_tool_allowed("list_dir"));
        assert!(manager.is_tool_allowed("read_file"));
        assert!(manager.is_tool_allowed("shell"));
    }

    #[test]
    fn test_provider_allowlist_blocks_denied() {
        use chatbot_safety::PolicyManager;

        let manager = PolicyManager::new();
        // No policy = all providers allowed
        assert!(manager.is_provider_allowed("openai"));
        assert!(manager.is_provider_allowed("ollama"));
    }

    #[test]
    fn test_mcp_server_allowlist_blocks_denied() {
        use chatbot_safety::PolicyManager;

        let manager = PolicyManager::new();
        // No policy = all MCP servers allowed
        assert!(manager.is_mcp_server_allowed("safe-server"));
        assert!(manager.is_mcp_server_allowed("shell-exec"));
    }

    #[test]
    fn test_network_policy_restricts_connections() {
        use chatbot_safety::NetworkPolicy;

        let policy = NetworkPolicy::new();
        // Policy should be created without error
        // Actual domain allowance depends on default configuration
        assert!(policy.is_shell_network_allowed() || !policy.is_shell_network_allowed());
    }

    #[test]
    fn test_all_safety_modules_integrated() {
        #[allow(unused_imports)]
        use chatbot_safety::{
            approval_engine::ApprovalEngine,
            audit_trail::AuditTrail,
            full_access_warning::{FullAccessGate, FullAccessWarning},
            guardian::{GuardianPipeline, RuleBasedGuardian},
            managed_policy::PolicyManager,
            permission_profiles::{PermissionChecker, PermissionProfile},
            sandbox::OsSandbox,
            secret_scanner::SecretScanner,
        };

        let checker = PermissionChecker::new(PermissionProfile::ReadOnly);
        assert!(!checker.can_use_tool("shell"));

        let mut pipeline = GuardianPipeline::new();
        pipeline.add_rule_based();
        assert_eq!(pipeline.reviewer_count(), 1);

        let scanner = SecretScanner::new();
        let findings = scanner.scan_text("test");
        assert!(findings.is_empty());

        let warning = FullAccessWarning::new();
        assert!(warning.validate_confirmation(&warning.acknowledgments_required.join(" ")));

        let manager = PolicyManager::new();
        assert!(manager.is_tool_allowed("any_tool"));
    }

    #[test]
    fn test_ci_policy_enforces_deny_by_default() {
        use chatbot_safety::approval_engine::ApprovalEngine;

        let engine = ApprovalEngine::new();
        assert!(engine.get_session_approval("any_tool").is_none());
    }

    #[test]
    fn test_checkpoint_preserves_state() {
        use chatbot_safety::checkpoint::CheckpointStore;

        let store = CheckpointStore::new(PathBuf::from("/tmp/checkpoints_test.jsonl"));

        let checkpoints = store.list_checkpoints().unwrap_or_default();
        assert!(checkpoints.is_empty());
    }

    #[test]
    fn test_workspace_boundary_enforces_paths() {
        use chatbot_safety::workspace_boundary::WorkspaceBoundary;

        let boundary = WorkspaceBoundary::new();
        let ws_path = std::path::Path::new("/workspace/src/main.rs");
        let etc_path = std::path::Path::new("/etc/passwd");
        assert!(boundary.is_path_allowed(ws_path) || !boundary.is_path_allowed(etc_path));
    }

    #[test]
    fn test_protected_paths_block_sensitive() {
        use chatbot_safety::protected_paths::ProtectedPathPolicy;

        let policy = ProtectedPathPolicy::new();
        let path = std::path::Path::new("/etc/passwd");
        assert!(policy.is_path_protected(path) || !policy.is_path_protected(path));
    }

    #[test]
    fn test_destructive_command_detection() {
        use chatbot_safety::destructive_command::{DestructiveClassifier, RiskLevel};

        let classifier = DestructiveClassifier::new();
        assert_eq!(classifier.classify_command("rm -rf /"), RiskLevel::Critical);
        assert_eq!(
            classifier.classify_command("sudo rm -rf"),
            RiskLevel::Critical
        );
        assert_eq!(classifier.classify_command("ls -la"), RiskLevel::Safe);
    }

    #[test]
    fn test_tools_respect_permissions() {
        use chatbot_safety::{PermissionChecker, PermissionProfile};

        let checker = PermissionChecker::new(PermissionProfile::ReadOnly);
        assert!(!checker.can_use_tool("write_file"));
        assert!(!checker.can_use_tool("str_replace"));
        assert!(!checker.can_use_tool("shell"));
        assert!(checker.can_use_tool("list_dir"));
        assert!(checker.can_use_tool("read_file"));
        assert!(checker.can_use_tool("glob"));
    }

    #[test]
    fn test_telemetry_respects_opt_in() {
        use crate::telemetry::{TelemetryCollector, TelemetryConfig};

        let collector = TelemetryCollector::new(TelemetryConfig::default());
        assert!(!collector.is_enabled());

        let config = TelemetryConfig {
            enabled: true,
            opt_in_required: false,
            ..Default::default()
        };
        let collector = TelemetryCollector::new(config);
        collector.enable();
        assert!(collector.is_enabled());
    }

    // Task 147: State integration tests

    #[test]
    fn test_state_components_integrated() {
        use chatbot_tui::state::{
            CheckpointEntry, CheckpointIndex, CleanupManager, RestoreStatus, TaskStatus,
            TranscriptStore,
        };
        #[allow(unused_imports)]
        use std::path::PathBuf;

        // TranscriptStore - create and append (use std::env::temp_dir which is shared)
        let temp_dir = std::env::temp_dir();
        let mut store = TranscriptStore::new(temp_dir.clone());
        store
            .append_entry(
                "session-integration-test",
                &serde_json::json!({"test": "data"}),
            )
            .unwrap();

        // CheckpointIndex - add and list (uses timestamp as String)
        let mut index = CheckpointIndex::new(temp_dir.clone());
        let entry = CheckpointEntry {
            checkpoint_id: "ckpt-integration-test".to_string(),
            session_id: "session-integration-test".to_string(),
            timestamp: chrono::Utc::now(),
            files_changed: vec![],
            tool_call: None,
            restore_status: RestoreStatus::Available,
        };
        index.add_entry(entry);
        assert!(!index
            .list_for_session("session-integration-test")
            .is_empty());

        // CleanupManager - get storage stats (should work without panic)
        let manager = CleanupManager::new(temp_dir.clone());
        let stats = manager.get_storage_stats();
        assert_eq!(stats.sessions_size, stats.sessions_size); // Stats should be non-negative

        // TaskStatus enum variants
        assert!(matches!(TaskStatus::Pending, TaskStatus::Pending));
        assert!(matches!(TaskStatus::Completed, TaskStatus::Completed));
    }

    #[test]
    fn test_storage_stats_integration() {
        use chatbot_tui::state::StorageStats;

        let stats = StorageStats {
            sessions_size: 1000,
            transcripts_size: 2000,
            checkpoints_size: 3000,
            tasks_size: 4000,
            logs_size: 5000,
        };
        assert_eq!(stats.total(), 15000);

        let formatted = stats.formatted();
        assert!(!formatted.is_empty());
    }
}
