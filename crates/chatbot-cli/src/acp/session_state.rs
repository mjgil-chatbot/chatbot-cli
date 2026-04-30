use crate::app_dirs::AppDirs;
use chatbot_state::ProviderHandleRepository;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::task::JoinHandle;

pub(crate) struct AcpSessionState {
    sessions: HashMap<String, AcpCliSession>,
    active_session_id: Option<String>,
    active_runs: HashMap<String, AcpActiveRun>,
}

impl Default for AcpSessionState {
    fn default() -> Self {
        Self {
            sessions: HashMap::new(),
            active_session_id: None,
            active_runs: HashMap::new(),
        }
    }
}

impl AcpSessionState {
    pub(crate) fn insert_session(&mut self, session: AcpCliSession) {
        self.active_session_id = Some(session.session_id.clone());
        self.sessions.insert(session.session_id.clone(), session);
    }

    pub(crate) fn ensure_session(&mut self, session_id: String) -> &mut AcpCliSession {
        self.active_session_id = Some(session_id.clone());
        self.sessions
            .entry(session_id.clone())
            .or_insert_with(|| AcpCliSession::new(session_id, true, None))
    }

    pub(crate) fn get_prompt_session_id(&self, params: Option<&Value>) -> Option<String> {
        resolve_prompt_session_id(params).or_else(|| self.active_session_id.clone())
    }

    pub(crate) fn reap_finished_runs(&mut self) {
        let finished: Vec<String> = self
            .active_runs
            .iter()
            .filter(|(_, run)| run.handle.is_finished())
            .map(|(run_id, _)| run_id.clone())
            .collect();
        for run_id in finished {
            if let Some(run) = self.active_runs.remove(&run_id) {
                if let Some(session) = self.sessions.get_mut(&run.session_id) {
                    if session.active_run_id.as_deref() == Some(run_id.as_str()) {
                        session.active_run_id = None;
                    }
                }
            }
        }
    }

    pub(crate) fn contains_session(&self, session_id: &str) -> bool {
        self.sessions.contains_key(session_id)
    }

    pub(crate) fn active_session_id(&self) -> Option<String> {
        self.active_session_id.clone()
    }

    pub(crate) fn set_active_session_id(&mut self, session_id: Option<String>) {
        self.active_session_id = session_id;
    }

    pub(crate) fn session_entry(
        &mut self,
        session_id: String,
        provider_session: Option<String>,
    ) -> &mut AcpCliSession {
        self.sessions
            .entry(session_id.clone())
            .or_insert_with(|| AcpCliSession::new(session_id, true, provider_session.clone()))
    }

    pub(crate) fn get_session(&self, session_id: &str) -> Option<&AcpCliSession> {
        self.sessions.get(session_id)
    }

    pub(crate) fn get_session_mut(&mut self, session_id: &str) -> Option<&mut AcpCliSession> {
        self.sessions.get_mut(session_id)
    }

    pub(crate) fn remove_session(&mut self, session_id: &str) -> Option<AcpCliSession> {
        self.sessions.remove(session_id)
    }

    pub(crate) fn insert_active_run(&mut self, run_id: String, run: AcpActiveRun) {
        self.active_runs.insert(run_id, run);
    }

    pub(crate) fn remove_active_run(&mut self, run_id: &str) -> Option<AcpActiveRun> {
        self.active_runs.remove(run_id)
    }
}

pub(crate) struct AcpCliSession {
    pub(crate) session_id: String,
    pub(crate) resume_handle: String,
    pub(crate) provider_session: Option<String>,
    pub(crate) resume: bool,
    pub(crate) turn_count: usize,
    pub(crate) active_run_id: Option<String>,
}

impl AcpCliSession {
    pub(crate) fn new(session_id: String, resume: bool, provider_session: Option<String>) -> Self {
        Self {
            resume_handle: durable_resume_handle(&session_id),
            session_id,
            provider_session,
            resume,
            turn_count: 0,
            active_run_id: None,
        }
    }
}

pub(crate) struct AcpActiveRun {
    pub(crate) session_id: String,
    pub(crate) cancelled: Arc<AtomicBool>,
    pub(crate) handle: JoinHandle<()>,
}

#[doc(hidden)]
pub fn resolve_resume_session_id(params: Option<&Value>) -> Option<String> {
    params.and_then(|value| {
        value
            .get("sessionId")
            .and_then(Value::as_str)
            .or_else(|| value.get("session_id").and_then(Value::as_str))
            .or_else(|| value.get("resumeHandle").and_then(Value::as_str))
            .or_else(|| value.get("resume_handle").and_then(Value::as_str))
            .map(str::to_string)
    })
}

pub(crate) fn resolve_prompt_session_id(params: Option<&Value>) -> Option<String> {
    params.and_then(|value| {
        value
            .get("sessionId")
            .and_then(Value::as_str)
            .or_else(|| value.get("session_id").and_then(Value::as_str))
            .or_else(|| value.get("resumeHandle").and_then(Value::as_str))
            .or_else(|| value.get("resume_handle").and_then(Value::as_str))
            .or_else(|| {
                value
                    .get("context")
                    .and_then(|context| context.get("sessionId"))
                    .and_then(Value::as_str)
            })
            .or_else(|| {
                value
                    .get("context")
                    .and_then(|context| context.get("session_id"))
                    .and_then(Value::as_str)
            })
            .or_else(|| {
                value
                    .get("context")
                    .and_then(|context| context.get("session"))
                    .and_then(Value::as_str)
            })
            .map(str::to_string)
    })
}

pub(crate) fn resolve_cancel_run_id(
    params: Option<&Value>,
    state: &AcpSessionState,
) -> Option<String> {
    let direct = params.and_then(|value| {
        value
            .get("runId")
            .and_then(Value::as_str)
            .or_else(|| value.get("run_id").and_then(Value::as_str))
            .map(str::to_string)
    });
    if direct.is_some() {
        return direct;
    }

    let session_id = resolve_prompt_session_id(params).or_else(|| state.active_session_id())?;
    state
        .get_session(&session_id_from_resume_handle(&session_id))
        .and_then(|session| session.active_run_id.clone())
}

pub(crate) fn resolve_approval_response(params: Option<&Value>) -> (String, bool, Option<String>) {
    let value = params.unwrap_or(&Value::Null);
    let approval_id = value
        .get("approvalId")
        .and_then(Value::as_str)
        .or_else(|| value.get("approval_id").and_then(Value::as_str))
        .unwrap_or("approval-unknown")
        .to_string();
    let decision = value
        .get("decision")
        .and_then(Value::as_str)
        .unwrap_or("deny")
        .to_ascii_lowercase();
    let approved = matches!(decision.as_str(), "allow" | "approve" | "approved" | "yes");
    let reason = value
        .get("reason")
        .and_then(Value::as_str)
        .map(str::to_string);
    (approval_id, approved, reason)
}

pub(crate) fn transcript_exists(session_id: &str) -> bool {
    AppDirs::new()
        .ok()
        .map(|dirs| dirs.session_path(session_id).exists())
        .unwrap_or(false)
}

pub(crate) fn load_provider_resume_handle(
    session_id: &str,
    provider: Option<&str>,
) -> Option<String> {
    let dirs = AppDirs::new().ok()?;
    let repo = ProviderHandleRepository::new(dirs.session_handles_root());
    let map = repo.load(session_id).ok()?;
    match provider {
        Some(provider) => map.get(provider).map(|handle| handle.handle.clone()),
        None => map.iter().next().map(|handle| handle.handle.clone()),
    }
}

pub(crate) fn durable_resume_handle(session_id: &str) -> String {
    format!("acp:{session_id}")
}

pub(crate) fn session_id_from_resume_handle(handle: &str) -> String {
    handle.strip_prefix("acp:").unwrap_or(handle).to_string()
}

pub(crate) fn session_create_result(session: &AcpCliSession) -> Value {
    json!({
        "sessionId": session.session_id,
        "createdAt": chrono::Utc::now().timestamp() as u64,
        "resumeHandle": session.resume_handle,
        "providerSession": session.provider_session,
        "state": "created",
    })
}

pub(crate) fn session_resume_result(session: &AcpCliSession) -> Value {
    json!({
        "sessionId": session.session_id,
        "state": "resumed",
        "resumeHandle": session.resume_handle,
        "providerSession": session.provider_session,
        "turn": session.turn_count,
    })
}
