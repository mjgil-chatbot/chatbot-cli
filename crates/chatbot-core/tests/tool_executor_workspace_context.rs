use chatbot_core::{ToolExecutionContext, ToolExecutor};
use serde_json::Value;
use std::fs;

fn executor_for_workspace(path: &std::path::Path, permission_profile: &str) -> ToolExecutor {
    ToolExecutor::with_context(ToolExecutionContext {
        workspace_root: path.to_path_buf(),
        permission_profile: permission_profile.to_string(),
        env_vars: Default::default(),
    })
}

#[tokio::test]
async fn read_file_relative_path_resolves_from_workspace_root() {
    let workspace = tempfile::tempdir().expect("workspace tempdir");
    fs::write(workspace.path().join("README.md"), "hello workspace\n").expect("write readme");
    let executor = executor_for_workspace(workspace.path(), "workspace-write");

    let result = executor
        .execute("ReadFile", serde_json::json!({"path": "README.md"}))
        .await
        .expect("relative read should succeed");
    let payload: Value = serde_json::from_str(&result).expect("json payload");

    assert_eq!(payload["content"], "hello workspace\n");
    assert!(payload["path"]
        .as_str()
        .expect("path string")
        .ends_with("README.md"));
}

#[tokio::test]
async fn list_dir_minimal_arguments_use_defaults() {
    let workspace = tempfile::tempdir().expect("workspace tempdir");
    fs::write(workspace.path().join("README.md"), "hello workspace\n").expect("write readme");
    let executor = executor_for_workspace(workspace.path(), "workspace-write");

    let result = executor
        .execute("ListDir", serde_json::json!({"path": "."}))
        .await
        .expect("minimal list dir should succeed");
    let payload: Value = serde_json::from_str(&result).expect("json payload");
    let entries = payload.as_array().expect("list dir array");

    assert!(entries.iter().any(|entry| {
        entry["path"]
            .as_str()
            .map(|path| path.ends_with("README.md"))
            .unwrap_or(false)
    }));
}

#[tokio::test]
async fn list_dir_outside_workspace_is_rejected() {
    let workspace = tempfile::tempdir().expect("workspace tempdir");
    let outside = tempfile::tempdir().expect("outside tempdir");
    let executor = executor_for_workspace(workspace.path(), "workspace-write");

    let result = executor
        .execute(
            "ListDir",
            serde_json::json!({"path": outside.path().to_string_lossy()}),
        )
        .await;

    assert!(result.is_err());
    let error = result.unwrap_err().to_string();
    assert!(error.contains("Path outside workspace"));
}

#[tokio::test]
async fn write_file_minimal_arguments_use_defaults() {
    let workspace = tempfile::tempdir().expect("workspace tempdir");
    let executor = executor_for_workspace(workspace.path(), "workspace-write");

    executor
        .execute(
            "WriteFile",
            serde_json::json!({
                "path": "nested/output.txt",
                "content": "hello workspace\n"
            }),
        )
        .await
        .expect("minimal write file should succeed");

    assert_eq!(
        fs::read_to_string(workspace.path().join("nested/output.txt"))
            .expect("written file should exist"),
        "hello workspace\n"
    );
}

#[tokio::test]
async fn str_replace_accepts_legacy_old_string_aliases() {
    let workspace = tempfile::tempdir().expect("workspace tempdir");
    let file_path = workspace.path().join("README.md");
    fs::write(&file_path, "hello old world\n").expect("write source file");
    let executor = executor_for_workspace(workspace.path(), "workspace-write");

    executor
        .execute(
            "StrReplace",
            serde_json::json!({
                "path": "README.md",
                "old_string": "old",
                "new_string": "new"
            }),
        )
        .await
        .expect("legacy alias str_replace should succeed");

    assert_eq!(
        fs::read_to_string(file_path).expect("updated file should exist"),
        "hello new world\n"
    );
}

#[tokio::test]
async fn git_status_minimal_arguments_use_defaults() {
    let workspace = tempfile::tempdir().expect("workspace tempdir");
    let executor = executor_for_workspace(workspace.path(), "workspace-write");

    let result = executor
        .execute("GitStatus", serde_json::json!({}))
        .await
        .expect("minimal git status should succeed");
    let payload: Value = serde_json::from_str(&result).expect("json payload");

    assert_eq!(payload["is_repo"], false);
}

#[tokio::test]
async fn full_access_shell_uses_workspace_root_and_allows_non_allowlisted_command() {
    let workspace = tempfile::tempdir().expect("workspace tempdir");
    let executor = executor_for_workspace(workspace.path(), "full-access");

    let result = executor
        .execute("Shell", serde_json::json!({"command": "pwd"}))
        .await
        .expect("full access shell should succeed");
    let payload: Value = serde_json::from_str(&result).expect("json payload");

    assert_eq!(payload["success"], true);
    assert_eq!(
        payload["stdout"].as_str().expect("stdout").trim(),
        workspace.path().canonicalize().unwrap().to_string_lossy()
    );
}
