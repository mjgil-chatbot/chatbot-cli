use std::collections::BTreeMap;

use chatbot_provider_api::{
    adapter::{ChatMessage, ChatResponse, Choice, ToolCallSpec},
    ProviderError, Usage,
};
use reqwest::Response;
use serde_json::Value;

use super::{
    extract_error_message_from_value, parse_tool_arguments, TextObserver, MALFORMED_TOOL_CALL,
};

#[derive(Default)]
struct ToolCall {
    id: String,
    name: String,
    arguments: String,
}

#[derive(Default)]
struct Completion {
    id: String,
    model: String,
    content: String,
    finish_reason: Option<String>,
    tool_calls: BTreeMap<u64, ToolCall>,
    usage: Option<Usage>,
}

pub(super) async fn read(
    mut response: Response,
    model: String,
    observer: &TextObserver,
    validate_tools: bool,
) -> Result<ChatResponse, ProviderError> {
    let mut completion = Completion {
        model,
        ..Default::default()
    };
    let mut pending = Vec::new();

    while let Some(bytes) = response
        .chunk()
        .await
        .map_err(|err| ProviderError::Transport(err.to_string()))?
    {
        pending.extend_from_slice(&bytes);
        let mut consumed = 0;
        for line in pending.split_inclusive(|byte| *byte == b'\n') {
            if !line.ends_with(b"\n") {
                break;
            }
            consumed += line.len();
            if completion.read_line(line, observer)? {
                return completion.finish(validate_tools);
            }
        }
        pending.drain(..consumed);
    }

    let done = completion.read_line(&pending, observer)?;
    if !done && completion.finish_reason.is_none() {
        return Err(ProviderError::Transport(
            "OpenAI-compatible stream ended before its completion event".into(),
        ));
    }
    completion.finish(validate_tools)
}

impl Completion {
    fn read_line(&mut self, line: &[u8], observer: &TextObserver) -> Result<bool, ProviderError> {
        let Some(data) = line.strip_prefix(b"data:") else {
            return Ok(false);
        };
        let data = std::str::from_utf8(data)
            .map_err(|err| ProviderError::Adapter(err.to_string()))?
            .trim();
        if data == "[DONE]" {
            return Ok(true);
        }
        if data.is_empty() {
            return Ok(false);
        }
        let chunk: Value =
            serde_json::from_str(data).map_err(|err| ProviderError::Adapter(err.to_string()))?;
        if let Some(message) = extract_error_message_from_value(&chunk) {
            return Err(ProviderError::Transport(message));
        }
        if let Some(id) = chunk["id"].as_str() {
            self.id = id.into();
        }
        if let Some(model) = chunk["model"].as_str() {
            self.model = model.into();
        }
        if let Some(usage) = chunk["usage"].as_object() {
            let input = usage
                .get("prompt_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let output = usage
                .get("completion_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            self.usage = Some(Usage {
                input_tokens: input,
                output_tokens: output,
                cached_tokens: None,
                total_tokens: Some(input + output),
            });
        }
        if let Some(choice) = chunk["choices"].get(0) {
            self.read_choice(choice, observer);
        }
        Ok(false)
    }

    fn read_choice(&mut self, choice: &Value, observer: &TextObserver) {
        if let Some(reason) = choice["finish_reason"].as_str() {
            self.finish_reason = Some(reason.into());
        }
        let delta = &choice["delta"];
        if let Some(content) = delta["content"].as_str().filter(|text| !text.is_empty()) {
            self.content.push_str(content);
            observer(content);
        }
        if let Some(calls) = delta["tool_calls"].as_array() {
            for (index, fragment) in calls.iter().enumerate() {
                let call = self
                    .tool_calls
                    .entry(fragment["index"].as_u64().unwrap_or(index as u64))
                    .or_default();
                if let Some(id) = fragment["id"].as_str() {
                    call.id = id.into();
                }
                let function = &fragment["function"];
                if let Some(name) = function["name"].as_str() {
                    call.name = name.into();
                }
                if let Some(arguments) = function["arguments"].as_str() {
                    call.arguments.push_str(arguments);
                }
            }
        }
    }

    fn finish(self, validate_tools: bool) -> Result<ChatResponse, ProviderError> {
        let calls = self
            .tool_calls
            .into_values()
            .map(|call| {
                let incomplete = call.id.is_empty() || call.name.is_empty();
                let arguments = parse_tool_arguments(Some(&Value::String(call.arguments)));
                if validate_tools && (incomplete || !arguments.is_object()) {
                    return Err(ProviderError::Transport(MALFORMED_TOOL_CALL.into()));
                }
                if incomplete {
                    return Err(ProviderError::Adapter(
                        "Incomplete streaming tool call".into(),
                    ));
                }
                Ok(ToolCallSpec {
                    id: call.id,
                    name: call.name,
                    arguments,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if self.content.is_empty() && calls.is_empty() && self.finish_reason.is_none() {
            return Err(ProviderError::Adapter(
                "OpenAI-compatible stream returned no completion".into(),
            ));
        }
        Ok(ChatResponse {
            id: self.id,
            model: self.model,
            choices: vec![Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".into(),
                    content: self.content,
                    name: None,
                    tool_calls: (!calls.is_empty()).then_some(calls),
                    tool_result: None,
                },
                finish_reason: self.finish_reason,
            }],
            usage: self.usage,
        })
    }
}
