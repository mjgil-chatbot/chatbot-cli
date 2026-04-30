use async_trait::async_trait;
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::provider::ModelProvider;
use chatbot_provider_api::{
    ChatMessage, ChatRequest, ChatResponse, Choice, ProviderError, StreamEvent,
    StreamingResponse as ProviderStreamingResponse, ToolCall, ToolCallSpec, ToolSpec, Usage,
};

const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
const ANTHROPIC_VERSION: &str = "2023-06-01";
const DEFAULT_MAX_TOKENS: u32 = 4096;
const MINIMAX_DEFAULT_MAX_TOKENS: u32 = 16_384;
const MINIMAX_ROOT: &str = "https://api.minimax.io";
const MINIMAX_ANTHROPIC_ROOT: &str = "https://api.minimax.io/anthropic";
const MINIMAX_TOOL_RESULT_BYTES: usize = 8_192;
const MINIMAX_DEEPSEEK_MODEL: &str = "DeepSeek-Flash";
const MINIMAX_DEEPSEEK_OFF_PEAK_UNTIL: &str = "MINIMAX_DEEPSEEK_OFF_PEAK_UNTIL";
const MINIMAX_DEEPSEEK_PEAK_STOP: &str =
    "MiniMax DeepSeek is off-peak only. Wait for off-peak hours or turn off Off-peak only.";
const MAX_TRANSIENT_RETRIES: usize = 3;
const TRANSIENT_RETRY_BASE_MS: u64 = 250;
const TRANSIENT_RETRY_MAX_SECS: u64 = 10;

fn is_retryable_status(status: StatusCode) -> bool {
    matches!(status.as_u16(), 408 | 500 | 502 | 503 | 504 | 529)
}

fn retry_delay(attempt: usize, retry_after: Option<&reqwest::header::HeaderValue>) -> Duration {
    if let Some(secs) = retry_after
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.trim().parse::<u64>().ok())
    {
        return Duration::from_secs(secs.min(TRANSIENT_RETRY_MAX_SECS));
    }
    Duration::from_millis(TRANSIENT_RETRY_BASE_MS << attempt.min(4))
}

pub struct AnthropicProvider {
    client: Client,
    base_url: String,
    api_key: String,
    pub auth_header: AuthHeader,
    minimax_wire: bool,
    // MiniMax expects the original assistant blocks on tool follow-ups,
    // including signed thinking blocks and their position in the response.
    assistant_tool_turns: Mutex<HashMap<String, Value>>,
    minimax_requests: AtomicUsize,
    compacted_tool_rounds: Mutex<HashSet<String>>,
}

impl AnthropicProvider {
    pub fn new(api_key: String) -> Self {
        Self::with_auth(api_key, AuthHeader::XApiKey)
    }

    pub fn with_auth(api_key: String, auth_header: AuthHeader) -> Self {
        Self::with_base_url_and_auth(api_key, DEFAULT_BASE_URL.to_string(), auth_header)
    }

    pub fn with_base_url(api_key: String, base_url: String) -> Self {
        Self::with_base_url_and_auth(api_key, base_url, AuthHeader::XApiKey)
    }

    pub fn with_base_url_and_auth(
        api_key: String,
        base_url: String,
        auth_header: AuthHeader,
    ) -> Self {
        Self {
            client: Client::new(),
            base_url: normalize_base_url(&base_url),
            api_key,
            auth_header,
            minimax_wire: false,
            assistant_tool_turns: Mutex::new(HashMap::new()),
            minimax_requests: AtomicUsize::new(0),
            compacted_tool_rounds: Mutex::new(HashSet::new()),
        }
    }

    pub fn with_minimax_wire(mut self) -> Self {
        self.minimax_wire = true;
        self
    }

    fn uses_minimax_wire(&self, model: &str) -> bool {
        self.minimax_wire || is_minimax_model(model)
    }

    fn messages_url(&self) -> String {
        format!("{}/messages", self.base_url.trim_end_matches('/'))
    }

    async fn send_request(&self, request: &ChatRequest) -> Result<Value, ProviderError> {
        let url = self.messages_url();
        let minimax = self.uses_minimax_wire(&request.model);
        let record_usage = |status, usage: Option<&Value>, size, error: Option<&str>, elapsed| {
            if minimax {
                record_minimax_usage(&request.model, status, usage, size, error, elapsed);
            }
        };
        let mut envelope = {
            let turns = self.assistant_tool_turns.lock().unwrap();
            let effort = std::env::var("ANTHROPIC_REASONING_EFFORT").ok();
            build_request_body(request, &turns, effort.as_deref(), minimax)
        };

        let compact = minimax
            && std::env::var("CHATBOT_MINIMAX_COMPACT_ON_CONTEXT_ERROR").as_deref() == Ok("1");
        if compact {
            prune_tool_rounds(
                &mut envelope,
                &mut self.compacted_tool_rounds.lock().unwrap(),
                false,
            );
        }
        let mut body =
            serde_json::to_vec(&envelope).map_err(|e| ProviderError::Adapter(e.to_string()))?;
        let request_limit = minimax
            .then(|| positive_limit("CHATBOT_MINIMAX_REQUEST_LIMIT"))
            .flatten();
        let body_limit = minimax
            .then(|| positive_limit("CHATBOT_MINIMAX_BODY_BYTES"))
            .flatten();
        if body_limit.is_some_and(|limit| body.len() > limit) {
            record_usage(None, None, body.len(), Some("context_budget"), None);
            return Err(ProviderError::Adapter(
                "MiniMax context budget reached".to_string(),
            ));
        }

        let mut attempt = 0;
        let mut retried_context = false;
        loop {
            let request_bytes = body.len();
            if let Some(limit) = request_limit {
                if self
                    .minimax_requests
                    .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |sent| {
                        (sent < limit).then_some(sent + 1)
                    })
                    .is_err()
                {
                    record_usage(None, None, request_bytes, Some("request_budget"), None);
                    return Err(ProviderError::Adapter(
                        "MiniMax request budget reached".to_string(),
                    ));
                }
            }
            let mut req_builder = self
                .client
                .post(&url)
                .header("content-type", "application/json")
                .header("anthropic-version", ANTHROPIC_VERSION);

            req_builder = match self.auth_header {
                AuthHeader::AuthorizationBearer => {
                    req_builder.header("authorization", format!("Bearer {}", self.api_key))
                }
                AuthHeader::XApiKey => req_builder.header("x-api-key", &self.api_key),
            };

            if request.model.eq_ignore_ascii_case(MINIMAX_DEEPSEEK_MODEL) {
                let cutoff = std::env::var(MINIMAX_DEEPSEEK_OFF_PEAK_UNTIL).unwrap_or_default();
                if let Some(timeout) = deepseek_off_peak_timeout(&cutoff, SystemTime::now())? {
                    req_builder = req_builder.timeout(timeout);
                }
            }
            let started = Instant::now();
            let response = match req_builder.body(body.clone()).send().await {
                Ok(response) => response,
                Err(error) => {
                    record_usage(
                        None,
                        None,
                        request_bytes,
                        Some("transport"),
                        Some(started.elapsed()),
                    );
                    if attempt < MAX_TRANSIENT_RETRIES && error.is_request() && !error.is_timeout()
                    {
                        tokio::time::sleep(retry_delay(attempt, None)).await;
                        attempt += 1;
                        continue;
                    }
                    return Err(ProviderError::Adapter(error.to_string()));
                }
            };

            if !response.status().is_success() {
                let status = response.status();
                if minimax && status.as_u16() == 400 {
                    let error_body = response.json::<Value>().await.ok();
                    let detail = minimax_bad_request_kind(error_body.as_ref());
                    record_usage(
                        Some(400),
                        None,
                        request_bytes,
                        Some(detail),
                        Some(started.elapsed()),
                    );
                    if compact
                        && detail == "context_length"
                        && !retried_context
                        && prune_tool_rounds(
                            &mut envelope,
                            &mut self.compacted_tool_rounds.lock().unwrap(),
                            true,
                        )
                    {
                        retried_context = true;
                        body = serde_json::to_vec(&envelope)
                            .map_err(|e| ProviderError::Adapter(e.to_string()))?;
                        continue;
                    }
                    return Err(ProviderError::Transport(format!(
                        "HTTP 400 Bad Request ({detail})"
                    )));
                }
                record_usage(
                    Some(status.as_u16()),
                    None,
                    request_bytes,
                    None,
                    Some(started.elapsed()),
                );
                if status.as_u16() == 401 {
                    return Err(ProviderError::Auth("Invalid API key".to_string()));
                }
                if status.as_u16() == 429 {
                    let body = response.json::<Value>().await.ok();
                    let message = body
                        .as_ref()
                        .and_then(|body| {
                            body.pointer("/error/message")
                                .or_else(|| body.pointer("/base_resp/status_msg"))
                                .and_then(Value::as_str)
                                .filter(|message| !message.is_empty())
                        })
                        .unwrap_or("Rate limit exceeded");
                    return Err(ProviderError::Transport(format!("HTTP 429: {message}")));
                }
                if attempt < MAX_TRANSIENT_RETRIES && is_retryable_status(status) {
                    let delay = retry_delay(attempt, response.headers().get("retry-after"));
                    tokio::time::sleep(delay).await;
                    attempt += 1;
                    continue;
                }
                return Err(ProviderError::Transport(format!("HTTP error: {}", status)));
            }

            let response: Value = match response.json().await {
                Ok(response) => response,
                Err(error) => {
                    record_usage(
                        Some(200),
                        None,
                        request_bytes,
                        Some("response_decode"),
                        Some(started.elapsed()),
                    );
                    return Err(ProviderError::Adapter(error.to_string()));
                }
            };
            record_usage(
                Some(200),
                response.get("usage"),
                request_bytes,
                None,
                Some(started.elapsed()),
            );
            return Ok(response);
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthHeader {
    AuthorizationBearer,
    XApiKey,
}

#[async_trait]
impl ModelProvider for AnthropicProvider {
    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        let mut response_json = self.send_request(&request).await?;
        let response = parse_chat_response(&response_json, &request.model)?;
        if self.uses_minimax_wire(&request.model) {
            if let Some(first_call) = response.choices[0]
                .message
                .tool_calls
                .as_ref()
                .and_then(|calls| calls.first())
            {
                self.assistant_tool_turns
                    .lock()
                    .unwrap()
                    .insert(first_call.id.clone(), response_json["content"].take());
            }
        }
        Ok(response)
    }

    async fn streaming_chat(
        &self,
        request: ChatRequest,
    ) -> Result<ProviderStreamingResponse, ProviderError> {
        let response = self.chat(request).await?;
        Ok(streaming_response_from_chat_response(response))
    }

    async fn count_tokens(&self, text: &str) -> Result<usize, ProviderError> {
        Ok(text.split_whitespace().count())
    }

    fn provider_name(&self) -> &str {
        "anthropic"
    }

    fn supports_structured_output(&self) -> bool {
        false
    }

    fn supports_streaming(&self) -> bool {
        true
    }

    fn supports_tool_calls(&self) -> bool {
        true
    }
}

fn normalize_base_url(base_url: &str) -> String {
    let trimmed = base_url.trim_end_matches('/');
    if trimmed == MINIMAX_ROOT || trimmed == format!("{MINIMAX_ROOT}/v1") {
        return format!("{MINIMAX_ANTHROPIC_ROOT}/v1");
    }
    if trimmed == MINIMAX_ANTHROPIC_ROOT {
        return format!("{MINIMAX_ANTHROPIC_ROOT}/v1");
    }
    if trimmed.ends_with("/v1") {
        return trimmed.to_string();
    }
    format!("{trimmed}/v1")
}

fn default_max_tokens(minimax: bool) -> u32 {
    if minimax {
        MINIMAX_DEFAULT_MAX_TOKENS
    } else {
        DEFAULT_MAX_TOKENS
    }
}

fn is_minimax_model(model: &str) -> bool {
    model.starts_with("MiniMax-") || model.eq_ignore_ascii_case(MINIMAX_DEEPSEEK_MODEL)
}

fn deepseek_off_peak_timeout(
    cutoff: &str,
    now: SystemTime,
) -> Result<Option<Duration>, ProviderError> {
    if cutoff.is_empty() {
        return Ok(None);
    }
    let timeout = cutoff
        .parse::<u64>()
        .ok()
        .and_then(|seconds| UNIX_EPOCH.checked_add(Duration::from_secs(seconds)))
        .and_then(|deadline| deadline.duration_since(now).ok())
        .filter(|remaining| !remaining.is_zero())
        .ok_or_else(|| ProviderError::Capability(MINIMAX_DEEPSEEK_PEAK_STOP.to_string()))?;
    Ok(Some(timeout))
}

fn build_request_body(
    request: &ChatRequest,
    assistant_tool_turns: &HashMap<String, Value>,
    effort: Option<&str>,
    minimax: bool,
) -> Value {
    let system = system_prompt(&request.messages);
    let messages = request
        .messages
        .iter()
        .filter(|message| message.role != "system")
        .map(|message| render_message(message, assistant_tool_turns, minimax))
        .collect::<Vec<_>>();

    let max_tokens = request
        .max_tokens
        .unwrap_or_else(|| default_max_tokens(minimax));
    let model = match request.model.to_ascii_lowercase().as_str() {
        "minimax-m2.5" | "minimax-m2.5-highspeed" | "minimax-m2.7" | "minimax-m2.7-highspeed" => {
            "MiniMax-M3.1-Flash"
        }
        _ => request.model.as_str(),
    };
    let mut body = json!({
        "model": model,
        "max_tokens": max_tokens,
        "messages": messages,
    });

    if model.eq_ignore_ascii_case(MINIMAX_DEEPSEEK_MODEL) {
        if let effort @ ("none" | "low" | "medium" | "high" | "xhigh" | "max") =
            effort.unwrap_or("high")
        {
            body["output_config"] = json!({"effort": effort});
        }
    } else if matches!(model, "MiniMax-M4" | "MiniMax-M3.1-Flash") {
        if let effort @ ("low" | "medium" | "high" | "xhigh" | "max") = effort.unwrap_or("max") {
            body["output_config"] = json!({"effort": effort});
        }
    }

    if let Some(system) = system {
        body["system"] = Value::String(system);
    }

    if let Some(temp) = request.temperature {
        body["temperature"] = json!(temp);
    }

    if let Some(tools) = &request.tools {
        body["tools"] = Value::Array(tools.iter().map(render_tool).collect());
    }

    body
}

fn system_prompt(messages: &[ChatMessage]) -> Option<String> {
    let joined = messages
        .iter()
        .filter(|message| message.role == "system")
        .map(|message| message.content.trim())
        .filter(|content| !content.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");

    (!joined.is_empty()).then_some(joined)
}

fn render_message(
    message: &ChatMessage,
    assistant_tool_turns: &HashMap<String, Value>,
    bound_tool_results: bool,
) -> Value {
    let role = if message.role == "tool" {
        "user"
    } else {
        message.role.as_str()
    };
    let original_content = message
        .tool_calls
        .as_ref()
        .and_then(|calls| calls.first())
        .and_then(|call| assistant_tool_turns.get(&call.id));
    let content = original_content
        .cloned()
        .unwrap_or_else(|| render_content_blocks(message, bound_tool_results));
    json!({"role": role, "content": content})
}

fn render_tool(tool: &ToolSpec) -> Value {
    json!({
        "name": tool.name,
        "description": tool.description,
        "input_schema": tool.input_schema.clone().unwrap_or(Value::Null),
    })
}

fn render_content_blocks(message: &ChatMessage, bound_tool_results: bool) -> Value {
    let mut blocks = Vec::new();

    if message.tool_result.is_none() && !message.content.is_empty() {
        blocks.push(json!({
            "type": "text",
            "text": message.content,
        }));
    }

    if let Some(tool_calls) = &message.tool_calls {
        for tool_call in tool_calls {
            blocks.push(json!({
                "type": "tool_use",
                "id": tool_call.id,
                "name": tool_call.name,
                "input": tool_call.arguments,
            }));
        }
    }

    if let Some(tool_result) = &message.tool_result {
        let content = if bound_tool_results {
            minimax_tool_result(&tool_result.content)
        } else {
            std::borrow::Cow::Borrowed(tool_result.content.as_str())
        };
        blocks.push(json!({
            "type": "tool_result",
            "tool_use_id": tool_result.tool_call_id,
            "content": content,
            "is_error": tool_result.is_error.unwrap_or(false),
        }));
    }

    if blocks.is_empty() {
        blocks.push(json!({
            "type": "text",
            "text": "",
        }));
    }

    Value::Array(blocks)
}

/// Bounds MiniMax wire tool-result payloads to `MINIMAX_TOOL_RESULT_BYTES` on UTF-8 boundaries.
fn minimax_tool_result(content: &str) -> std::borrow::Cow<'_, str> {
    if content.len() <= MINIMAX_TOOL_RESULT_BYTES {
        return std::borrow::Cow::Borrowed(content);
    }
    let notice = "\n[tool output omitted. Request a smaller file range or targeted log excerpt.]\n";
    let available = MINIMAX_TOOL_RESULT_BYTES - notice.len();
    let mut head = available * 3 / 4;
    let mut tail = content.len() - (available - head);
    while !content.is_char_boundary(head) {
        head -= 1;
    }
    while !content.is_char_boundary(tail) {
        tail += 1;
    }
    std::borrow::Cow::Owned(format!("{}{notice}{}", &content[..head], &content[tail..]))
}

/// Compact completed tool exchanges as units. The newest exchange, user prompts,
/// and every retained signed MiniMax block stay intact. Local transcripts keep
/// the original tool output for retrieval when the model needs it.
fn prune_tool_rounds(body: &mut Value, removed: &mut HashSet<String>, reduce: bool) -> bool {
    let Some(messages) = body["messages"].as_array_mut() else {
        return false;
    };
    let mut rounds = Vec::new();
    let mut start = 0;
    while start < messages.len() {
        let message = &messages[start];
        if message["role"] != "assistant" {
            start += 1;
            continue;
        }
        let Some(content) = message["content"].as_array() else {
            start += 1;
            continue;
        };
        let calls: Vec<_> = content
            .iter()
            .filter(|block| block["type"] == "tool_use")
            .filter_map(|block| block["id"].as_str())
            .collect();
        let Some(first) = calls.first() else {
            start += 1;
            continue;
        };
        let mut end = start + 1;
        let mut results = Vec::new();
        while let Some(message) = messages.get(end) {
            let Some(content) = message["content"].as_array() else {
                break;
            };
            if message["role"] != "user"
                || content.is_empty()
                || content.iter().any(|block| {
                    block["type"] != "tool_result" || block["tool_use_id"].as_str().is_none()
                })
            {
                break;
            }
            results.extend(
                content
                    .iter()
                    .filter_map(|block| block["tool_use_id"].as_str()),
            );
            end += 1;
        }
        if calls.len() == results.len()
            && calls.iter().collect::<HashSet<_>>() == results.iter().collect::<HashSet<_>>()
        {
            rounds.push((start, end, (*first).to_owned()));
        }
        start = end;
    }
    if reduce {
        let new_rounds: Vec<_> = rounds
            .iter()
            .filter(|round| !removed.contains(&round.2))
            .collect();
        let keep_newest = new_rounds.len() / 2;
        for round in new_rounds.iter().take(keep_newest) {
            removed.insert(round.2.clone());
        }
    }
    let mut changed = false;
    for (start, end, id) in rounds.into_iter().rev() {
        if removed.contains(&id) {
            messages.drain(start..end);
            changed = true;
        }
    }
    changed
}

fn positive_limit(name: &str) -> Option<usize> {
    std::env::var(name)
        .ok()?
        .parse()
        .ok()
        .filter(|value| *value > 0)
}

fn minimax_bad_request_kind(body: Option<&Value>) -> &'static str {
    let has = |needle: &str| {
        body.into_iter()
            .flat_map(|body| {
                ["/error/type", "/error/message", "/base_resp/status_msg"]
                    .into_iter()
                    .filter_map(|pointer| body.pointer(pointer).and_then(Value::as_str))
            })
            .any(|text| text.to_ascii_lowercase().contains(needle))
    };
    if [
        "context window",
        "context length",
        "context_length",
        "input too long",
        "too many tokens",
        "prompt is too long",
    ]
    .into_iter()
    .any(has)
    {
        "context_length"
    } else if ["tool_use", "tool_result", "thinking block"]
        .into_iter()
        .any(has)
    {
        "tool_protocol"
    } else {
        "invalid_request"
    }
}

/// Appends JSONL usage/status counters for MiniMax requests when `CHATBOT_MINIMAX_USAGE_FILE` is set.
fn record_minimax_usage(
    model: &str,
    http_status: Option<u16>,
    usage: Option<&Value>,
    request_bytes: usize,
    error_kind: Option<&str>,
    elapsed: Option<Duration>,
) {
    use std::io::Write;
    let Some(path) = std::env::var_os("CHATBOT_MINIMAX_USAGE_FILE") else {
        return;
    };
    let counter = |key: &str| {
        usage
            .and_then(|value| value.get(key))
            .and_then(Value::as_u64)
    };
    let row = json!({
        "phase": "main",
        "model": model,
        "http_status": http_status,
        "request_bytes": request_bytes,
        "elapsed_ms": elapsed.map(|time| time.as_millis()),
        "error_kind": error_kind,
        "input_tokens": counter("input_tokens"),
        "output_tokens": counter("output_tokens"),
        "cache_read_input_tokens": counter("cache_read_input_tokens"),
        "cache_creation_input_tokens": counter("cache_creation_input_tokens"),
    });
    let mut file = std::fs::OpenOptions::new();
    file.append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        file.mode(0o600);
    }
    if let Err(error) = file.open(path).and_then(|mut log| writeln!(log, "{row}")) {
        tracing::warn!(%error, "unable to retain MiniMax request counters");
    }
}

fn parse_chat_response(
    response_json: &Value,
    request_model: &str,
) -> Result<ChatResponse, ProviderError> {
    let content_blocks = response_json
        .get("content")
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::Adapter("missing content blocks".to_string()))?;

    let mut text_segments = Vec::new();
    let mut tool_calls = Vec::new();
    for block in content_blocks {
        match block.get("type").and_then(Value::as_str) {
            Some("text") => {
                if let Some(text) = block.get("text").and_then(Value::as_str) {
                    text_segments.push(text.to_string());
                }
            }
            Some("tool_use") => {
                let id = block
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ProviderError::Adapter("missing tool_use id".to_string()))?;
                let name = block
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ProviderError::Adapter("missing tool_use name".to_string()))?;
                let arguments = block.get("input").cloned().unwrap_or(Value::Null);
                tool_calls.push(ToolCallSpec {
                    id: id.to_string(),
                    name: name.to_string(),
                    arguments,
                });
            }
            _ => {}
        }
    }

    let input_tokens = response_json
        .get("usage")
        .and_then(|usage| usage.get("input_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let output_tokens = response_json
        .get("usage")
        .and_then(|usage| usage.get("output_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let cache_creation_tokens = response_json
        .get("usage")
        .and_then(|usage| usage.get("cache_creation_input_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let cache_read_tokens = response_json
        .get("usage")
        .and_then(|usage| usage.get("cache_read_input_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let cached_tokens = cache_creation_tokens + cache_read_tokens;

    Ok(ChatResponse {
        id: response_json
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("msg-unknown")
            .to_string(),
        model: response_json
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(request_model)
            .to_string(),
        choices: vec![Choice {
            index: 0,
            message: ChatMessage {
                role: "assistant".to_string(),
                content: text_segments.join(""),
                name: None,
                tool_calls: (!tool_calls.is_empty()).then_some(tool_calls),
                tool_result: None,
            },
            finish_reason: response_json
                .get("stop_reason")
                .and_then(Value::as_str)
                .map(normalize_finish_reason),
        }],
        usage: Some(Usage {
            input_tokens,
            output_tokens,
            cached_tokens: (cached_tokens > 0).then_some(cached_tokens),
            total_tokens: Some(input_tokens + output_tokens),
        }),
    })
}

fn normalize_finish_reason(reason: &str) -> String {
    match reason {
        "tool_use" => "tool_calls".to_string(),
        other => other.to_string(),
    }
}

fn streaming_response_from_chat_response(response: ChatResponse) -> ProviderStreamingResponse {
    let mut events = Vec::new();
    if let Some(choice) = response.choices.first() {
        if !choice.message.content.is_empty() {
            events.push(StreamEvent::TextDelta {
                delta: choice.message.content.clone(),
            });
        }

        if let Some(tool_calls) = &choice.message.tool_calls {
            for tool_call in tool_calls {
                events.push(StreamEvent::ToolCall {
                    tool_call: ToolCall {
                        id: tool_call.id.clone(),
                        name: tool_call.name.clone(),
                        arguments: tool_call.arguments.clone(),
                    },
                });
            }
        }
    }

    if let Some(usage) = response.usage {
        events.push(StreamEvent::Usage { usage });
    }
    events.push(StreamEvent::Done);
    ProviderStreamingResponse::new(events)
}

#[cfg(test)]
#[path = "anthropic_tests.rs"]
mod tests;
