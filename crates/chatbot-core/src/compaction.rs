use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionResult {
    pub original_message_count: usize,
    pub compacted_message_count: usize,
    pub preserved_decisions: Vec<String>,
    pub preserved_files: Vec<String>,
    pub pending_tasks: Vec<String>,
    pub summary: String,
}

pub struct Compactor {
    max_messages: usize,
    preserve_recent_count: usize,
}

impl Compactor {
    pub fn new() -> Self {
        Self {
            max_messages: 100,
            preserve_recent_count: 10,
        }
    }

    pub fn with_max_messages(mut self, max: usize) -> Self {
        self.max_messages = max;
        self
    }

    pub fn with_preserve_recent(mut self, count: usize) -> Self {
        self.preserve_recent_count = count;
        self
    }

    pub fn compact(&self, messages: &mut VecDeque<CompactionMessage>) -> CompactionResult {
        let original_count = messages.len();

        // Find preserved content
        let preserved_decisions = self.extract_decisions(messages);
        let preserved_files = self.extract_files(messages);
        let pending_tasks = self.extract_pending_tasks(messages);

        // Create summary
        let summary = format!(
            "Compacted {} messages into {} messages (preserved {} recent)",
            original_count,
            self.preserve_recent_count + 1,
            self.preserve_recent_count
        );

        // Remove old messages but keep recent ones
        while messages.len() > self.preserve_recent_count {
            messages.pop_front();
        }

        // Add summary message
        messages.push_front(CompactionMessage {
            role: "system".to_string(),
            content: format!("[Compacted conversation: {}]", summary),
            is_compacted: true,
        });

        CompactionResult {
            original_message_count: original_count,
            compacted_message_count: messages.len(),
            preserved_decisions,
            preserved_files,
            pending_tasks,
            summary,
        }
    }

    fn extract_decisions(&self, messages: &VecDeque<CompactionMessage>) -> Vec<String> {
        messages
            .iter()
            .filter(|m| m.content.contains("[DECISION]"))
            .map(|m| m.content.clone())
            .collect()
    }

    fn extract_files(&self, messages: &VecDeque<CompactionMessage>) -> Vec<String> {
        messages
            .iter()
            .filter(|m| m.content.contains("[FILE:"))
            .map(|m| {
                let start = m.content.find("[FILE:").map(|i| i + 6).unwrap_or(0);
                let end = m.content.find(']').unwrap_or(m.content.len());
                m.content[start..end].to_string()
            })
            .collect()
    }

    fn extract_pending_tasks(&self, messages: &VecDeque<CompactionMessage>) -> Vec<String> {
        messages
            .iter()
            .filter(|m| m.content.contains("[TODO:"))
            .map(|m| m.content.clone())
            .collect()
    }

    pub fn should_compact(&self, message_count: usize) -> bool {
        message_count >= self.max_messages
    }
}

impl Default for Compactor {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionMessage {
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub is_compacted: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compactor_new() {
        let compactor = Compactor::new();
        assert_eq!(compactor.max_messages, 100);
    }

    #[test]
    fn test_should_compact() {
        let compactor = Compactor::new();
        assert!(!compactor.should_compact(50));
        assert!(compactor.should_compact(100));
    }

    #[test]
    fn test_compact_messages() {
        let compactor = Compactor::new();
        let mut messages = VecDeque::new();

        for i in 0..50 {
            messages.push_back(CompactionMessage {
                role: "user".to_string(),
                content: format!("Message {}", i),
                is_compacted: false,
            });
        }

        let result = compactor.compact(&mut messages);

        assert_eq!(result.original_message_count, 50);
        assert!(messages.len() <= compactor.preserve_recent_count + 1);
        assert!(result.summary.contains("Compacted"));
    }

    #[test]
    fn test_preserve_recent() {
        let compactor = Compactor::new().with_preserve_recent(5);
        let mut messages = VecDeque::new();

        for i in 0..20 {
            messages.push_back(CompactionMessage {
                role: "user".to_string(),
                content: format!("Message {}", i),
                is_compacted: false,
            });
        }

        compactor.compact(&mut messages);

        // Should have 5 recent messages + 1 summary = 6
        assert!(messages.len() <= 6);
    }

    #[test]
    fn test_extract_decisions() {
        let compactor = Compactor::new();
        let mut messages = VecDeque::new();

        messages.push_back(CompactionMessage {
            role: "assistant".to_string(),
            content: "[DECISION] Using recursive algorithm".to_string(),
            is_compacted: false,
        });

        let decisions = compactor.extract_decisions(&messages);
        assert_eq!(decisions.len(), 1);
        assert!(decisions[0].contains("recursive"));
    }

    #[test]
    fn test_extract_files() {
        let compactor = Compactor::new();
        let mut messages = VecDeque::new();

        messages.push_back(CompactionMessage {
            role: "assistant".to_string(),
            content: "[FILE:src/main.rs] Modified".to_string(),
            is_compacted: false,
        });

        let files = compactor.extract_files(&messages);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0], "src/main.rs");
    }
}
