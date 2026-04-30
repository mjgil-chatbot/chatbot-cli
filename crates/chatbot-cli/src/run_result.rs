use chatbot_core::agent::{AgentResult, WORKFLOW_BLOCKED};
use chatbot_provider_api::Usage;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRunResult {
    pub session_id: String,
    pub result: Option<String>,
    pub usage: Option<Usage>,
    pub tool_results: Vec<ToolResultJson>,
    pub error: Option<ErrorDetails>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResultJson {
    pub tool_name: String,
    pub tool_call_id: String,
    pub output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorDetails {
    pub error_type: String,
    pub message: String,
}

impl JsonRunResult {
    pub fn success(
        session_id: String,
        result: String,
        usage: Usage,
        tool_results: Vec<ToolResultJson>,
    ) -> Self {
        Self {
            session_id,
            result: Some(result),
            usage: Some(usage),
            tool_results,
            error: None,
        }
    }

    pub fn failure(session_id: String, error_type: String, message: String) -> Self {
        Self {
            session_id,
            result: None,
            usage: None,
            tool_results: Vec::new(),
            error: Some(ErrorDetails {
                error_type,
                message,
            }),
        }
    }

    pub(super) fn from_agent_result(session_id: String, result: AgentResult) -> Self {
        let tool_results = result
            .tool_results
            .into_iter()
            .map(|tool| ToolResultJson {
                tool_name: tool.tool_name,
                tool_call_id: tool.tool_call_id,
                output: tool.content,
            })
            .collect();
        if result.workflow_blocked {
            Self {
                usage: Some(result.usage),
                tool_results,
                ..Self::failure(
                    session_id,
                    WORKFLOW_BLOCKED.to_owned(),
                    result.final_message,
                )
            }
        } else {
            Self::success(session_id, result.final_message, result.usage, tool_results)
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self)
            .unwrap_or_else(|_| r#"{"error":"json_serialization_failed"}"#.to_string())
    }
}

#[derive(Debug, Clone)]
pub struct RunOutcome {
    pub exit_code: i32,
    pub result: JsonRunResult,
}

impl RunOutcome {
    pub(super) fn from_result(result: JsonRunResult) -> Self {
        let exit_code = match result.error.as_ref().map(|error| error.error_type.as_str()) {
            Some(WORKFLOW_BLOCKED) => 2,
            Some(_) => 5,
            None => 0,
        };
        Self { exit_code, result }
    }
}
