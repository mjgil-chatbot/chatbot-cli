mod event_mapping;
mod session_state;

pub use event_mapping::{
    acp_notification_for_event, acp_notifications_for_event, acp_usage_object, acp_usage_value,
    split_reasoning_tags, AcpTextPart,
};
pub use session_state::resolve_resume_session_id;

use crate::run::{EventObserver, HeadlessRunner, RunOutcome};
use chatbot_core::transcript::TranscriptEvent as CoreEvent;
use chatbot_protocol::acp_server::method;
use chatbot_protocol::{
    JsonRpcRequest, JsonRpcResponse, PromptSendResponse, SessionCreateRequest, WireError,
};
use event_mapping::{with_context, AcpEventContext};
use serde_json::{json, Value};
use session_state::{
    durable_resume_handle, load_provider_resume_handle, resolve_approval_response,
    resolve_cancel_run_id, session_create_result, session_id_from_resume_handle,
    session_resume_result, transcript_exists, AcpActiveRun, AcpSessionState,
};
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

const INITIALIZE_METHOD: &str = "initialize";
const PROMPT_METHOD: &str = "prompt";
const ACP_PROTOCOL_VERSION: &str = "2024-11-05";

pub fn execute_acp() -> i32 {
    let resume_enabled = std::env::var("CHATBOT_ACP_FRESH_SESSION").as_deref() != Ok("1");
    let stdout = Arc::new(Mutex::new(io::stdout()));
    let stdin = io::stdin();
    let mut state = AcpSessionState::default();
    let runtime = tokio::runtime::Runtime::new().expect("failed to create ACP runtime");

    for line in stdin.lock().lines() {
        state.reap_finished_runs();
        let raw = match line {
            Ok(line) => line,
            Err(err) => {
                emit_notification(
                    &stdout,
                    "log",
                    json!({"level":"error","message":format!("Failed to read ACP stdin: {err}")}),
                );
                return 1;
            }
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }

        let request: JsonRpcRequest = match serde_json::from_str(trimmed) {
            Ok(request) => request,
            Err(err) => {
                write_response(
                    &stdout,
                    &JsonRpcResponse {
                        jsonrpc: "2.0".to_string(),
                        id: Value::Null,
                        result: None,
                        error: Some(WireError {
                            code: -32700,
                            message: format!("Parse error: {err}"),
                            data: None,
                        }),
                    },
                );
                return 1;
            }
        };

        match request.method.as_str() {
            INITIALIZE_METHOD => write_response(
                &stdout,
                &JsonRpcResponse {
                    jsonrpc: "2.0".to_string(),
                    id: request.id,
                    result: Some(json!({
                        "protocolVersion": ACP_PROTOCOL_VERSION,
                        "capabilities": {
                            "tools": true,
                            "permissions": true,
                            "approvalLifecycle": true,
                            "reasoning": true,
                            "completion": true,
                            "longLivedSessions": true,
                            "resumeHandles": resume_enabled,
                            "promptSystemInstructions": true,
                            "cancellation": true,
                        },
                        "serverInfo": {
                            "name": crate::NAME,
                            "version": crate::VERSION,
                        }
                    })),
                    error: None,
                },
            ),
            method::SESSION_CREATE => {
                let params = match request.params {
                    Some(params) => params,
                    None => {
                        write_invalid_request(&stdout, request.id, "missing session/create params");
                        return 1;
                    }
                };
                match serde_json::from_value::<SessionCreateRequest>(params) {
                    Ok(session_request) => {
                        let session_id = Uuid::new_v4().to_string();
                        let session = session_state::AcpCliSession::new(
                            session_id.clone(),
                            false,
                            load_provider_resume_handle(
                                &session_id,
                                session_request.provider.as_deref(),
                            ),
                        );
                        let result = session_create_result(&session);
                        state.insert_session(session);
                        write_response(
                            &stdout,
                            &JsonRpcResponse {
                                jsonrpc: "2.0".to_string(),
                                id: request.id,
                                result: Some(result),
                                error: None,
                            },
                        );
                    }
                    Err(err) => {
                        write_invalid_request(
                            &stdout,
                            request.id,
                            &format!("invalid session/create params: {err}"),
                        );
                        return 1;
                    }
                }
            }
            method::SESSION_RESUME if !resume_enabled => {
                write_invalid_request(
                    &stdout,
                    request.id,
                    "This ACP process starts fresh sessions",
                );
            }
            method::SESSION_RESUME => match resolve_resume_session_id(request.params.as_ref()) {
                Some(raw_session_id) => {
                    let session_id = session_id_from_resume_handle(&raw_session_id);
                    if !state.contains_session(&session_id) && !transcript_exists(&session_id) {
                        write_response(
                            &stdout,
                            &JsonRpcResponse {
                                jsonrpc: "2.0".to_string(),
                                id: request.id,
                                result: None,
                                error: Some(WireError {
                                    code: -32004,
                                    message: format!("Session not found: {session_id}"),
                                    data: Some(json!({"resumeHandle": raw_session_id})),
                                }),
                            },
                        );
                        continue;
                    }

                    let provider = request
                        .params
                        .as_ref()
                        .and_then(|value| value.get("provider"))
                        .and_then(Value::as_str);
                    let provider_session = load_provider_resume_handle(&session_id, provider);
                    let result = {
                        let session =
                            state.session_entry(session_id.clone(), provider_session.clone());
                        session.resume = true;
                        if session.provider_session.is_none() {
                            session.provider_session = provider_session;
                        }
                        session_resume_result(session)
                    };
                    state.set_active_session_id(Some(session_id));
                    write_response(
                        &stdout,
                        &JsonRpcResponse {
                            jsonrpc: "2.0".to_string(),
                            id: request.id,
                            result: Some(result),
                            error: None,
                        },
                    );
                }
                None => {
                    write_invalid_request(
                        &stdout,
                        request.id,
                        "missing sessionId or resumeHandle for resume",
                    );
                    continue;
                }
            },
            PROMPT_METHOD | method::PROMPT_SEND => {
                if let Err(exit_code) = handle_prompt_send(&runtime, &stdout, &mut state, request) {
                    return exit_code;
                }
            }
            method::CANCEL | method::RUN_CANCEL | method::SESSION_CANCEL => {
                handle_cancel(&stdout, &mut state, request);
            }
            method::APPROVAL_RESPONSE => {
                let (approval_id, approved, reason) =
                    resolve_approval_response(request.params.as_ref());
                let notification_method = if approved {
                    "approval_granted"
                } else {
                    "approval_denied"
                };
                let status = if approved { "approved" } else { "denied" };
                emit_notification(
                    &stdout,
                    notification_method,
                    json!({
                        "approvalId": approval_id.clone(),
                        "approved": approved,
                        "reason": reason,
                        "status": status,
                    }),
                );
                write_response(
                    &stdout,
                    &JsonRpcResponse {
                        jsonrpc: "2.0".to_string(),
                        id: request.id,
                        result: Some(json!({
                            "approvalId": approval_id,
                            "approved": approved,
                            "status": status,
                        })),
                        error: None,
                    },
                );
            }
            method::SESSION_END => handle_session_end(&stdout, &mut state, request),
            _ => {
                write_response(
                    &stdout,
                    &JsonRpcResponse {
                        jsonrpc: "2.0".to_string(),
                        id: request.id,
                        result: None,
                        error: Some(WireError {
                            code: -32601,
                            message: format!("Method not found: {}", request.method),
                            data: None,
                        }),
                    },
                );
                return 1;
            }
        }
    }

    0
}

fn handle_prompt_send(
    runtime: &tokio::runtime::Runtime,
    stdout: &Arc<Mutex<io::Stdout>>,
    state: &mut AcpSessionState,
    request: JsonRpcRequest,
) -> Result<(), i32> {
    let Some(prompt) = request
        .params
        .as_ref()
        .and_then(|value| value.get("prompt"))
        .and_then(Value::as_str)
        .map(str::to_string)
    else {
        write_invalid_request(stdout, request.id, "missing prompt");
        return Err(1);
    };

    let system_instructions = request
        .params
        .as_ref()
        .and_then(|params| params.get("systemPrompt"))
        .and_then(Value::as_str);

    let session_id = state
        .get_prompt_session_id(request.params.as_ref())
        .map(|value| session_id_from_resume_handle(&value))
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let session = state.ensure_session(session_id.clone());
    if session.active_run_id.is_some() {
        write_response(
            stdout,
            &JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id: request.id,
                result: None,
                error: Some(WireError {
                    code: -32010,
                    message: format!("Session {session_id} already has an active run"),
                    data: session
                        .active_run_id
                        .as_ref()
                        .map(|run_id| json!({"runId": run_id})),
                }),
            },
        );
        return Ok(());
    }

    session.turn_count += 1;
    let turn_index = session.turn_count;
    let resume = session.resume || transcript_exists(&session_id) || turn_index > 1;
    session.resume = true;
    let run_id = format!("run-{}", Uuid::new_v4());
    session.active_run_id = Some(run_id.clone());
    state.set_active_session_id(Some(session_id.clone()));

    let runner = match HeadlessRunner::new(
        prompt,
        Some("acp".to_string()),
        Some(session_id.clone()),
        None,
        resume,
        false,
    ) {
        Ok(runner) => runner.configure_acp(system_instructions),
        Err(err) => {
            if let Some(session) = state.get_session_mut(&session_id) {
                session.active_run_id = None;
            }
            write_response(
                stdout,
                &JsonRpcResponse {
                    jsonrpc: "2.0".to_string(),
                    id: request.id,
                    result: None,
                    error: Some(WireError {
                        code: -32000,
                        message: format!("Failed to initialize ACP run: {err}"),
                        data: None,
                    }),
                },
            );
            return Ok(());
        }
    };

    let mut prompt_result = serde_json::to_value(PromptSendResponse {
        message_id: format!("msg-{}", Uuid::new_v4()),
        done: false,
        usage: None,
    })
    .unwrap_or_else(|_| json!({}));
    event_mapping::merge_object_fields(
        &mut prompt_result,
        json!({
            "sessionId": session_id.clone(),
            "runId": run_id.clone(),
            "turn": turn_index,
            "resumeHandle": durable_resume_handle(&session_id),
        }),
    );
    write_response(
        stdout,
        &JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id: request.id,
            result: Some(prompt_result),
            error: None,
        },
    );

    let stdout_for_task = stdout.clone();
    let context = AcpEventContext {
        session_id: session_id.clone(),
        run_id: run_id.clone(),
        turn_index,
    };
    let cancelled = Arc::new(AtomicBool::new(false));
    let completion_emitted = Arc::new(AtomicBool::new(false));
    emit_notification(
        &stdout_for_task,
        "run_started",
        with_context(json!({"status":"running"}), &context),
    );
    let observer = event_observer(
        stdout_for_task.clone(),
        context.clone(),
        cancelled.clone(),
        completion_emitted.clone(),
    );
    let cancelled_for_task = cancelled.clone();
    let completion_for_task = completion_emitted.clone();
    let handle = runtime.spawn(async move {
        let outcome = runner.execute(Some(observer)).await;
        emit_outcome_completion(
            &stdout_for_task,
            &context,
            &outcome,
            cancelled_for_task.load(Ordering::SeqCst),
            completion_for_task,
        );
    });
    state.insert_active_run(
        run_id,
        AcpActiveRun {
            session_id,
            cancelled,
            handle,
        },
    );
    Ok(())
}

fn handle_cancel(
    stdout: &Arc<Mutex<io::Stdout>>,
    state: &mut AcpSessionState,
    request: JsonRpcRequest,
) {
    match resolve_cancel_run_id(request.params.as_ref(), state) {
        Some(run_id) => {
            if let Some(active_run) = state.remove_active_run(&run_id) {
                active_run.cancelled.store(true, Ordering::SeqCst);
                active_run.handle.abort();
                let turn_index = state
                    .get_session(&active_run.session_id)
                    .map(|session| session.turn_count)
                    .unwrap_or(0);
                if let Some(session) = state.get_session_mut(&active_run.session_id) {
                    session.active_run_id = None;
                }
                let context = AcpEventContext {
                    session_id: active_run.session_id.clone(),
                    run_id: run_id.clone(),
                    turn_index,
                };
                emit_notification(
                    stdout,
                    "run_cancelled",
                    with_context(json!({"status":"cancelled"}), &context),
                );
                emit_notification(
                    stdout,
                    "completion",
                    with_context(
                        json!({
                            "finishReason":"cancelled",
                            "done": true,
                            "summary":"",
                        }),
                        &context,
                    ),
                );
                write_response(
                    stdout,
                    &JsonRpcResponse {
                        jsonrpc: "2.0".to_string(),
                        id: request.id,
                        result: Some(json!({
                            "runId": run_id,
                            "sessionId": active_run.session_id,
                            "status": "cancelled",
                        })),
                        error: None,
                    },
                );
            } else {
                write_response(
                    stdout,
                    &JsonRpcResponse {
                        jsonrpc: "2.0".to_string(),
                        id: request.id,
                        result: None,
                        error: Some(WireError {
                            code: -32011,
                            message: format!("Run not active: {run_id}"),
                            data: None,
                        }),
                    },
                );
            }
        }
        None => write_invalid_request(
            stdout,
            request.id,
            "missing runId or sessionId for cancellation",
        ),
    }
}

fn handle_session_end(
    stdout: &Arc<Mutex<io::Stdout>>,
    state: &mut AcpSessionState,
    request: JsonRpcRequest,
) {
    let session_id = state
        .get_prompt_session_id(request.params.as_ref())
        .map(|value| session_id_from_resume_handle(&value))
        .or_else(|| state.active_session_id());
    if let Some(session_id) = session_id {
        if let Some(active_run_id) = state
            .get_session(&session_id)
            .and_then(|session| session.active_run_id.clone())
        {
            if let Some(active_run) = state.remove_active_run(&active_run_id) {
                active_run.cancelled.store(true, Ordering::SeqCst);
                active_run.handle.abort();
            }
        }
        state.remove_session(&session_id);
        if state.active_session_id().as_deref() == Some(session_id.as_str()) {
            state.set_active_session_id(None);
        }
        write_response(
            stdout,
            &JsonRpcResponse {
                jsonrpc: "2.0".to_string(),
                id: request.id,
                result: Some(json!({"sessionId": session_id, "ended": true})),
                error: None,
            },
        );
    } else {
        write_invalid_request(stdout, request.id, "missing sessionId for session/end");
    }
}

fn event_observer(
    stdout: Arc<Mutex<io::Stdout>>,
    context: AcpEventContext,
    cancelled: Arc<AtomicBool>,
    completion_emitted: Arc<AtomicBool>,
) -> EventObserver {
    Arc::new(move |event: &CoreEvent| {
        if cancelled.load(Ordering::SeqCst) {
            return;
        }
        for (method, params) in acp_notifications_for_event(event) {
            if method == "completion" {
                completion_emitted.store(true, Ordering::SeqCst);
            }
            emit_notification(&stdout, method, with_context(params, &context));
        }
    })
}

fn emit_outcome_completion(
    stdout: &Arc<Mutex<io::Stdout>>,
    context: &AcpEventContext,
    outcome: &RunOutcome,
    cancelled: bool,
    completion_emitted: Arc<AtomicBool>,
) {
    // Always emit completion - the event observer may not have processed FinalResult yet
    // due to async event bus ordering. This ensures the UI always receives the completion
    // notification even if the observer's completion notification hasn't been emitted.
    if cancelled {
        emit_notification(
            stdout,
            "completion",
            with_context(
                json!({"finishReason":"cancelled", "done": true, "summary":""}),
                context,
            ),
        );
        completion_emitted.store(true, Ordering::SeqCst);
        return;
    }

    if let Some(error) = outcome.result.error.as_ref() {
        let safe_message = chatbot_safety::secret_scanner::strip_terminal_escapes(&error.message);
        // Only emit log if not already emitted by event observer (for Error events)
        emit_notification(
            stdout,
            "log",
            with_context(json!({"level":"error","message":safe_message}), context),
        );
        emit_notification(
            stdout,
            "completion",
            with_context(
                json!({
                    "finishReason":"error",
                    "done": true,
                    "error": {
                        "type": error.error_type,
                        "message": safe_message,
                    }
                }),
                context,
            ),
        );
    } else {
        let mut completion = json!({
            "finishReason": "stop",
            "done": true,
            "summary": chatbot_safety::secret_scanner::strip_terminal_escapes(
                outcome.result.result.as_deref().unwrap_or("")
            ),
        });
        if let Some(usage) = outcome.result.usage.as_ref() {
            event_mapping::merge_object_fields(
                &mut completion,
                json!({ "usage": acp_usage_value(usage) }),
            );
        }
        emit_notification(stdout, "completion", with_context(completion, context));
    }
    completion_emitted.store(true, Ordering::SeqCst);
}

fn write_invalid_request(stdout: &Arc<Mutex<io::Stdout>>, id: Value, message: &str) {
    write_response(
        stdout,
        &JsonRpcResponse {
            jsonrpc: "2.0".to_string(),
            id,
            result: None,
            error: Some(WireError {
                code: -32600,
                message: message.to_string(),
                data: None,
            }),
        },
    );
}

fn emit_notification(stdout: &Arc<Mutex<io::Stdout>>, method: &str, params: Value) {
    let payload = json!({
        "jsonrpc": "2.0",
        "method": method,
        "params": params,
    });
    write_json_line(stdout, &payload);
}

fn write_response(stdout: &Arc<Mutex<io::Stdout>>, response: &JsonRpcResponse) {
    write_json_line(stdout, response);
}

fn write_json_line<T: serde::Serialize>(stdout: &Arc<Mutex<io::Stdout>>, payload: &T) {
    let Ok(line) = serde_json::to_string(payload) else {
        return;
    };
    let mut stdout = stdout.lock().unwrap();
    let _ = writeln!(stdout, "{line}");
    let _ = stdout.flush();
}
