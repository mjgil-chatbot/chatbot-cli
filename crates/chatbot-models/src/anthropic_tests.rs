use super::*;

fn request_body(
    request: &ChatRequest,
    turns: &HashMap<String, Value>,
    effort: Option<&str>,
) -> Value {
    build_request_body(request, turns, effort, is_minimax_model(&request.model))
}

#[test]
fn routes_retired_minimax_ids_to_flash_with_the_selected_effort() {
    for model in [
        "MiniMax-M2.5",
        "MiniMax-M2.5-highspeed",
        "MiniMax-M2.7",
        "MiniMax-M2.7-highspeed",
    ] {
        let request = ChatRequest {
            model: model.into(),
            messages: Vec::new(),
            temperature: None,
            max_tokens: None,
            tools: None,
        };
        let body = request_body(&request, &HashMap::new(), Some("low"));
        assert_eq!(body["model"], "MiniMax-M3.1-Flash");
        assert_eq!(body["output_config"]["effort"], "low");
    }
}

#[test]
fn minimax_bounds_tool_results_at_the_wire_boundary() {
    let original = format!("head:{}:tail", "é".repeat(10_000));
    let message = ChatMessage {
        role: "tool".into(),
        content: String::new(),
        name: None,
        tool_calls: None,
        tool_result: Some(chatbot_provider_api::ToolResultSpec {
            tool_call_id: "call".into(),
            content: original.clone(),
            is_error: Some(true),
        }),
    };
    let mut request = ChatRequest {
        model: "MiniMax-M2.5".into(),
        messages: vec![message],
        temperature: None,
        max_tokens: None,
        tools: None,
    };
    let body = request_body(&request, &HashMap::new(), None);
    let block = &body["messages"][0]["content"][0];
    let output = block["content"].as_str().unwrap();
    assert!(output.len() <= 8192 && output.starts_with("head:") && output.ends_with(":tail"));
    assert!(output.contains("output omitted"));
    assert_eq!(block["tool_use_id"], "call");
    assert_eq!(block["is_error"], true);
    request.model = "claude".into();
    let body = request_body(&request, &HashMap::new(), None);
    assert_eq!(body["messages"][0]["content"][0]["content"], original);
    assert_eq!(
        request.messages[0].tool_result.as_ref().unwrap().content,
        original
    );
}

#[test]
fn test_anthropic_provider_name() {
    let provider = AnthropicProvider::new("sk-ant-test".to_string());
    assert_eq!(provider.provider_name(), "anthropic");
}

#[test]
fn test_anthropic_supports_streaming() {
    let provider = AnthropicProvider::new("sk-ant-test".to_string());
    assert!(provider.supports_streaming());
}

#[test]
fn test_anthropic_supports_tool_calls() {
    let provider = AnthropicProvider::new("sk-ant-test".to_string());
    assert!(provider.supports_tool_calls());
}

#[test]
fn test_anthropic_no_structured_output() {
    let provider = AnthropicProvider::new("sk-ant-test".to_string());
    assert!(!provider.supports_structured_output());
}

#[test]
fn test_with_base_url_normalizes_to_versioned_root() {
    let provider = AnthropicProvider::with_base_url_and_auth(
        "sk-ant-test".to_string(),
        "https://api.minimax.io/anthropic".to_string(),
        AuthHeader::XApiKey,
    );
    assert_eq!(provider.base_url, "https://api.minimax.io/anthropic/v1");
    assert_eq!(
        provider.messages_url(),
        "https://api.minimax.io/anthropic/v1/messages"
    );
}

#[test]
fn test_with_base_url_upgrades_legacy_minimax_root() {
    let provider = AnthropicProvider::with_base_url(
        "sk-ant-test".to_string(),
        "https://api.minimax.io/v1".to_string(),
    );
    assert_eq!(provider.base_url, "https://api.minimax.io/anthropic/v1");
}

#[test]
fn test_with_base_url_and_auth_uses_bearer_strategy() {
    let provider = AnthropicProvider::with_base_url_and_auth(
        "sk-ant-test".to_string(),
        "https://api.minimax.io/anthropic".to_string(),
        AuthHeader::AuthorizationBearer,
    );
    assert_eq!(provider.auth_header, AuthHeader::AuthorizationBearer);
    assert_eq!(provider.base_url, "https://api.minimax.io/anthropic/v1");
}

#[test]
fn build_request_body_maps_system_tools_and_tool_results() {
    let request = ChatRequest {
        model: "MiniMax-M2.7".to_string(),
        messages: vec![
            ChatMessage {
                role: "system".to_string(),
                content: "You are helpful.".to_string(),
                name: None,
                tool_calls: None,
                tool_result: None,
            },
            ChatMessage {
                role: "user".to_string(),
                content: "Read the config".to_string(),
                name: None,
                tool_calls: None,
                tool_result: None,
            },
            ChatMessage {
                role: "assistant".to_string(),
                content: String::new(),
                name: None,
                tool_calls: Some(vec![ToolCallSpec {
                    id: "tool-1".to_string(),
                    name: "ReadFile".to_string(),
                    arguments: json!({"path": "config.toml"}),
                }]),
                tool_result: None,
            },
            ChatMessage {
                role: "tool".to_string(),
                content: "name = \"demo\"".to_string(),
                name: Some("ReadFile".to_string()),
                tool_calls: None,
                tool_result: Some(chatbot_provider_api::ToolResultSpec {
                    tool_call_id: "tool-1".to_string(),
                    content: "name = \"demo\"".to_string(),
                    is_error: Some(false),
                }),
            },
        ],
        tools: Some(vec![ToolSpec {
            name: "ReadFile".to_string(),
            description: "Read a file".to_string(),
            input_schema: Some(json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"}
                },
                "required": ["path"]
            })),
        }]),
        temperature: Some(0.1),
        max_tokens: Some(1024),
    };

    let body = request_body(&request, &HashMap::new(), None);
    assert_eq!(body["system"], "You are helpful.");
    assert_eq!(body["messages"].as_array().unwrap().len(), 3);
    assert_eq!(body["messages"][0]["role"], "user");
    assert_eq!(body["messages"][0]["content"][0]["text"], "Read the config");
    assert_eq!(body["messages"][1]["role"], "assistant");
    assert_eq!(body["messages"][1]["content"][0]["type"], "tool_use");
    assert_eq!(body["messages"][2]["role"], "user");
    assert_eq!(body["messages"][2]["content"][0]["type"], "tool_result");
    assert_eq!(body["tools"].as_array().unwrap()[0]["name"], "ReadFile");
}

#[test]
fn minimax_tool_follow_up_preserves_original_content_and_effort() {
    let blocks = json!([
        {"type": "thinking", "thinking": "earlier reasoning", "signature": "signed"},
        {"type": "tool_use", "id": "tool-1", "name": "mcp__fixture__echo", "input": {}}
    ]);
    let response = parse_chat_response(&json!({"content": blocks}), "MiniMax-M3.1-Flash").unwrap();
    let request = ChatRequest {
        model: response.model,
        messages: vec![response.choices[0].message.clone()],
        tools: None,
        temperature: None,
        max_tokens: None,
    };
    let original = HashMap::from([("tool-1".to_string(), blocks.clone())]);

    let body = request_body(&request, &original, Some("xhigh"));
    assert_eq!(body["messages"][0]["content"], blocks);
    assert_eq!(body["output_config"]["effort"], "xhigh");
    let body = request_body(&request, &original, Some("none"));
    assert!(body.get("output_config").is_none());
}

#[test]
fn parse_chat_response_maps_text_tool_calls_and_usage() {
    let response = parse_chat_response(
        &json!({
            "id": "msg_123",
            "model": "MiniMax-M2.7",
            "content": [
                {"type": "thinking", "thinking": "internal"},
                {"type": "text", "text": "Hello"},
                {"type": "tool_use", "id": "tool-1", "name": "ReadFile", "input": {"path": "README.md"}}
            ],
            "stop_reason": "tool_use",
            "usage": {
                "input_tokens": 12,
                "output_tokens": 7,
                "cache_creation_input_tokens": 3,
                "cache_read_input_tokens": 2
            }
        }),
        "MiniMax-M2.7",
    )
    .expect("response should parse");

    assert_eq!(response.id, "msg_123");
    assert_eq!(response.choices[0].message.content, "Hello");
    assert_eq!(
        response.choices[0].finish_reason.as_deref(),
        Some("tool_calls")
    );
    let tool_calls = response.choices[0].message.tool_calls.as_ref().unwrap();
    assert_eq!(tool_calls[0].name, "ReadFile");
    assert_eq!(tool_calls[0].arguments, json!({"path": "README.md"}));
    let usage = response.usage.as_ref().unwrap();
    assert_eq!(usage.input_tokens, 12);
    assert_eq!(usage.output_tokens, 7);
    assert_eq!(usage.cached_tokens, Some(5));
}

#[test]
fn streaming_response_from_chat_response_emits_expected_events() {
    let response = ChatResponse {
        id: "msg_123".to_string(),
        model: "MiniMax-M2.7".to_string(),
        choices: vec![Choice {
            index: 0,
            message: ChatMessage {
                role: "assistant".to_string(),
                content: "Done".to_string(),
                name: None,
                tool_calls: Some(vec![ToolCallSpec {
                    id: "tool-1".to_string(),
                    name: "ReadFile".to_string(),
                    arguments: json!({"path": "README.md"}),
                }]),
                tool_result: None,
            },
            finish_reason: Some("tool_calls".to_string()),
        }],
        usage: Some(Usage {
            input_tokens: 4,
            output_tokens: 2,
            cached_tokens: None,
            total_tokens: Some(6),
        }),
    };

    let stream = streaming_response_from_chat_response(response);
    assert_eq!(stream.len(), 4);
}

#[tokio::test]
async fn test_count_tokens() {
    let provider = AnthropicProvider::new("sk-ant-test".to_string());
    let count = provider.count_tokens("hello world test").await.unwrap();
    assert_eq!(count, 3);
}

#[tokio::test]
async fn chat_retries_transient_529_502_503_and_dropped_connections_without_retrying_429() {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    for first_response in [
        Some("HTTP/1.1 529 Overloaded\r\nContent-Length: 10\r\nConnection: close\r\n\r\noverloaded"),
        Some("HTTP/1.1 502 Bad Gateway\r\nContent-Length: 11\r\nConnection: close\r\n\r\nbad gateway"),
        Some("HTTP/1.1 503 Service Unavailable\r\nContent-Length: 11\r\nConnection: close\r\n\r\nunavailable"),
        None,
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}/v1", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            for attempt in 1..=2 {
                let (stream, _) = listener.accept().await.unwrap();
                let mut stream = BufReader::new(stream);
                let mut headers = (&mut stream).lines();
                assert_eq!(
                    headers.next_line().await.unwrap().as_deref(),
                    Some("POST /v1/messages HTTP/1.1")
                );
                let mut content_length = None;
                while let Some(header) = headers.next_line().await.unwrap() {
                    if header.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = header.split_once(':') {
                        if name.eq_ignore_ascii_case("content-length") {
                            content_length = Some(value.trim().parse::<usize>().unwrap());
                        }
                    }
                }
                let mut body = vec![0; content_length.unwrap()];
                headers.into_inner().read_exact(&mut body).await.unwrap();

                if attempt == 1 {
                    if let Some(status_line) = first_response {
                        stream.write_all(status_line.as_bytes()).await.unwrap();
                    }
                } else {
                    let ok_body = r#"{"id":"msg_ok","model":"MiniMax-M4","content":[{"type":"text","text":"Recovered"}],"stop_reason":"end_turn","usage":{"input_tokens":5,"output_tokens":2}}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{ok_body}",
                        ok_body.len()
                    );
                    stream.write_all(resp.as_bytes()).await.unwrap();
                }
            }
        });

        let provider = AnthropicProvider::with_base_url("sk-test".to_string(), base_url);
        let request = ChatRequest {
            model: "MiniMax-M4".to_string(),
            messages: Vec::new(),
            tools: None,
            temperature: None,
            max_tokens: None,
        };
        let response = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            provider.chat(request),
        )
        .await
        .expect("retry should finish within timeout")
        .expect("provider should recover from transient failure");
        assert_eq!(response.choices[0].message.content, "Recovered");
        server.await.unwrap();
    }

    // HTTP 429 quota errors must fail immediately without retries so callers can pause.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = BufReader::new(stream);
        let mut headers = (&mut stream).lines();
        let mut content_length = None;
        while let Some(header) = headers.next_line().await.unwrap() {
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    content_length = Some(value.trim().parse::<usize>().unwrap());
                }
            }
        }
        let mut body = vec![0; content_length.unwrap()];
        headers.into_inner().read_exact(&mut body).await.unwrap();
        let err_body =
            r#"{"base_resp":{"status_code":2056,"status_msg":"usage limit exceeded (2056)"}}"#;
        let resp = format!(
            "HTTP/1.1 429 Too Many Requests\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{err_body}",
            err_body.len()
        );
        stream.write_all(resp.as_bytes()).await.unwrap();
    });
    let provider = AnthropicProvider::with_base_url("sk-test".to_string(), base_url);
    let err = provider
        .chat(ChatRequest {
            model: "MiniMax-M4".to_string(),
            messages: Vec::new(),
            tools: None,
            temperature: None,
            max_tokens: None,
        })
        .await
        .expect_err("429 quota error must fail immediately");
    assert!(
        err.to_string().contains("HTTP 429") && err.to_string().contains("2056"),
        "{err}"
    );
    server.await.unwrap();
}

#[test]
fn minimax_defaults_max_tokens_above_4096() {
    let original = HashMap::new();
    for model in [
        "MiniMax-M4",
        "MiniMax-M3.1-Flash",
        "MiniMax-M3",
        "MiniMax-M2.7",
        "DeepSeek-Flash",
    ] {
        let request = ChatRequest {
            model: model.to_string(),
            messages: Vec::new(),
            tools: None,
            temperature: None,
            max_tokens: None,
        };
        assert_eq!(
            request_body(&request, &original, None)["max_tokens"],
            16384,
            "{model}"
        );
    }

    let explicit = ChatRequest {
        model: "MiniMax-M4".to_string(),
        messages: Vec::new(),
        tools: None,
        temperature: None,
        max_tokens: Some(1024),
    };
    assert_eq!(request_body(&explicit, &original, None)["max_tokens"], 1024);

    let claude = ChatRequest {
        model: "claude-3-haiku".to_string(),
        messages: Vec::new(),
        tools: None,
        temperature: None,
        max_tokens: None,
    };
    assert_eq!(request_body(&claude, &original, None)["max_tokens"], 4096);
}

#[test]
fn minimax_effort_is_sent_for_m4_and_flash_only() {
    let mut request = ChatRequest {
        model: "MiniMax-M4".to_string(),
        messages: Vec::new(),
        tools: None,
        temperature: None,
        max_tokens: None,
    };
    let original = HashMap::new();

    for model in ["MiniMax-M4", "MiniMax-M3.1-Flash", "DeepSeek-Flash"] {
        request.model = model.to_string();
        assert_eq!(
            request_body(&request, &original, None)["output_config"]["effort"],
            if model == "DeepSeek-Flash" {
                "high"
            } else {
                "max"
            }
        );
        for effort in ["low", "medium", "high", "xhigh", "max"] {
            assert_eq!(
                request_body(&request, &original, Some(effort))["output_config"]["effort"],
                effort
            );
        }
    }

    request.model = "MiniMax-M3".to_string();
    assert!(request_body(&request, &original, Some("max"))
        .get("output_config")
        .is_none());
}

#[test]
fn minimax_deepseek_rejects_a_request_at_the_off_peak_cutoff() {
    let now = UNIX_EPOCH + Duration::from_secs(1000);
    assert_eq!(
        deepseek_off_peak_timeout("1001", now).unwrap(),
        Some(Duration::from_secs(1))
    );
    assert!(deepseek_off_peak_timeout("1000", now).is_err());
    assert!(deepseek_off_peak_timeout("999", now).is_err());
    assert!(deepseek_off_peak_timeout("invalid", now).is_err());
    assert_eq!(deepseek_off_peak_timeout("", now).unwrap(), None);
}

#[test]
fn minimax_error_diagnostics_classify_without_returning_provider_text() {
    assert_eq!(
        minimax_bad_request_kind(Some(
            &json!({"error":{"message":"Maximum context length exceeded: private prompt words"}})
        )),
        "context_length"
    );
    assert_eq!(
        minimax_bad_request_kind(Some(
            &json!({"base_resp":{"status_msg":"tool_result has no matching call"}})
        )),
        "tool_protocol"
    );
    assert_eq!(minimax_bad_request_kind(None), "invalid_request");
}

#[test]
fn minimax_context_compaction_preserves_latest_signed_round_and_user_text() {
    let prompt = json!({"role":"user","content":[{"type":"text","text":"task"}]});
    let tool = |id| {
        json!({"role":"assistant","content":[
        {"type":"thinking","signature":"retained-exactly","thinking":"context"},
        {"type":"tool_use","id":id,"name":"ReadFile","input":{}}]})
    };
    let reply = |id| json!({"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":"result"}]});
    let mut envelope =
        json!({"messages":[prompt, tool("old"), reply("old"), tool("latest"), reply("latest")]});
    let full = envelope.clone();
    let mut removed = HashSet::new();
    assert!(prune_tool_rounds(&mut envelope, &mut removed, true));
    assert_eq!(
        envelope["messages"],
        json!([prompt, tool("latest"), reply("latest")])
    );
    let mut next = full;
    assert!(prune_tool_rounds(&mut next, &mut removed, false));
    assert_eq!(next, envelope);
}

#[test]
fn minimax_compaction_leaves_unmatched_and_mixed_messages_alone() {
    let mut envelope = json!({"messages":[
        {"role":"assistant","content":[{"type":"tool_use","id":"unmatched"}]},
        {"role":"user","content":[{"type":"tool_result","tool_use_id":"different"},{"type":"text","text":"keep"}]}
    ]});
    let full = envelope.clone();
    assert!(!prune_tool_rounds(&mut envelope, &mut HashSet::new(), true));
    assert_eq!(envelope, full);
}
