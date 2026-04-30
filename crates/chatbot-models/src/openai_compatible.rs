use async_trait::async_trait;
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use crate::{nvidia_rate_limit::NvidiaRateLimit, provider::ModelProvider};
use chatbot_provider_api::stream::{StreamEvent, StreamingResponse, ToolCall};
use chatbot_provider_api::{
    adapter::{ChatMessage, ChatResponse, Choice, ToolCallSpec},
    ChatRequest, ProviderError, Usage,
};

#[path = "openai_live_stream.rs"]
mod live_stream;

pub type TextObserver = Arc<dyn Fn(&str) + Send + Sync>;

const MALFORMED_TOOL_CALL: &str = "malformed_tool_call";

pub fn is_nanogpt_endpoint(base_url: &str) -> bool {
    reqwest::Url::parse(base_url).is_ok_and(|url| url.host_str() == Some("api.nano-gpt.com"))
}

pub struct OpenAiCompatibleProvider {
    client: Client,
    base_url: String,
    api_key: String,
    headers: HashMap<String, String>,
    text_observer: Option<TextObserver>,
    nvidia_rate_limit: Option<NvidiaRateLimit>,
}

impl OpenAiCompatibleProvider {
    pub fn new(api_key: String, base_url: String) -> Self {
        let nvidia_rate_limit = NvidiaRateLimit::for_base_url(&base_url);
        Self {
            client: Client::new(),
            base_url,
            api_key,
            headers: HashMap::new(),
            text_observer: None,
            nvidia_rate_limit,
        }
    }

    pub fn with_headers(mut self, headers: HashMap<String, String>) -> Self {
        self.headers = headers;
        self
    }

    pub fn with_text_observer(mut self, observer: TextObserver) -> Self {
        self.text_observer = Some(observer);
        self
    }

    pub fn with_timeout(mut self, timeout_secs: u64) -> Self {
        self.client = Client::builder()
            .timeout(std::time::Duration::from_secs(timeout_secs))
            .build()
            .unwrap_or_else(|_| Client::new());
        self
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn api_key(&self) -> &str {
        &self.api_key
    }

    async fn chat_once(
        &self,
        request: &ChatRequest,
        observer: Option<&TextObserver>,
        validate_tools: bool,
    ) -> Result<ChatResponse, ProviderError> {
        let stream = observer.is_some();
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));

        let mut req_builder = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json");

        for (key, value) in &self.headers {
            req_builder = req_builder.header(key, value);
        }

        if stream {
            req_builder = req_builder.header("Accept", "text/event-stream");
        }
        let body = chat_request_body(request, stream);

        let response =
            send_chat_request(req_builder.json(&body), self.nvidia_rate_limit.as_ref()).await?;

        if !response.status().is_success() {
            let status = response.status();
            if status.as_u16() == 401 {
                return Err(ProviderError::Auth("Invalid API key".to_string()));
            }
            if status.as_u16() == 429 {
                return Err(rate_limit_error_from_response(response).await);
            }
            let body = response.text().await.unwrap_or_default();
            if validate_tools {
                if let Some(message) =
                    extract_error_message(&body).filter(|message| is_malformed_tool_call(message))
                {
                    return Err(ProviderError::Transport(message));
                }
            }
            return Err(ProviderError::Transport(format!(
                "HTTP error: {} - body: {}",
                status, body
            )));
        }

        if let Some(observer) = observer {
            return live_stream::read(response, request.model.clone(), observer, validate_tools)
                .await;
        }

        let response_json: Value = response
            .json()
            .await
            .map_err(|e| ProviderError::Adapter(e.to_string()))?;

        let choice = first_completion_choice(&response_json)?;
        let message_content = choice["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let tool_calls = parse_response_tool_calls(choice["message"].get("tool_calls"));

        let id = response_json["id"]
            .as_str()
            .unwrap_or("chatcmpl-unknown")
            .to_string();
        let model = response_json["model"]
            .as_str()
            .unwrap_or(&request.model)
            .to_string();

        let input_tokens = response_json["usage"]["prompt_tokens"]
            .as_u64()
            .unwrap_or(0) as usize;
        let output_tokens = response_json["usage"]["completion_tokens"]
            .as_u64()
            .unwrap_or(0) as usize;

        Ok(ChatResponse {
            id,
            model,
            choices: vec![Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".to_string(),
                    content: message_content,
                    name: None,
                    tool_calls,
                    tool_result: None,
                },
                finish_reason: choice["finish_reason"].as_str().map(String::from),
            }],
            usage: Some(Usage {
                input_tokens,
                output_tokens,
                cached_tokens: None,
                total_tokens: Some(input_tokens + output_tokens),
            }),
        })
    }
}

fn is_malformed_tool_call(message: &str) -> bool {
    message == MALFORMED_TOOL_CALL
        || message
            .split_once(':')
            .is_some_and(|(code, _)| code == MALFORMED_TOOL_CALL)
}

#[async_trait]
impl ModelProvider for OpenAiCompatibleProvider {
    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        let observer = self.text_observer.as_ref();
        if !is_nanogpt_endpoint(&self.base_url) || request.tools.is_none() {
            return self.chat_once(&request, observer, false).await;
        }

        // Publish text only after validating this completion, so a retry
        // cannot leave partial text or execute a tool from the failed attempt.
        let quiet: TextObserver = Arc::new(|_| {});
        let attempt_observer = observer.map(|_| &quiet);
        let result = self.chat_once(&request, attempt_observer, true).await;
        let completion = match result {
            Err(ProviderError::Transport(message)) if is_malformed_tool_call(&message) => {
                self.chat_once(&request, attempt_observer, true).await?
            }
            result => result?,
        };
        if let Some(observer) = observer {
            let content = &completion.choices[0].message.content;
            if !content.is_empty() {
                observer(content);
            }
        }
        Ok(completion)
    }

    async fn streaming_chat(
        &self,
        request: ChatRequest,
    ) -> Result<StreamingResponse, ProviderError> {
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));

        let mut req_builder = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .header("Accept", "text/event-stream");

        for (key, value) in &self.headers {
            req_builder = req_builder.header(key, value);
        }

        let body = chat_request_body(&request, true);

        let response =
            send_chat_request(req_builder.json(&body), self.nvidia_rate_limit.as_ref()).await?;

        if !response.status().is_success() {
            let status = response.status();
            if status.as_u16() == 401 {
                return Err(ProviderError::Auth("Invalid API key".to_string()));
            }
            if status.as_u16() == 429 {
                return Err(rate_limit_error_from_response(response).await);
            }
            let body = response.text().await.unwrap_or_default();
            let message =
                extract_error_message(&body).unwrap_or_else(|| format!("HTTP error: {}", status));
            return Err(ProviderError::Transport(message));
        }

        // Parse SSE stream
        let mut events = Vec::new();
        let mut text_buffer = String::new();

        let body = response.bytes().await.map_err(|e| {
            ProviderError::Adapter(format!("Failed to read streaming response: {}", e))
        })?;

        let body_str = String::from_utf8_lossy(&body);
        for line in body_str.lines() {
            if !line.starts_with("data:") {
                continue;
            }
            let data = line.trim_start_matches("data:").trim();
            if data.is_empty() || data == "[DONE]" {
                continue;
            }

            let json: serde_json::Value = match serde_json::from_str(data) {
                Ok(v) => v,
                Err(_) => continue,
            };

            // Handle chat completion chunk
            if json.get("object").and_then(|v| v.as_str()) == Some("chat.completion.chunk") {
                if let Some(choices) = json.get("choices").and_then(|v| v.as_array()) {
                    for choice in choices {
                        if let Some(delta) = choice.get("delta").and_then(|v| v.as_object()) {
                            // Text delta
                            if let Some(content) = delta.get("content").and_then(|v| v.as_str()) {
                                text_buffer.push_str(content);
                            }

                            // Tool calls
                            if let Some(tool_calls) =
                                delta.get("tool_calls").and_then(|v| v.as_array())
                            {
                                for tool_call in tool_calls {
                                    if let Some(id) = tool_call.get("id").and_then(|v| v.as_str()) {
                                        if let Some(name) = tool_call
                                            .get("function")
                                            .and_then(|v| v.get("name"))
                                            .and_then(|v| v.as_str())
                                        {
                                            if let Some(arguments) = tool_call
                                                .get("function")
                                                .and_then(|v| v.get("arguments"))
                                                .and_then(|v| v.as_str())
                                            {
                                                // Flush text buffer first
                                                if !text_buffer.is_empty() {
                                                    events.push(StreamEvent::TextDelta {
                                                        delta: text_buffer.clone(),
                                                    });
                                                    text_buffer.clear();
                                                }

                                                events.push(StreamEvent::ToolCall {
                                                    tool_call: ToolCall {
                                                        id: id.to_string(),
                                                        name: name.to_string(),
                                                        arguments: serde_json::json!(arguments),
                                                    },
                                                });
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Check for finish
                        if let Some(finish_reason) =
                            choice.get("finish_reason").and_then(|v| v.as_str())
                        {
                            if finish_reason != "null" {
                                // Flush any remaining text
                                if !text_buffer.is_empty() {
                                    events.push(StreamEvent::TextDelta {
                                        delta: text_buffer.clone(),
                                    });
                                    text_buffer.clear();
                                }

                                // Get usage if present
                                if let Some(usage_obj) =
                                    json.get("usage").and_then(|v| v.as_object())
                                {
                                    let input_tokens = usage_obj
                                        .get("prompt_tokens")
                                        .and_then(|v| v.as_u64())
                                        .unwrap_or(0)
                                        as usize;
                                    let output_tokens = usage_obj
                                        .get("completion_tokens")
                                        .and_then(|v| v.as_u64())
                                        .unwrap_or(0)
                                        as usize;
                                    events.push(StreamEvent::Usage {
                                        usage: Usage {
                                            input_tokens,
                                            output_tokens,
                                            cached_tokens: None,
                                            total_tokens: Some(input_tokens + output_tokens),
                                        },
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        // Flush remaining text
        if !text_buffer.is_empty() {
            events.push(StreamEvent::TextDelta { delta: text_buffer });
        }

        events.push(StreamEvent::Done);

        Ok(StreamingResponse::new(events))
    }

    async fn count_tokens(&self, text: &str) -> Result<usize, ProviderError> {
        Ok(text.split_whitespace().count())
    }

    fn provider_name(&self) -> &str {
        "openai-compatible"
    }

    fn supports_structured_output(&self) -> bool {
        true
    }

    fn supports_streaming(&self) -> bool {
        true
    }

    fn supports_tool_calls(&self) -> bool {
        true
    }
}

async fn rate_limit_error_from_response(response: Response) -> ProviderError {
    let retry_after_ms = response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|secs| secs.saturating_mul(1000));
    let reset_ms = response
        .headers()
        .get("x-ratelimit-reset")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<i64>().ok());
    let body = response.text().await.unwrap_or_default();
    let detail = extract_error_message(&body).or_else(|| {
        let trimmed = body.trim();
        (!trimmed.is_empty()).then(|| trimmed.chars().take(240).collect())
    });

    let mut msg = match detail {
        Some(d) if d.to_ascii_lowercase().contains("rate limit") => d,
        Some(d) => format!("Rate limit exceeded: {d}"),
        None => "Rate limit exceeded".to_string(),
    };
    if let Some(ms) = retry_after_ms {
        msg.push_str(&format!(" [retry_after_ms={ms}]"));
    }
    if let Some(ms) = reset_ms {
        msg.push_str(&format!(" [reset_ms={ms}]"));
    }
    ProviderError::Transport(msg)
}

async fn send_chat_request(
    mut request: RequestBuilder,
    nvidia: Option<&NvidiaRateLimit>,
) -> Result<Response, ProviderError> {
    let mut retried_transport = false;
    let mut rate_retries = 0;
    loop {
        if let Some(limits) = nvidia {
            limits.wait_for_request().await?;
        }
        let retry = request.try_clone();
        let result = request.send().await;
        let delay = match (&result, nvidia) {
            (Ok(response), Some(limits)) if response.status() == StatusCode::TOO_MANY_REQUESTS => {
                let delay = limits.record_throttle(response, rate_retries).await?;
                rate_retries += u32::from(delay.is_some());
                delay
            }
            (Ok(response), _)
                if !retried_transport && response.status() == StatusCode::BAD_GATEWAY =>
            {
                retried_transport = true;
                Some(Duration::from_millis(250))
            }
            (Err(error), _) if !retried_transport && error.is_request() && !error.is_timeout() => {
                retried_transport = true;
                Some(Duration::from_millis(250))
            }
            _ => None,
        };
        if let (Some(next), Some(delay)) = (retry, delay) {
            tokio::time::sleep(delay).await;
            request = next;
            continue;
        }
        return result.map_err(|error| {
            ProviderError::Adapter(format!("{:#}", anyhow::Error::new(error.without_url())))
        });
    }
}

fn extract_error_message(body: &str) -> Option<String> {
    let json: Value = serde_json::from_str(body).ok()?;
    extract_error_message_from_value(&json)
}

fn extract_error_message_from_value(json: &Value) -> Option<String> {
    if let Some(detail) = json.get("detail").and_then(|v| v.as_object()) {
        if let Some(code) = detail.get("code").and_then(|v| v.as_str()) {
            let message = detail
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown error");
            return Some(format!("{}: {}", code, message));
        }
        if let Some(msg) = detail.get("message").and_then(|v| v.as_str()) {
            return Some(msg.to_string());
        }
    }

    if let Some(error) = json.get("error").and_then(Value::as_object) {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Unknown error");
        return Some(match error.get("code") {
            Some(Value::String(code)) => format!("{code}: {message}"),
            Some(Value::Number(code)) => format!("{code}: {message}"),
            _ => message.to_string(),
        });
    }
    if let Some(msg) = json.get("error").and_then(|v| v.as_str()) {
        return Some(msg.to_string());
    }
    if let Some(msg) = json.get("message").and_then(|v| v.as_str()) {
        return Some(msg.to_string());
    }
    None
}

fn first_completion_choice(response: &Value) -> Result<&Value, ProviderError> {
    if let Some(error) = response.get("error").filter(|error| !error.is_null()) {
        let message =
            extract_error_message_from_value(response).unwrap_or_else(|| error.to_string());
        return Err(ProviderError::Transport(message));
    }
    response
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .ok_or_else(|| ProviderError::Adapter("Provider returned no choices".to_string()))
}

fn parse_response_tool_calls(tool_calls: Option<&Value>) -> Option<Vec<ToolCallSpec>> {
    let tool_calls = tool_calls?.as_array()?;
    let parsed = tool_calls
        .iter()
        .filter_map(|tool_call| {
            let id = tool_call.get("id")?.as_str()?.to_string();
            let function = tool_call.get("function")?;
            let name = function.get("name")?.as_str()?.to_string();
            Some(ToolCallSpec {
                id,
                name,
                arguments: parse_tool_arguments(function.get("arguments")),
            })
        })
        .collect::<Vec<_>>();
    (!parsed.is_empty()).then_some(parsed)
}

fn chat_request_body(request: &ChatRequest, stream: bool) -> Value {
    let mut body = json!({
        "model": request.model,
        "messages": request_messages_json(&request.messages),
        "temperature": request.temperature,
        "max_tokens": request.max_tokens,
        "tools": request.tools.as_ref().map(|tools| {
            tools.iter().map(|tool| {
                json!({
                    "type": "function",
                    "function": {
                        "name": tool.name,
                        "description": tool.description,
                        "parameters": tool.input_schema
                    }
                })
            }).collect::<Vec<_>>()
        })
    });
    // Some compatible APIs reject null sampling parameters.
    let fields = body
        .as_object_mut()
        .expect("chat request body is an object");
    fields.retain(|_, value| !value.is_null());
    if stream {
        fields.insert("stream".to_string(), Value::Bool(true));
    }
    body
}

fn request_messages_json(messages: &[ChatMessage]) -> Vec<Value> {
    messages.iter().map(request_message_json).collect()
}

fn request_message_json(message: &ChatMessage) -> Value {
    let mut object = serde_json::Map::from_iter([
        ("role".to_string(), Value::String(message.role.clone())),
        (
            "content".to_string(),
            Value::String(message.content.clone()),
        ),
    ]);

    if let Some(name) = &message.name {
        object.insert("name".to_string(), Value::String(name.clone()));
    }

    if let Some(tool_calls) = &message.tool_calls {
        object.insert(
            "tool_calls".to_string(),
            Value::Array(
                tool_calls
                    .iter()
                    .map(|tool_call| {
                        json!({
                            "id": tool_call.id,
                            "type": "function",
                            "function": {
                                "name": tool_call.name,
                                "arguments": serialize_tool_arguments(&tool_call.arguments),
                            }
                        })
                    })
                    .collect(),
            ),
        );
    }

    if let Some(tool_result) = &message.tool_result {
        object.insert(
            "tool_call_id".to_string(),
            Value::String(tool_result.tool_call_id.clone()),
        );
    }

    Value::Object(object)
}

fn serialize_tool_arguments(arguments: &Value) -> String {
    match arguments {
        Value::String(text) => text.clone(),
        _ => serde_json::to_string(arguments).unwrap_or_else(|_| "null".to_string()),
    }
}

fn parse_tool_arguments(arguments: Option<&Value>) -> Value {
    match arguments {
        Some(Value::String(text)) => {
            serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.clone()))
        }
        Some(value) => value.clone(),
        None => Value::Null,
    }
}

#[cfg(test)]
mod tests;
