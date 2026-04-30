use std::fs::File;
use std::io::{BufRead, BufReader};
use crate::session::{SessionId};
use thiserror::Error;

use super::session::ExecutorError;

impl RuntimeExecutor {
    /// Resume a session from transcript.
    pub async fn resume_session(
        &self,
        _session_id: &SessionId,
        transcript_path: &std::path::Path,
    ) -> Result<Vec<Message>, ExecutorError> {
        let file = File::open(transcript_path).map_err(|e| {
            ExecutorError::Provider(ProviderError::Provider(format!(
                "Failed to open transcript: {}",
                e
            )))
        })?;

        let reader = BufReader::new(file);
        let mut messages = Vec::new();

        for line in reader.lines() {
            let line = line.map_err(|e| {
                ExecutorError::Provider(ProviderError::Provider(format!(
                    "Failed to read line: {}",
                    e
                )))
            })?;

            if line.trim().is_empty() {
                continue;
            }

            let json: serde_json::Value = serde_json::from_str(&line).map_err(|e| {
                ExecutorError::Provider(ProviderError::Provider(format!(
                    "Failed to parse JSON: {}",
                    e
                )))
            })?;

              // Extract event type
              if let Some("message") = json.get("type").and_then(|v| v.as_str()) {
                  let role = json.get("role").and_then(|v| v.as_str()).unwrap_or("user");
                  let content = json.get("content").and_then(|v| v.as_str()).unwrap_or("");

                  let message_role = match role {
                      "user" => MessageRole::User,
                      "assistant" => MessageRole::Assistant,
                      "system" => MessageRole::System,
                      "tool" => MessageRole::Tool,
                      _ => MessageRole::User,
                  };

                  messages.push(Message {
                      role: message_role,
                      content: content.to_string(),
                      name: None,
                      tool_calls: None,
                      tool_result: None,
                  });
              }
        }

        Ok(messages)
    }
}
