//! Core benchmarks for chatbot-core performance testing.

use chatbot_core::error::{Error as CoreError, ErrorCode, ErrorContext};
use chatbot_core::ids::{RequestId, RunId, SessionId, ToolCallId};
use chatbot_core::scheduler::{
    DependencyGraph, ScheduledToolStatus, ToolCall, ToolMetadata, ToolScheduler,
};
use criterion::{black_box, criterion_group, criterion_main, Criterion};
use std::collections::HashMap;

fn benchmark_error_code_operations(c: &mut Criterion) {
    c.bench_function("error_code_as_str", |b| {
        b.iter(|| {
            let code = black_box(ErrorCode::AgentProvider);
            black_box(code.as_str());
        });
    });

    c.bench_function("error_code_recovery_suggestion", |b| {
        b.iter(|| {
            let code = black_box(ErrorCode::AgentMaxIterations);
            black_box(code.recovery_suggestion());
        });
    });

    c.bench_function("error_code_display", |b| {
        b.iter(|| {
            let code = black_box(ErrorCode::AgentToolNotFound);
            let _ = format!("{}", code);
        });
    });
}

fn benchmark_id_generation(c: &mut Criterion) {
    c.bench_function("run_id_generate", |b| {
        b.iter(RunId::generate);
    });

    c.bench_function("session_id_generate", |b| {
        b.iter(SessionId::generate);
    });

    c.bench_function("tool_call_id_generate", |b| {
        b.iter(ToolCallId::generate);
    });

    c.bench_function("request_id_generate", |b| {
        b.iter(RequestId::generate);
    });
}

fn benchmark_error_context_builder(c: &mut Criterion) {
    c.bench_function("error_context_new", |b| {
        b.iter(ErrorContext::new);
    });

    c.bench_function("error_context_full_build", |b| {
        b.iter(|| {
            ErrorContext::new()
                .with_session_id(SessionId::generate())
                .with_tool_name("ReadFile")
                .with_model("claude-3-opus")
                .with_token_counts(100, 50)
                .with_request_id(RequestId::generate())
        });
    });

    c.bench_function("error_context_with_session", |b| {
        let session_id = SessionId::new("test-session".to_string());
        b.iter(|| ErrorContext::new().with_session_id(session_id.clone()));
    });
}

fn benchmark_dependency_graph(c: &mut Criterion) {
    c.bench_function("dependency_graph_new", |b| {
        b.iter(DependencyGraph::new);
    });

    c.bench_function("dependency_graph_add_tool", |b| {
        let metadata = ToolMetadata {
            name: "tool1".to_string(),
            can_parallelize: true,
            retry_count: 3,
            retry_backoff_ms: 100,
            dependencies: Vec::new(),
        };
        b.iter(|| {
            let mut g = DependencyGraph::new();
            g.add_tool(metadata.clone());
        });
    });

    c.bench_function("dependency_graph_get_ready_tools", |b| {
        let graph = DependencyGraph::new();
        let completed = HashMap::new();
        b.iter(|| graph.get_ready_tools(&completed));
    });

    c.bench_function("dependency_graph_add_dependency", |b| {
        let mut graph = DependencyGraph::new();
        let metadata = ToolMetadata {
            name: "tool1".to_string(),
            can_parallelize: true,
            retry_count: 3,
            retry_backoff_ms: 100,
            dependencies: Vec::new(),
        };
        graph.add_tool(metadata);
        b.iter(|| graph.add_dependency("tool1", "tool0"));
    });
}

fn benchmark_tool_scheduler(c: &mut Criterion) {
    c.bench_function("tool_scheduler_new", |b| {
        b.iter(ToolScheduler::new);
    });

    c.bench_function("tool_scheduler_schedule", |b| {
        let mut scheduler = ToolScheduler::new();
        let tool_call = ToolCall {
            id: "call-1".to_string(),
            name: "ReadFile".to_string(),
            arguments: serde_json::json!({"path": "/tmp/test.txt"}),
        };
        b.iter(|| scheduler.schedule(tool_call.clone()));
    });

    c.bench_function("tool_scheduler_dequeue_next", |b| {
        let mut scheduler = ToolScheduler::new();
        let tool_call = ToolCall {
            id: "call-1".to_string(),
            name: "ReadFile".to_string(),
            arguments: serde_json::json!({"path": "/tmp/test.txt"}),
        };
        scheduler.schedule(tool_call);
        b.iter(|| scheduler.dequeue_next());
    });

    c.bench_function("tool_scheduler_complete", |b| {
        let mut scheduler = ToolScheduler::new();
        let tool_call = ToolCall {
            id: "call-1".to_string(),
            name: "ReadFile".to_string(),
            arguments: serde_json::json!({"path": "/tmp/test.txt"}),
        };
        scheduler.schedule(tool_call);
        scheduler.dequeue_next();
        b.iter(|| scheduler.complete("call-1", "result"));
    });
}

fn benchmark_scheduled_tool_status(c: &mut Criterion) {
    c.bench_function("scheduled_tool_status_pending", |b| {
        let status = ScheduledToolStatus::Pending;
        b.iter(|| black_box(status.clone()));
    });

    c.bench_function("scheduled_tool_status_match", |b| {
        let status = ScheduledToolStatus::Running;
        b.iter(|| match status {
            ScheduledToolStatus::Pending => "pending",
            ScheduledToolStatus::Running => "running",
            ScheduledToolStatus::Completed => "completed",
            ScheduledToolStatus::Failed => "failed",
            ScheduledToolStatus::Cancelled => "cancelled",
            ScheduledToolStatus::WaitingForDeps => "waiting",
        });
    });
}

fn benchmark_error_code_serde(c: &mut Criterion) {
    c.bench_function("error_code_serialize", |b| {
        let code = ErrorCode::AgentProvider;
        b.iter(|| serde_json::to_string(&code).unwrap());
    });

    c.bench_function("error_code_deserialize", |b| {
        let json = "\"AgentToolExecution\"";
        b.iter(|| serde_json::from_str::<ErrorCode>(json).unwrap());
    });
}

fn benchmark_core_error_with_context(c: &mut Criterion) {
    c.bench_function("core_error_with_context", |b| {
        let ctx = ErrorContext::new()
            .with_session_id(SessionId::new("sess-123".to_string()))
            .with_tool_name("TestTool");
        b.iter(|| CoreError::Agent("test error".to_string()).with_context(ctx.clone()));
    });
}

criterion_group!(
    benches,
    benchmark_error_code_operations,
    benchmark_id_generation,
    benchmark_error_context_builder,
    benchmark_dependency_graph,
    benchmark_tool_scheduler,
    benchmark_scheduled_tool_status,
    benchmark_error_code_serde,
    benchmark_core_error_with_context,
);

criterion_main!(benches);
