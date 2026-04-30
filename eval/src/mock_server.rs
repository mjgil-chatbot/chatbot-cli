//! Mock LLM server for evaluation purposes.
//!
//! Provides a simple HTTP server that simulates LLM responses for testing.

use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
struct ChatRequest {
    model: String,
    messages: Vec<Message>,
    stream: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Message {
    role: String,
    content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChatResponse {
    id: String,
    model: String,
    choices: Vec<Choice>,
    usage: Usage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Choice {
    message: Message,
    finish_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Usage {
    input_tokens: u32,
    output_tokens: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChatChunk {
    choices: Vec<ChunkChoice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChunkChoice {
    delta: Message,
}

/// Mock LLM server state
#[derive(Default)]
struct MockServerState {
    request_count: u64,
}

type SharedState = Arc<Mutex<MockServerState>>;

pub struct MockLLMServer {
    port: u16,
    state: SharedState,
}

impl MockLLMServer {
    pub fn new(port: u16) -> Self {
        Self {
            port,
            state: Arc::new(Mutex::new(MockServerState::default())),
        }
    }

    pub async fn start(&self) -> Result<(), std::io::Error> {
        let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
        let listener = TcpListener::bind(addr).await?;
        println!("Mock LLM server listening on {}", addr);

        loop {
            let (mut socket, _) = listener.accept().await?;
            let state = self.state.clone();

            tokio::spawn(async move {
                if let Err(e) = handle_connection(&mut socket, state).await {
                    eprintln!("Error handling connection: {}", e);
                }
            });
        }
    }

    pub fn request_count(&self) -> u64 {
        self.state.lock().unwrap().request_count
    }
}

async fn handle_connection(
    socket: &mut TcpStream,
    state: SharedState,
) -> Result<(), std::io::Error> {
    let mut buf = [0u8; 4096];
    let n = socket.read(&mut buf).await?;

    if n == 0 {
        return Ok(());
    }

    let request_str = String::from_utf8_lossy(&buf[..n]);
    println!("Received request:\n{}", request_str);

    // Increment request count
    {
        let mut s = state.lock().unwrap();
        s.request_count += 1;
    }

    // Parse request to check if streaming
    let is_streaming =
        request_str.contains("\"stream\":true") || request_str.contains("\"stream\": true");

    // Build response
    let response = if is_streaming {
        build_streaming_response()
    } else {
        build_normal_response()
    };

    let http_response = format!(
        "HTTP/1.1 200 OK\r\n\
         Content-Type: application/json\r\n\
         Content-Length: {}\r\n\
         \r\n\
         {}",
        response.len(),
        response
    );

    socket.write_all(http_response.as_bytes()).await?;
    socket.flush().await?;

    Ok(())
}

fn build_normal_response() -> String {
    let resp = ChatResponse {
        id: "mock-001".to_string(),
        model: "mock-model".to_string(),
        choices: vec![Choice {
            message: Message {
                role: "assistant".to_string(),
                content: "This is a mock response for evaluation testing.".to_string(),
            },
            finish_reason: "stop".to_string(),
        }],
        usage: Usage {
            input_tokens: 10,
            output_tokens: 15,
        },
    };
    serde_json::to_string(&resp).unwrap()
}

fn build_streaming_response() -> String {
    let chunks = vec![
        ChatChunk {
            choices: vec![ChunkChoice {
                delta: Message {
                    role: "assistant".to_string(),
                    content: "This is ".to_string(),
                },
            }],
        },
        ChatChunk {
            choices: vec![ChunkChoice {
                delta: Message {
                    role: "".to_string(),
                    content: "a mock streaming ".to_string(),
                },
            }],
        },
        ChatChunk {
            choices: vec![ChunkChoice {
                delta: Message {
                    role: "".to_string(),
                    content: "response.".to_string(),
                },
            }],
        },
    ];

    let mut result = String::new();
    for chunk in chunks {
        let chunk_json = serde_json::to_string(&chunk).unwrap();
        result.push_str(&format!("data: {}\n\n", chunk_json));
    }
    result.push_str("data: [DONE]\n\n");
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_normal_response() {
        let resp = build_normal_response();
        assert!(resp.contains("mock-001"));
        assert!(resp.contains("mock-model"));
        assert!(resp.contains("mock response"));
    }

    #[test]
    fn test_build_streaming_response() {
        let resp = build_streaming_response();
        assert!(resp.contains("data:"));
        assert!(resp.contains("mock streaming"));
    }

    #[tokio::test]
    async fn test_mock_server_state() {
        let state: SharedState = Arc::new(Mutex::new(MockServerState::default()));

        // Simulate incrementing request count
        {
            let mut s = state.lock().unwrap();
            s.request_count += 1;
        }

        assert_eq!(state.lock().unwrap().request_count, 1);
    }
}
