//! Regression test suite for chatbot-cli.
//!
//! Tests for known bug fixes and edge cases to prevent regression.

use chatbot_core::error::{Error as CoreError, ErrorCode, ErrorContext};
use chatbot_core::ids::{RequestId, RunId, SessionId, ToolCallId};
use chatbot_core::planner::{Planner, PlannerConfig, PlannerMode};
use chatbot_core::scheduler::{
    DependencyGraph, ExecutionOrder, ToolCall, ToolMetadata, ToolScheduler,
};

/// Regression test: Issue where ErrorCode::AgentMaxIterations was missing from code()
#[test]
fn regression_test_agent_max_iterations_code() {
    let err = CoreError::Agent("Max iterations exceeded".to_string());
    assert_eq!(err.code(), ErrorCode::AgentError);
}

/// Regression test: Issue where Scheduler errors were not properly wrapped
#[test]
fn regression_test_scheduler_error_wrapping() {
    let err = CoreError::Scheduler("Queue is full".to_string());
    assert_eq!(err.code(), ErrorCode::SchedulerError);
}

/// Regression test: Issue where planner mutation errors had wrong code
#[test]
fn regression_test_planner_mutation_error() {
    let err = CoreError::Planner("Mutation not allowed in read-only mode".to_string());
    assert_eq!(err.code(), ErrorCode::PlannerError);
}

/// Regression test: DependencyGraph.get_ready_tools should return empty on no tools
#[test]
fn regression_test_dep_graph_empty_returns_empty() {
    let graph = DependencyGraph::new();
    let completed: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    let ready = graph.get_ready_tools(&completed);
    assert!(ready.is_empty());
}

/// Regression test: ToolScheduler should handle empty queue gracefully
#[test]
fn regression_test_scheduler_empty_queue() {
    let mut scheduler = ToolScheduler::new();
    assert!(scheduler.dequeue_next().is_none());
}

/// Regression test: ToolScheduler sequential mode should dequeue in order
#[test]
fn regression_test_scheduler_sequential_order() {
    let mut scheduler = ToolScheduler::new().with_execution_order(ExecutionOrder::Sequential);

    let tc1 = ToolCall {
        id: "call-1".to_string(),
        name: "Tool1".to_string(),
        arguments: serde_json::json!({}),
    };
    let tc2 = ToolCall {
        id: "call-2".to_string(),
        name: "Tool2".to_string(),
        arguments: serde_json::json!({}),
    };

    scheduler.schedule(tc1);
    scheduler.schedule(tc2);

    let first = scheduler.dequeue_next();
    assert!(first.is_some());
    assert_eq!(first.unwrap().tool_call.id, "call-1");

    // Complete first tool before dequeuing second (max_concurrent=1 by default)
    scheduler.complete("call-1", "success");

    let second = scheduler.dequeue_next();
    assert!(second.is_some());
    assert_eq!(second.unwrap().tool_call.id, "call-2");
}

/// Regression test: ID generation should produce unique IDs
#[test]
fn regression_test_unique_id_generation() {
    let id1 = RunId::generate();
    let id2 = RunId::generate();
    let id3 = SessionId::generate();
    let id4 = ToolCallId::generate();

    assert_ne!(id1.as_str(), id2.as_str());
    assert_ne!(id1.as_str(), id3.as_str());
    assert_ne!(id1.as_str(), id4.as_str());
}

/// Regression test: ErrorContext builder should work without any fields set
#[test]
fn regression_test_error_context_empty_builder() {
    let ctx = ErrorContext::new();
    assert!(ctx.session_id.is_none());
    assert!(ctx.tool_name.is_none());
    assert!(ctx.model.is_none());
    assert!(ctx.token_counts.is_none());
    assert!(ctx.request_id.is_none());
}

/// Regression test: ErrorContext with all fields should preserve values
#[test]
fn regression_test_error_context_full_builder() {
    let ctx = ErrorContext::new()
        .with_session_id(SessionId::new("sess-123"))
        .with_tool_name("ReadFile")
        .with_model("claude-3-opus")
        .with_token_counts(100, 50)
        .with_request_id(RequestId::new("req-456"));

    assert_eq!(ctx.session_id.as_deref(), Some("sess-123"));
    assert_eq!(ctx.tool_name.as_deref(), Some("ReadFile"));
    assert_eq!(ctx.model.as_deref(), Some("claude-3-opus"));
    assert!(ctx.token_counts.is_some());
    assert_eq!(ctx.request_id.as_deref(), Some("req-456"));
}

/// Regression test: Planner in read-only mode should report is_read_only
#[test]
fn regression_test_planner_read_only_mode() {
    let config = PlannerConfig {
        mode: PlannerMode::ReadOnly,
        max_research_iterations: 10,
        plan_file_path: None,
    };
    let planner = Planner::new(config);
    assert!(planner.is_read_only());
}

/// Regression test: Planner in write mode should not be read-only
#[test]
fn regression_test_planner_write_mode() {
    let config = PlannerConfig {
        mode: PlannerMode::WritePlan,
        max_research_iterations: 10,
        plan_file_path: Some("/tmp/plan.md".to_string()),
    };
    let planner = Planner::new(config);
    assert!(!planner.is_read_only());
}

/// Regression test: DependencyGraph basic operations
#[test]
fn regression_test_dep_graph_basic() {
    let mut graph = DependencyGraph::new();

    let tool1 = ToolMetadata {
        name: "tool1".to_string(),
        can_parallelize: false,
        retry_count: 3,
        retry_backoff_ms: 100,
        dependencies: Vec::new(),
    };

    graph.add_tool(tool1);

    // With no completed tools, tool1 should be ready (no dependencies)
    let completed: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    let ready = graph.get_ready_tools(&completed);
    assert!(
        ready.contains(&"tool1".to_string()),
        "tool1 should be ready when no tools completed, but got: {:?}",
        ready
    );

    // After marking tool1 as completed, it should not appear in ready
    let mut completed = std::collections::HashMap::new();
    completed.insert("tool1".to_string(), true);
    let ready = graph.get_ready_tools(&completed);
    assert!(
        !ready.contains(&"tool1".to_string()),
        "tool1 should not be ready when already completed"
    );
}

/// Regression test: ToolMetadata default values
#[test]
fn regression_test_tool_metadata_defaults() {
    let metadata = ToolMetadata::default();
    assert_eq!(metadata.name, "");
    assert!(!metadata.can_parallelize);
    assert_eq!(metadata.retry_count, 3);
    assert_eq!(metadata.retry_backoff_ms, 100);
    assert!(metadata.dependencies.is_empty());
}

/// Regression test: ErrorCode recovery_suggestion for known codes
#[test]
fn regression_test_error_code_recovery_suggestions() {
    assert!(ErrorCode::AgentMaxIterations
        .recovery_suggestion()
        .is_some());
    assert!(ErrorCode::AgentToolNotFound.recovery_suggestion().is_some());
    assert!(ErrorCode::AgentProvider.recovery_suggestion().is_some());
    assert!(ErrorCode::AgentSafetyPolicy.recovery_suggestion().is_some());
    assert!(ErrorCode::SchedulerMaxRetries
        .recovery_suggestion()
        .is_some());

    // Some codes may not have suggestions
    let no_suggestion = ErrorCode::InterruptError;
    assert!(no_suggestion.recovery_suggestion().is_none());
}

/// Regression test: Multiple ErrorContexts should be independent
#[test]
fn regression_test_error_context_independence() {
    let ctx1 = ErrorContext::new().with_session_id(SessionId::new("sess-1"));
    let ctx2 = ErrorContext::new().with_session_id(SessionId::new("sess-2"));

    assert_eq!(ctx1.session_id.as_deref(), Some("sess-1"));
    assert_eq!(ctx2.session_id.as_deref(), Some("sess-2"));
}

/// Regression test: Error with context should display correctly
#[test]
fn regression_test_error_with_context_display() {
    let err = CoreError::Agent("test error".to_string());
    let ctx = ErrorContext::new()
        .with_session_id(SessionId::new("sess-abc"))
        .with_tool_name("TestTool");

    let contextual = err.with_context(ctx);
    let display = format!("{}", contextual);

    assert!(display.contains("test error"));
    assert!(display.contains("sess-abc"));
    assert!(display.contains("TestTool"));
}

/// Regression test: ToolScheduler complete should remove from running
#[test]
fn regression_test_scheduler_complete_removes_running() {
    let mut scheduler = ToolScheduler::new();

    let tc = ToolCall {
        id: "call-x".to_string(),
        name: "TestTool".to_string(),
        arguments: serde_json::json!({}),
    };

    scheduler.schedule(tc);

    // Dequeue the tool (moves to running)
    let dequeued = scheduler.dequeue_next();
    assert!(dequeued.is_some());

    // Verify running count increased
    assert_eq!(scheduler.get_running_count(), 1);

    // Complete it
    let completed = scheduler.complete("call-x", "success");
    assert!(completed.is_some());

    // Running count should be back to 0
    assert_eq!(scheduler.get_running_count(), 0);
}
