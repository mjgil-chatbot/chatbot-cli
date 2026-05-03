use super::*;

#[tokio::test]
async fn nanogpt_retries_malformed_tool_calls_without_publishing_failed_text() {
    use std::sync::Mutex;
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let mut requests = Vec::new();
        for reply in [
            r#"data: {"choices":[{"delta":{"content":"Discard this attempt"}}]}

data: {"error":{"code":"malformed_tool_call","message":"Upstream emitted malformed tool call data"}}

"#,
            r#"data: {"choices":[{"delta":{"content":"Reading the file"}}]}

data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call-1","function":{"name":"ReadFile","arguments":"{\"path\":"}}]}}]}

data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"fixture.txt\"}"}}]},"finish_reason":"tool_calls"}]}

data: [DONE]

"#,
        ] {
            let (socket, _) = listener.accept().await.unwrap();
            let mut stream = BufReader::new(socket);
            let mut headers = (&mut stream).lines();
            let mut content_length = None;
            while let Some(header) = headers.next_line().await.unwrap() {
                if header.is_empty() {
                    break;
                }
                if let Some(value) = header.strip_prefix("content-length:") {
                    content_length = Some(value.trim().parse().unwrap());
                }
            }
            let mut body = vec![0; content_length.unwrap()];
            headers.into_inner().read_exact(&mut body).await.unwrap();
            requests.push(body);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
            stream.write_all(response.as_bytes()).await.unwrap();
        }
        assert_eq!(requests[0], requests[1]);
    });

    let seen = Arc::new(Mutex::new(String::new()));
    let stream_seen = seen.clone();
    let mut provider = OpenAiCompatibleProvider::new(
        "fixture-key".into(),
        format!("http://api.nano-gpt.com:{}/api/v1", address.port()),
    )
    .with_text_observer(Arc::new(move |text| {
        stream_seen.lock().unwrap().push_str(text)
    }));
    provider.client = Client::builder()
        .no_proxy()
        .resolve("api.nano-gpt.com", address)
        .build()
        .unwrap();
    let response = tokio::time::timeout(
        Duration::from_secs(5),
        provider.chat(ChatRequest {
            model: "fixture-model".into(),
            messages: vec![],
            temperature: None,
            max_tokens: None,
            tools: Some(vec![]),
        }),
    )
    .await
    .unwrap()
    .unwrap();
    let message = &response.choices[0].message;
    assert_eq!(message.content, "Reading the file");
    assert_eq!(*seen.lock().unwrap(), message.content);
    assert_eq!(
        message.tool_calls.as_ref().unwrap()[0].arguments,
        json!({"path":"fixture.txt"})
    );
    server.await.unwrap();
}

#[tokio::test]
async fn live_chat_emits_text_before_end_and_joins_tool_arguments() {
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(String::new()));
    let server_seen = seen.clone();
    let (first_delta, first_delta_received) = tokio::sync::oneshot::channel();
    let first_delta = Mutex::new(Some(first_delta));
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = vec![0; 4096];
        socket.read(&mut request).await.unwrap();
        socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Reading \"}}]}\r\n\r\n").await.unwrap();
        tokio::time::timeout(Duration::from_secs(2), first_delta_received)
            .await
            .expect("text must arrive before the stream closes")
            .unwrap();
        assert_eq!(*server_seen.lock().unwrap(), "Reading ");
        socket.write_all(br#"data: {"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"id":"run-1","function":{"name":"read_file","arguments":"{\"path\":"}}]}}]}

data: {"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"fixture.txt\"}"}}]},"finish_reason":"tool_calls"}]}

data: {"choices":[],"usage":{"prompt_tokens":7,"completion_tokens":3}}

data: [DONE]

"#).await.unwrap();
    });
    let stream_seen = seen.clone();
    let provider = OpenAiCompatibleProvider::new("key".into(), url).with_text_observer(Arc::new(
        move |text| {
            stream_seen.lock().unwrap().push_str(text);
            first_delta
                .lock()
                .unwrap()
                .take()
                .unwrap()
                .send(())
                .unwrap();
        },
    ));
    let response = provider
        .chat(ChatRequest {
            model: "auto".into(),
            messages: vec![],
            temperature: None,
            max_tokens: None,
            tools: None,
        })
        .await
        .unwrap();
    let choice = &response.choices[0];
    assert_eq!(choice.message.content, "Reading ");
    assert_eq!(
        choice.message.tool_calls.as_ref().unwrap()[0].arguments,
        json!({"path":"fixture.txt"})
    );
    assert_eq!(response.usage.unwrap().total_tokens, Some(10));
    server.await.unwrap();
}
use serde_json::json;

#[test]
fn test_openai_compatible_provider_name() {
    let provider = OpenAiCompatibleProvider::new(
        "sk-test".to_string(),
        "https://api.example.com/v1".to_string(),
    );
    assert_eq!(provider.provider_name(), "openai-compatible");
}

#[tokio::test]
async fn test_count_tokens() {
    let provider = OpenAiCompatibleProvider::new(
        "sk-test".to_string(),
        "https://api.example.com/v1".to_string(),
    );
    let count = provider.count_tokens("hello world test").await.unwrap();
    assert_eq!(count, 3);
}

#[tokio::test]
async fn chat_retries_when_connection_closes_before_response() {
    assert_chat_retries(None, None).await;
}

#[tokio::test]
async fn chat_retries_after_bad_gateway() {
    assert_chat_retries(
        Some("HTTP/1.1 502 Bad Gateway\r\nContent-Length: 20\r\nConnection: close\r\n\r\n<html>gateway</html>"),
        None,
    )
    .await;
}

#[tokio::test]
async fn nvidia_chat_retries_429_after_retry_after() {
    let path =
        std::env::temp_dir().join(format!("chatbot-nvidia-retry-{}.json", std::process::id()));
    let started = std::time::Instant::now();
    assert_chat_retries(
        Some("HTTP/1.1 429 Too Many Requests\r\nRetry-After: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
        Some(NvidiaRateLimit::for_test(path.clone(), 0, 1)),
    )
    .await;
    assert!(started.elapsed() >= Duration::from_secs(1));
    std::fs::remove_file(path.with_added_extension("lock")).unwrap();
    std::fs::remove_file(path).unwrap();
}

async fn assert_chat_retries(
    first_response: Option<&'static str>,
    nvidia_rate_limit: Option<NvidiaRateLimit>,
) {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let mut requests = Vec::new();
        for request_number in 1..=2 {
            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = BufReader::new(stream);
            let mut headers = (&mut stream).lines();
            assert_eq!(
                headers.next_line().await.unwrap().as_deref(),
                Some("POST /v1/chat/completions HTTP/1.1")
            );
            let mut content_length = None;
            while let Some(header) = headers.next_line().await.unwrap() {
                if header.is_empty() {
                    break;
                }
                if let Some(value) = header.strip_prefix("content-length:") {
                    content_length = Some(value.trim().parse().unwrap());
                }
            }
            let mut body = vec![0; content_length.unwrap()];
            headers.into_inner().read_exact(&mut body).await.unwrap();
            requests.push(body);

            if request_number == 1 {
                if let Some(response) = first_response {
                    stream.write_all(response.as_bytes()).await.unwrap();
                }
            } else {
                let body = r#"{"choices":[{"message":{"content":"Recovered"}}]}"#;
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).await.unwrap();
            }
        }
        assert_eq!(requests[0], requests[1]);
        let body: Value = serde_json::from_slice(&requests[0]).unwrap();
        assert_eq!(body, json!({"model": "test-model", "messages": []}));
    });

    let mut provider = OpenAiCompatibleProvider::new("test-key".to_string(), base_url);
    provider.nvidia_rate_limit = nvidia_rate_limit;
    let request = ChatRequest {
        model: "test-model".to_string(),
        messages: vec![],
        temperature: None,
        max_tokens: None,
        tools: None,
    };
    let response = tokio::time::timeout(Duration::from_secs(5), provider.chat(request))
        .await
        .expect("chat should finish within the test timeout")
        .expect("chat should recover from the first failed request");
    assert_eq!(response.choices[0].message.content, "Recovered");
    server.await.unwrap();
}

#[test]
fn parse_response_tool_calls_decodes_function_arguments() {
    let parsed = parse_response_tool_calls(Some(&json!([
        {
            "id": "call_123",
            "function": {
                "name": "read_file",
                "arguments": "{\"path\":\"/tmp/demo.txt\"}"
            }
        }
    ])))
    .expect("tool calls should parse");

    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, "call_123");
    assert_eq!(parsed[0].name, "read_file");
    assert_eq!(parsed[0].arguments, json!({"path": "/tmp/demo.txt"}));
}

#[test]
fn parse_response_tool_calls_preserves_plain_string_arguments() {
    let parsed = parse_response_tool_calls(Some(&json!([
        {
            "id": "call_456",
            "function": {
                "name": "shell",
                "arguments": "pwd"
            }
        }
    ])))
    .expect("tool calls should parse");

    assert_eq!(parsed[0].arguments, Value::String("pwd".to_string()));
}

#[test]
fn request_messages_json_maps_openai_tool_conversation_shape() {
    let messages = vec![
        ChatMessage {
            role: "assistant".to_string(),
            content: String::new(),
            name: None,
            tool_calls: Some(vec![ToolCallSpec {
                id: "call_123".to_string(),
                name: "ReadFile".to_string(),
                arguments: json!({"path": "README.md"}),
            }]),
            tool_result: None,
        },
        ChatMessage {
            role: "tool".to_string(),
            content: "contents".to_string(),
            name: Some("ReadFile".to_string()),
            tool_calls: None,
            tool_result: Some(chatbot_provider_api::ToolResultSpec {
                tool_call_id: "call_123".to_string(),
                content: "contents".to_string(),
                is_error: Some(false),
            }),
        },
    ];

    let mapped = request_messages_json(&messages);
    assert_eq!(
        mapped[0],
        json!({
            "role": "assistant",
            "content": "",
            "tool_calls": [
                {
                    "id": "call_123",
                    "type": "function",
                    "function": {
                        "name": "ReadFile",
                        "arguments": "{\"path\":\"README.md\"}"
                    }
                }
            ]
        })
    );
    assert_eq!(
        mapped[1],
        json!({
            "role": "tool",
            "content": "contents",
            "name": "ReadFile",
            "tool_call_id": "call_123"
        })
    );
}

#[test]
fn extract_error_message_parses_pioneer_card_verification_error() {
    let body = r#"{"detail":{"code":"card_verification_required","message":"To get started with Pioneer, activate the Hobby plan for $5 at https://agent.pioneer.ai/billing. This is a one-time payment that unlocks inference credits.","billing_url":"https://agent.pioneer.ai/billing"}}"#;
    let result = extract_error_message(body);
    assert!(result.is_some());
    let msg = result.unwrap();
    assert!(msg.contains("card_verification_required"));
    assert!(msg.contains("Hobby plan"));
}

#[test]
fn extract_error_message_handles_simple_error_detail() {
    let body = r#"{"detail":{"message":"Something went wrong"}}"#;
    let result = extract_error_message(body);
    assert_eq!(result, Some("Something went wrong".to_string()));
}

#[test]
fn extract_error_message_handles_openrouter_object_error() {
    let body = r#"{"error":{"code":429,"message":"Temporarily rate limited"}}"#;
    assert_eq!(
        extract_error_message(body).as_deref(),
        Some("429: Temporarily rate limited")
    );
}

#[test]
fn completion_choice_rejects_error_payloads_and_empty_choices() {
    let error = json!({
        "error": {"code": 429, "message": "Temporarily rate limited"},
        "choices": []
    });
    assert!(matches!(
        first_completion_choice(&error),
        Err(ProviderError::Transport(message)) if message == "429: Temporarily rate limited"
    ));
    assert!(matches!(
        first_completion_choice(&json!({"choices": []})),
        Err(ProviderError::Adapter(message)) if message == "Provider returned no choices"
    ));

    let success = json!({"error": null, "choices": [{"message": {"content": "Hello"}}]});
    assert_eq!(
        first_completion_choice(&success).unwrap()["message"]["content"],
        "Hello"
    );
}

#[test]
fn extract_error_message_handles_top_level_error() {
    let body = r#"{"error":"Invalid API key"}"#;
    let result = extract_error_message(body);
    assert_eq!(result, Some("Invalid API key".to_string()));
}

#[test]
fn extract_error_message_handles_top_level_message() {
    let body = r#"{"message":"Rate limit exceeded"}"#;
    let result = extract_error_message(body);
    assert_eq!(result, Some("Rate limit exceeded".to_string()));
}

#[test]
fn extract_error_message_returns_none_for_invalid_json() {
    let body = "not valid json";
    let result = extract_error_message(body);
    assert_eq!(result, None);
}

#[test]
fn extract_error_message_returns_none_for_empty_body() {
    let body = "";
    let result = extract_error_message(body);
    assert_eq!(result, None);
}
