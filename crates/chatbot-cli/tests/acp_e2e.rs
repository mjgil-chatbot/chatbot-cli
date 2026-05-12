use serde_json::{json, Value};
use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

#[test]
fn acp_fresh_session_disables_resume_without_disabling_create() {
    let data = TempDir::new().unwrap();
    let mut process = Command::new(env!("CARGO_BIN_EXE_chatbot"))
        .arg("acp")
        .env("XDG_DATA_HOME", data.path())
        .env("CHATBOT_ACP_FRESH_SESSION", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = process.stdin.take().unwrap();
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize"}),
        json!({"jsonrpc":"2.0","id":2,"method":"session/resume","params":{"sessionId":"old"}}),
        json!({"jsonrpc":"2.0","id":3,"method":"session/create","params":{"provider":"minimax"}}),
    ] {
        writeln!(input, "{request}").unwrap();
    }
    drop(input);
    let output = process.wait_with_output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let replies: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(replies[0]["result"]["capabilities"]["resumeHandles"], false);
    assert_eq!(
        replies[0]["result"]["capabilities"]["promptSystemInstructions"],
        true
    );
    assert!(replies[1].get("error").is_some());
    assert!(replies[2]["result"]["sessionId"].is_string());
}

#[cfg(unix)]
#[test]
fn acp_minimax_uses_configured_mcp_tools_and_preserves_thinking() {
    let workspace = TempDir::new().unwrap();
    let config = workspace.path().join("mcp.json");
    let server_script = workspace.path().join("mcp.py");
    let python = Command::new("python3")
        .args(["-c", "import sys; print(sys.executable)"])
        .output()
        .unwrap();
    assert!(python.status.success());
    let python = String::from_utf8(python.stdout).unwrap();
    fs::write(&server_script, include_str!("fixtures/acp_mcp_server.py")).unwrap();
    fs::write(
        &config,
        json!({"mcpServers": {
            "test-server": {
                "command": python.trim(),
                "args": [server_script],
                "env": {"FIXTURE_VALUE": "mcp-result"}
            }
        }})
        .to_string(),
    )
    .unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let provider = thread::spawn(move || {
        let mut first = accept_stream(&listener, Duration::from_secs(5)).unwrap();
        let body = read_json_request(&mut first).unwrap();
        assert_eq!(body["system"], "Prefer shared code search");
        assert!(!body["messages"]
            .to_string()
            .contains("Prefer shared code search"));
        let tools = body["tools"].as_array().unwrap();
        let name = "mcp__test-server__echo";
        assert_eq!(body["model"], "DeepSeek-Flash");
        assert_eq!(body["max_tokens"], 16384);
        assert_eq!(body["output_config"]["effort"], "xhigh");
        assert!(tools.iter().any(|tool| tool["name"] == "ReadFile"));
        assert!(tools
            .iter()
            .any(|tool| tool["name"] == "mcp__test-server__first"));
        let tool = tools
            .iter()
            .find(|tool| tool["name"] == name)
            .expect("MCP tool should be advertised to the model");
        assert_eq!(tool["input_schema"]["additionalProperties"], false);
        let assistant_blocks = json!([
            {"type": "thinking", "thinking": "Call the configured tool.", "signature": "signed"},
            {"type": "tool_use", "id": "mcp-call", "name": name, "input": {"value": "sent"}}
        ]);
        write_json(
            &mut first,
            json!({"content": assistant_blocks, "stop_reason": "tool_use"}),
        )
        .unwrap();

        let mut second = accept_stream(&listener, Duration::from_secs(5)).unwrap();
        let body = read_json_request(&mut second).unwrap();
        let messages = body["messages"].as_array().unwrap();
        assert!(messages.iter().any(
            |message| message["role"] == "assistant" && message["content"] == assistant_blocks
        ));
        assert!(messages.iter().any(|message| message["role"] == "user"
            && message["content"]
                .as_array()
                .unwrap()
                .iter()
                .any(|block| block["tool_use_id"] == "mcp-call"
                    && block["content"] == "mcp-result:sent")));
        write_json(
            &mut second,
            json!({"content": [{"type": "text", "text": "done"}], "stop_reason": "end_turn"}),
        )
        .unwrap();

        let mut resumed = accept_stream(&listener, Duration::from_secs(5)).unwrap();
        let body = read_json_request(&mut resumed).unwrap();
        assert_eq!(body["system"], "Use updated code search guidance");
        let messages = body["messages"].as_array().unwrap();
        assert!(messages
            .iter()
            .any(|msg| msg["role"] == "user" && msg.to_string().contains("Continue checking")));
        assert!(!body["messages"]
            .to_string()
            .contains("code search guidance"));
        write_json(
            &mut resumed,
            json!({"content": [{"type": "text", "text": "continued"}], "stop_reason": "end_turn"}),
        )
        .unwrap();
    });

    fs::create_dir_all(workspace.path().join(".chatbot")).unwrap();
    fs::write(
        workspace.path().join(".chatbot/config.toml"),
        format!(
            r#"
[model]
default = "minimax:DeepSeek-Flash"
[providers.minimax]
type = "anthropic"
base_url = "http://{addr}/anthropic"
api_key = "fixture-key"
"#
        ),
    )
    .unwrap();
    let mut process = AcpProcess::spawn_with_mcp(&workspace, addr, Some(&config));
    process.send(
        json!({"jsonrpc":"2.0","id":1,"method":"session/create","params":{"provider":"minimax"}}),
    );
    let created = process.wait_for_response(1, Duration::from_secs(5));
    process.send(json!({
        "jsonrpc":"2.0","id":2,"method":"prompt/send",
        "params":{"prompt":"Call the configured tool", "systemPrompt":"Prefer shared code search",
            "context":{"session": created["result"]["sessionId"]}}
    }));
    let started =
        process.wait_for_notification("tool_call_started", Duration::from_secs(6), |_| true);
    assert_eq!(started["name"], "mcp__test-server__echo");
    let finished =
        process.wait_for_notification("tool_call_finished", Duration::from_secs(5), |_| true);
    assert!(finished["output"]
        .as_str()
        .unwrap()
        .contains("mcp-result:sent"));
    let completed = process.wait_for_notification("completion", Duration::from_secs(5), |_| true);
    assert_eq!(completed["summary"], "done");
    assert!(process.finish().success());

    let mut process = AcpProcess::spawn_with_mcp(&workspace, addr, Some(&config));
    let session = &created["result"]["sessionId"];
    process.send(json!({
        "jsonrpc":"2.0","id":3,"method":"session/resume",
        "params":{"sessionId": session}
    }));
    let resumed = process.wait_for_response(3, Duration::from_secs(5));
    assert_eq!(&resumed["result"]["sessionId"], session);
    process.send(json!({
        "jsonrpc":"2.0","id":4,"method":"prompt",
        "params":{"prompt":"Continue checking", "systemPrompt":"Use updated code search guidance",
            "sessionId": session}
    }));
    let completed = process.wait_for_notification("completion", Duration::from_secs(5), |_| true);
    assert_eq!(completed["summary"], "continued");
    assert!(process.finish().success());
    provider.join().unwrap();
    let usage = fs::read_to_string(workspace.path().join("minimax-usage.jsonl")).unwrap();
    let rows: Vec<Value> = usage
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|row| row["model"] == "DeepSeek-Flash"
        && row["http_status"] == 200
        && row["elapsed_ms"].is_u64()));
}

#[test]
fn acp_prompt_send_exercises_tool_events_and_run_cancel_in_one_process() {
    let fixture = AcpFixture::new();
    let mut process = AcpProcess::spawn(&fixture.workspace_dir, fixture.server.addr);

    process.send(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {}
    }));
    let initialize = process.wait_for_response(1, Duration::from_secs(5));
    assert_eq!(
        initialize["result"]["capabilities"]["completion"],
        Value::Bool(true)
    );

    process.send(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "session/create",
        "params": {"provider": "local"}
    }));
    let create = process.wait_for_response(2, Duration::from_secs(5));
    let session_id = create["result"]["sessionId"]
        .as_str()
        .expect("session/create should return sessionId")
        .to_string();

    process.send(json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "prompt/send",
        "params": {
            "prompt": "first fixture run",
            "context": {"session": session_id}
        }
    }));
    let first_run = process.wait_for_response(3, Duration::from_secs(5));
    let first_run_id = first_run["result"]["runId"]
        .as_str()
        .unwrap_or_else(|| panic!("prompt/send should return runId: {first_run}"))
        .to_string();
    assert_eq!(first_run["result"]["turn"], Value::from(1));

    let first_started =
        process.wait_for_notification("run_started", Duration::from_secs(5), |params| {
            params["runId"] == first_run_id
        });
    assert_eq!(first_started["turn"], Value::from(1));

    let first_tool_start =
        process.wait_for_notification("tool_call_started", Duration::from_secs(5), |params| {
            params["runId"] == first_run_id
        });
    assert_eq!(first_tool_start["name"], "ReadFile");

    let first_tool_finish =
        process.wait_for_notification("tool_call_finished", Duration::from_secs(5), |params| {
            params["runId"] == first_run_id
        });
    assert!(
        first_tool_finish["output"]
            .as_str()
            .expect("tool output should be text")
            .contains("fixture-contents"),
        "tool result should include fixture file contents"
    );

    let first_text =
        process.wait_for_notification("text_delta", Duration::from_secs(5), |params| {
            params["runId"] == first_run_id
        });
    assert_eq!(first_text["text"], "note: fixture-contents");

    let first_completion =
        process.wait_for_notification("completion", Duration::from_secs(5), |params| {
            params["runId"] == first_run_id
        });
    assert_eq!(first_completion["finishReason"], "stop");
    assert_eq!(first_completion["summary"], "note: fixture-contents");
    thread::sleep(Duration::from_millis(200));

    process.send(json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "prompt/send",
        "params": {
            "prompt": "second fixture run",
            "context": {"session": session_id}
        }
    }));
    let second_run = process.wait_for_response(4, Duration::from_secs(5));
    let second_run_id = second_run["result"]["runId"]
        .as_str()
        .unwrap_or_else(|| panic!("prompt/send should return runId: {second_run}"))
        .to_string();
    assert_eq!(second_run["result"]["turn"], Value::from(2));

    process.wait_for_notification("run_started", Duration::from_secs(5), |params| {
        params["runId"] == second_run_id
    });
    process.wait_for_notification("tool_call_started", Duration::from_secs(5), |params| {
        params["runId"] == second_run_id
    });
    process.wait_for_notification("tool_call_finished", Duration::from_secs(5), |params| {
        params["runId"] == second_run_id
    });

    process.send(json!({
        "jsonrpc": "2.0",
        "id": 5,
        "method": "run/cancel",
        "params": {"runId": second_run_id}
    }));

    let cancel_response = process.wait_for_response(5, Duration::from_secs(5));
    assert_eq!(cancel_response["result"]["status"], "cancelled");

    let cancelled =
        process.wait_for_notification("run_cancelled", Duration::from_secs(5), |params| {
            params["runId"] == second_run["result"]["runId"]
        });
    assert_eq!(cancelled["status"], "cancelled");

    let cancel_completion =
        process.wait_for_notification("completion", Duration::from_secs(5), |params| {
            params["runId"] == second_run["result"]["runId"]
                && params["finishReason"] == "cancelled"
        });
    assert_eq!(cancel_completion["done"], Value::Bool(true));

    process.send(json!({
        "jsonrpc": "2.0",
        "id": 6,
        "method": "session/end",
        "params": {"sessionId": session_id}
    }));
    let end = process.wait_for_response(6, Duration::from_secs(5));
    assert_eq!(end["result"]["ended"], Value::Bool(true));

    let status = process.finish();
    assert!(
        status.success(),
        "chatbot acp should exit cleanly after stdin closes: {status:?}"
    );

    fixture.server.finish();
}

#[test]
fn acp_session_resume_error_keeps_server_alive_for_follow_up_create() {
    let workspace_dir = TempDir::new().expect("temp workspace");
    let mut process = AcpProcess::spawn(&workspace_dir, SocketAddr::from(([127, 0, 0, 1], 9)));

    process.send(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {}
    }));
    let initialize = process.wait_for_response(1, Duration::from_secs(5));
    assert_eq!(
        initialize["result"]["capabilities"]["resumeHandles"],
        Value::Bool(true)
    );

    process.send(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "session/resume",
        "params": {"sessionId": "missing-session"}
    }));
    let resume = process.wait_for_response(2, Duration::from_secs(5));
    assert_eq!(
        resume["error"]["message"],
        "Session not found: missing-session"
    );

    process.send(json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "session/create",
        "params": {"provider": "local"}
    }));
    let create = process.wait_for_response(3, Duration::from_secs(5));
    let session_id = create["result"]["sessionId"]
        .as_str()
        .expect("session/create should still succeed after resume miss")
        .to_string();

    process.send(json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "session/end",
        "params": {"sessionId": session_id}
    }));
    let end = process.wait_for_response(4, Duration::from_secs(5));
    assert_eq!(end["result"]["ended"], Value::Bool(true));

    let status = process.finish();
    assert!(
        status.success(),
        "chatbot acp should stay alive after resume miss: {status:?}"
    );
}

#[cfg(unix)]
#[test]
fn headless_workflow_blocker_is_reported_and_session_can_resume() {
    use chatbot_state::{SessionIndex, SessionStatus, TranscriptEvent, TranscriptStore};
    use std::os::unix::fs::PermissionsExt;

    let workspace = TempDir::new().unwrap();
    let root = workspace.path();
    let home = root.join("home");
    fs::create_dir(&home).unwrap();
    let data_home = home.join("data");
    let project = directories::ProjectDirs::from("com", "chatbot-cli", "chatbot-cli").unwrap();
    let sessions = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        data_home.clone()
    }
    .join(project.project_path())
    .join("sessions");

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        for response in [
            tool_call_json_response("blocked", "WorkflowInspect", json!({})),
            tool_call_json_response("ready", "WorkflowInspect", json!({})),
            text_json_response("Workflow finished"),
        ] {
            let mut stream = accept_stream(&listener, Duration::from_secs(10)).unwrap();
            read_json_request(&mut stream).unwrap();
            write_json(&mut stream, response).unwrap();
        }
    });

    fs::create_dir_all(root.join(".chatbot/workflows")).unwrap();
    fs::write(
        root.join(".chatbot/config.toml"),
        format!(
            "[model]\ndefault = 'local:test-model'\n[providers.local]\ntype = 'local'\napi_key = 'fixture-key'\nbase_url = 'http://{addr}/v1'\n"
        ),
    )
    .unwrap();
    fs::create_dir_all(root.join("skills/fixture-workflow")).unwrap();
    fs::write(
        root.join("skills/fixture-workflow/SKILL.md"),
        "---\nname: fixture-workflow\ndescription: Workflow fixture\nrequires_workflow: true\n---\nInspect the fixture.\n",
    )
    .unwrap();
    fs::write(
        root.join(".chatbot/workflows/fixture-workflow.toml"),
        "entrypoint = 'fixture.sh'\nactions = ['advance']\ninstructions = 'Fixture action'\n",
    )
    .unwrap();
    let entrypoint = root.join("fixture.sh");
    fs::write(
        &entrypoint,
        r#"#!/bin/sh
if [ -f ready ]; then
  printf '%s\n' '{"ok":true,"available_actions":["advance"]}'
else
  printf '%s\n' '{"ok":false,"blocker":"Wait for the fixture"}'
fi
"#,
    )
    .unwrap();
    fs::set_permissions(&entrypoint, fs::Permissions::from_mode(0o700)).unwrap();

    let run = |args: &[&str]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_chatbot"))
            .current_dir(root)
            .env_clear()
            .env("HOME", &home)
            .env("XDG_DATA_HOME", &data_home)
            .env("CHATBOT_PERMISSION_PROFILE", "full-access")
            .args([
                "run",
                "--session-id",
                "fixture-session",
                "--allow-workflow",
                "fixture-workflow",
            ])
            .args(args)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let reader = JsonLineStream::spawn(child.stdout.take().unwrap());
        let status = wait_for_exit(&mut child, Duration::from_secs(10));
        (status, reader.rx.into_iter().collect::<Vec<_>>())
    };
    let (status, events) = run(&["--skill", "fixture-workflow", "start fixture"]);
    let reason = "Workflow paused. Wait for the fixture";
    assert_eq!(status.code(), Some(2), "{events:?}");
    let output = events.last().unwrap();
    assert_eq!(output["error"]["error_type"], "workflow_blocked");
    assert_eq!(output["error"]["message"], reason);
    assert_eq!(output["tool_results"][0]["tool_name"], "WorkflowInspect");
    assert!(output["usage"].is_object());
    assert!(events
        .iter()
        .any(|event| event["type"] == "session_end" && event["reason"] == "workflow_blocked"));
    assert!(!events.iter().any(|event| event["type"] == "final_result"));

    let mut index = SessionIndex::new(sessions.join("index"));
    index.load().unwrap();
    assert_eq!(
        index.get("fixture-session").unwrap().status,
        SessionStatus::Idle
    );
    let transcript =
        TranscriptStore::new(sessions.join("transcripts/fixture-session.jsonl")).unwrap();
    let stored = transcript.read_all().unwrap();
    assert!(
        matches!(stored.last(), Some(TranscriptEvent::SessionEnd { reason, .. }) if reason == "workflow_blocked")
    );

    fs::write(root.join("ready"), "").unwrap();
    let (status, events) = run(&["--resume", "continue fixture"]);
    assert!(status.success(), "{events:?}");
    assert_eq!(events.last().unwrap()["result"], "Workflow finished");
    index.load().unwrap();
    assert_eq!(
        index.get("fixture-session").unwrap().status,
        SessionStatus::Completed
    );
    server.join().unwrap();
}

struct AcpFixture {
    workspace_dir: TempDir,
    server: FixtureServer,
}

impl AcpFixture {
    fn new() -> Self {
        let workspace_dir = TempDir::new().expect("temp workspace");
        fs::write(workspace_dir.path().join("note.txt"), "fixture-contents\n")
            .expect("write fixture file");
        fs::create_dir_all(workspace_dir.path().join(".chatbot")).expect("create config dir");
        let server = FixtureServer::spawn();
        fs::write(
            workspace_dir.path().join(".chatbot").join("config.toml"),
            format!(
                r#"[model]
default = "local:test-model"

[providers.local]
type = "local"
base_url = "http://{}/v1"
api_key = "fixture-key"

[safety]
permission_profile = "workspace-write"
"#,
                server.addr
            ),
        )
        .expect("write project config");

        Self {
            workspace_dir,
            server,
        }
    }
}

struct FixtureServer {
    addr: SocketAddr,
    handle: thread::JoinHandle<()>,
}

impl FixtureServer {
    fn spawn() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind fixture server");
        let addr = listener.local_addr().expect("fixture server addr");
        listener
            .set_nonblocking(true)
            .expect("fixture listener should support nonblocking mode");
        let handle = thread::spawn(move || {
            for request_index in 0..3 {
                let mut stream = accept_stream(&listener, Duration::from_secs(10))
                    .expect("accept fixture request");
                let body = read_json_request(&mut stream).expect("fixture request body");
                let stream_enabled = body["stream"].as_bool().unwrap_or(false);
                let messages = body["messages"]
                    .as_array()
                    .expect("request should contain messages");
                match request_index {
                    0 => {
                        assert_eq!(last_user_content(messages), Some("first fixture run"));
                        write_provider_response(
                            &mut stream,
                            stream_enabled,
                            tool_call_response(
                                "read-note-1",
                                "ReadFile",
                                json!({"path":"note.txt"}),
                            ),
                            tool_call_json_response(
                                "read-note-1",
                                "ReadFile",
                                json!({"path":"note.txt"}),
                            ),
                        )
                        .expect("write first tool response");
                    }
                    1 => {
                        assert!(
                            messages.iter().any(|message| {
                                message["role"] == "tool"
                                    && message["tool_call_id"] == "read-note-1"
                            }),
                            "follow-up request should include tool result for first run"
                        );
                        write_provider_response(
                            &mut stream,
                            stream_enabled,
                            text_response("note: fixture-contents"),
                            text_json_response("note: fixture-contents"),
                        )
                        .expect("write first final response");
                    }
                    2 => {
                        assert_eq!(last_user_content(messages), Some("second fixture run"));
                        write_provider_response(
                            &mut stream,
                            stream_enabled,
                            tool_call_response(
                                "read-note-2",
                                "ReadFile",
                                json!({"path":"note.txt"}),
                            ),
                            tool_call_json_response(
                                "read-note-2",
                                "ReadFile",
                                json!({"path":"note.txt"}),
                            ),
                        )
                        .expect("write second tool response");
                    }
                    3 => {
                        assert!(
                            messages.iter().any(|message| {
                                message["role"] == "tool"
                                    && message["tool_call_id"] == "read-note-2"
                            }),
                            "follow-up request should include tool result for second run"
                        );
                        thread::sleep(Duration::from_secs(3));
                        let _ = write_provider_response(
                            &mut stream,
                            stream_enabled,
                            text_response("this response should be cancelled before delivery"),
                            text_json_response("this response should be cancelled before delivery"),
                        );
                    }
                    _ => unreachable!(),
                }
            }

            if let Some(mut stream) = accept_stream(&listener, Duration::from_secs(3)) {
                if let Some(body) = read_json_request(&mut stream) {
                    let stream_enabled = body["stream"].as_bool().unwrap_or(false);
                    let messages = body["messages"]
                        .as_array()
                        .expect("request should contain messages");
                    assert!(
                        messages.iter().any(|message| {
                            message["role"] == "tool" && message["tool_call_id"] == "read-note-2"
                        }),
                        "follow-up request should include tool result for second run"
                    );
                    thread::sleep(Duration::from_secs(3));
                    let _ = write_provider_response(
                        &mut stream,
                        stream_enabled,
                        text_response("this response should be cancelled before delivery"),
                        text_json_response("this response should be cancelled before delivery"),
                    );
                }
            }
        });
        Self { addr, handle }
    }

    fn finish(self) {
        self.handle
            .join()
            .expect("fixture server thread should finish cleanly");
    }
}

struct AcpProcess {
    child: Child,
    stdin: ChildStdin,
    stream: JsonLineStream,
}

impl AcpProcess {
    fn spawn(workspace_dir: &TempDir, server_addr: SocketAddr) -> Self {
        Self::spawn_with_mcp(workspace_dir, server_addr, None)
    }

    fn spawn_with_mcp(
        workspace_dir: &TempDir,
        server_addr: SocketAddr,
        config: Option<&Path>,
    ) -> Self {
        let binary = env!("CARGO_BIN_EXE_chatbot");
        let test_home = workspace_dir.path().join("home");
        let xdg_config = test_home.join(".config");
        let xdg_data = test_home.join(".local").join("share");
        let xdg_cache = test_home.join(".cache");
        fs::create_dir_all(&xdg_config).expect("create xdg config");
        fs::create_dir_all(&xdg_data).expect("create xdg data");
        fs::create_dir_all(&xdg_cache).expect("create xdg cache");

        let mut command = Command::new(binary);
        command
            .arg("acp")
            .current_dir(workspace_dir.path())
            .env("HOME", &test_home)
            .env("XDG_CONFIG_HOME", &xdg_config)
            .env("XDG_DATA_HOME", &xdg_data)
            .env("XDG_CACHE_HOME", &xdg_cache)
            .env_remove("MINIMAX_DEEPSEEK_OFF_PEAK_UNTIL")
            .env("RUST_LOG", "error")
            .env("FIXTURE_SERVER_ADDR", server_addr.to_string())
            .env(
                "CHATBOT_MINIMAX_USAGE_FILE",
                workspace_dir.path().join("minimax-usage.jsonl"),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        if let Some(config) = config {
            command
                .env("CHATBOT_MCP_CONFIG", config)
                .env("ANTHROPIC_REASONING_EFFORT", "xhigh");
        } else {
            command.env_remove("CHATBOT_MCP_CONFIG");
        }
        let mut child = command.spawn().expect("spawn chatbot acp");
        let stdin = child.stdin.take().expect("child stdin");
        let stdout = child.stdout.take().expect("child stdout");
        Self {
            child,
            stdin,
            stream: JsonLineStream::spawn(stdout),
        }
    }

    fn send(&mut self, payload: Value) {
        writeln!(self.stdin, "{}", serde_json::to_string(&payload).unwrap())
            .expect("write ACP request");
        self.stdin.flush().expect("flush ACP request");
    }

    fn wait_for_response(&mut self, id: i64, timeout: Duration) -> Value {
        self.stream.wait_for(timeout, |value| {
            value.get("id").and_then(Value::as_i64) == Some(id)
        })
    }

    fn wait_for_notification<F>(&mut self, method: &str, timeout: Duration, predicate: F) -> Value
    where
        F: Fn(&Value) -> bool,
    {
        let method = method.to_string();
        self.stream.wait_for(timeout, move |value| {
            value.get("method").and_then(Value::as_str) == Some(method.as_str())
                && predicate(value.get("params").unwrap_or(&Value::Null))
        })["params"]
            .clone()
    }

    fn finish(mut self) -> std::process::ExitStatus {
        drop(self.stdin);
        wait_for_exit(&mut self.child, Duration::from_secs(5))
    }
}

struct JsonLineStream {
    rx: Receiver<Value>,
    backlog: VecDeque<Value>,
}

impl JsonLineStream {
    fn spawn(stdout: ChildStdout) -> Self {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let line = line.expect("read ACP stdout line");
                if line.trim().is_empty() {
                    continue;
                }
                let value: Value = serde_json::from_str(&line).expect("parse ACP stdout JSON");
                tx.send(value).expect("forward ACP stdout JSON");
            }
        });
        Self {
            rx,
            backlog: VecDeque::new(),
        }
    }

    fn wait_for<F>(&mut self, timeout: Duration, predicate: F) -> Value
    where
        F: Fn(&Value) -> bool,
    {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(index) = self.backlog.iter().position(&predicate) {
                return self.backlog.remove(index).expect("backlog item");
            }

            let now = Instant::now();
            assert!(now < deadline, "timed out waiting for ACP event");
            let remaining = deadline.saturating_duration_since(now);
            let value = self
                .rx
                .recv_timeout(remaining)
                .expect("receive ACP stdout JSON");
            if predicate(&value) {
                return value;
            }
            self.backlog.push_back(value);
        }
    }
}

fn read_json_request(stream: &mut TcpStream) -> Option<Value> {
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("set read timeout");
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 4096];
    let headers_end = loop {
        let read = stream.read(&mut chunk).expect("read request bytes");
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(index) = find_subsequence(&buffer, b"\r\n\r\n") {
            break index + 4;
        }
    };

    let headers = String::from_utf8_lossy(&buffer[..headers_end]);
    let content_length = headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            (name.eq_ignore_ascii_case("content-length")).then(|| value.trim())
        })
        .and_then(|value| value.parse::<usize>().ok())
        .expect("request should include content-length");

    while buffer.len() - headers_end < content_length {
        let read = stream.read(&mut chunk).expect("read request body");
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
    }

    Some(
        serde_json::from_slice(&buffer[headers_end..headers_end + content_length])
            .expect("parse fixture request JSON"),
    )
}

fn write_sse(stream: &mut TcpStream, body: String) -> std::io::Result<()> {
    let response = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

fn write_json(stream: &mut TcpStream, body: Value) -> std::io::Result<()> {
    let body = serde_json::to_string(&body).expect("serialize JSON response");
    let response = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

fn write_provider_response(
    stream: &mut TcpStream,
    stream_enabled: bool,
    streaming_body: String,
    json_body: Value,
) -> std::io::Result<()> {
    if stream_enabled {
        write_sse(stream, streaming_body)
    } else {
        write_json(stream, json_body)
    }
}

fn tool_call_response(tool_call_id: &str, tool_name: &str, arguments: Value) -> String {
    let arguments = serde_json::to_string(&arguments).expect("serialize tool arguments");
    let chunk = json!({
        "object": "chat.completion.chunk",
        "choices": [{
            "delta": {
                "tool_calls": [{
                    "id": tool_call_id,
                    "type": "function",
                    "function": {
                        "name": tool_name,
                        "arguments": arguments,
                    }
                }]
            },
            "finish_reason": null
        }]
    });
    let finish = json!({
        "object": "chat.completion.chunk",
        "choices": [{
            "delta": {},
            "finish_reason": "tool_calls"
        }],
        "usage": {
            "prompt_tokens": 5,
            "completion_tokens": 3
        }
    });
    format!("data: {chunk}\n\ndata: {finish}\n\ndata: [DONE]\n\n")
}

fn text_response(text: &str) -> String {
    let chunk = json!({
        "object": "chat.completion.chunk",
        "choices": [{
            "delta": {
                "content": text
            },
            "finish_reason": null
        }]
    });
    let finish = json!({
        "object": "chat.completion.chunk",
        "choices": [{
            "delta": {},
            "finish_reason": "stop"
        }],
        "usage": {
            "prompt_tokens": 6,
            "completion_tokens": 4
        }
    });
    format!("data: {chunk}\n\ndata: {finish}\n\ndata: [DONE]\n\n")
}

fn tool_call_json_response(tool_call_id: &str, tool_name: &str, arguments: Value) -> Value {
    json!({
        "choices": [{
            "message": {
                "role": "assistant",
                "content": "",
                "tool_calls": [{
                    "id": tool_call_id,
                    "type": "function",
                    "function": {
                        "name": tool_name,
                        "arguments": serde_json::to_string(&arguments).expect("serialize tool arguments"),
                    }
                }]
            },
            "finish_reason": "tool_calls"
        }],
        "usage": {
            "prompt_tokens": 5,
            "completion_tokens": 3,
            "total_tokens": 8
        }
    })
}

fn text_json_response(text: &str) -> Value {
    json!({
        "choices": [{
            "message": {
                "role": "assistant",
                "content": text
            },
            "finish_reason": "stop"
        }],
        "usage": {
            "prompt_tokens": 6,
            "completion_tokens": 4,
            "total_tokens": 10
        }
    })
}

fn last_user_content(messages: &[Value]) -> Option<&str> {
    messages.iter().rev().find_map(|message| {
        (message["role"] == "user")
            .then(|| message["content"].as_str())
            .flatten()
    })
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn accept_stream(listener: &TcpListener, timeout: Duration) -> Option<TcpStream> {
    let deadline = Instant::now() + timeout;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                // On macOS, the accepted connection inherits the listener's mode.
                stream
                    .set_nonblocking(false)
                    .expect("use blocking fixture reads");
                return Some(stream);
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return None;
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(err) => panic!("accept fixture request: {err}"),
        }
    }
}

fn wait_for_exit(child: &mut Child, timeout: Duration) -> std::process::ExitStatus {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait().expect("poll child status") {
            return status;
        }
        if Instant::now() >= deadline {
            child.kill().expect("kill hung chatbot acp");
            return child.wait().expect("wait for killed chatbot acp");
        }
        thread::sleep(Duration::from_millis(25));
    }
}

#[allow(dead_code)]
fn workspace_path(workspace_dir: &TempDir, relative: &str) -> String {
    workspace_dir
        .path()
        .join(Path::new(relative))
        .to_string_lossy()
        .into_owned()
}
