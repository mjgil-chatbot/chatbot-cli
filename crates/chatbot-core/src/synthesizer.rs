use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub tool_name: String,
    pub tool_call_id: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynthesizedResponse {
    pub summary: String,
    pub changed_files: Vec<String>,
    pub tests_run: bool,
    pub test_results: Vec<TestSummary>,
    pub pending_tasks: Vec<String>,
    pub unresolved_issues: Vec<String>,
    pub next_actions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestSummary {
    pub name: String,
    pub passed: bool,
    pub duration_ms: u64,
}

pub struct ResponseSynthesizer {
    include_test_details: bool,
    include_file_list: bool,
    max_unresolved_issues: usize,
}

impl ResponseSynthesizer {
    pub fn new() -> Self {
        Self {
            include_test_details: true,
            include_file_list: true,
            max_unresolved_issues: 10,
        }
    }

    pub fn with_test_details(mut self, include: bool) -> Self {
        self.include_test_details = include;
        self
    }

    pub fn with_file_list(mut self, include: bool) -> Self {
        self.include_file_list = include;
        self
    }

    pub fn with_max_unresolved(mut self, max: usize) -> Self {
        self.max_unresolved_issues = max;
        self
    }

    pub fn synthesize(
        &self,
        final_message: &str,
        tool_results: &[ToolResult],
        test_results: &[TestSummary],
    ) -> SynthesizedResponse {
        let changed_files = self.extract_changed_files(tool_results);
        let pending_tasks = self.extract_pending_tasks(final_message);
        let unresolved_issues = self.extract_unresolved(final_message);

        SynthesizedResponse {
            summary: final_message.to_string(),
            changed_files,
            tests_run: !test_results.is_empty(),
            test_results: test_results.to_vec(),
            pending_tasks,
            unresolved_issues,
            next_actions: self.suggest_next_actions(final_message, tool_results),
        }
    }

    fn extract_changed_files(&self, tool_results: &[ToolResult]) -> Vec<String> {
        tool_results
            .iter()
            .filter(|r| r.tool_name == "WriteFile" || r.tool_name == "StrReplace")
            .map(|r| {
                // Extract file path from result content
                r.content
                    .lines()
                    .find(|l| l.starts_with("Created:") || l.starts_with("Modified:"))
                    .map(|l| l.split(':').nth(1).unwrap_or("unknown").trim().to_string())
                    .unwrap_or_else(|| "unknown".to_string())
            })
            .collect()
    }

    fn extract_pending_tasks(&self, message: &str) -> Vec<String> {
        message
            .lines()
            .filter(|l| l.starts_with("[TODO:"))
            .map(|l| l.to_string())
            .collect()
    }

    fn extract_unresolved(&self, message: &str) -> Vec<String> {
        message
            .lines()
            .filter(|l| l.starts_with("[ISSUE:"))
            .take(self.max_unresolved_issues)
            .map(|l| l.to_string())
            .collect()
    }

    fn suggest_next_actions(&self, message: &str, tool_results: &[ToolResult]) -> Vec<String> {
        let mut actions = Vec::new();

        // Check if tests were run
        let tests_passed = tool_results
            .iter()
            .filter(|r| r.tool_name == "RunTests")
            .all(|r| r.content.contains("0 failures"));

        if !tests_passed {
            actions.push("Review failing tests".to_string());
        }

        // Check for compilation errors
        if tool_results.iter().any(|r| r.content.contains("error:")) {
            actions.push("Fix compilation errors".to_string());
        }

        // Check if implementation is complete
        if message.contains("[COMPLETE]") {
            actions.push("Run full test suite".to_string());
            actions.push("Review changes".to_string());
        }

        if actions.is_empty() {
            actions.push("Continue implementation".to_string());
        }

        actions
    }

    pub fn format_compact(&self, response: &SynthesizedResponse) -> String {
        let mut output = String::new();
        output.push_str(&response.summary);
        output.push_str("\n\n");

        if !response.changed_files.is_empty() && self.include_file_list {
            output.push_str("Changed files:\n");
            for file in &response.changed_files {
                output.push_str(&format!("  - {}\n", file));
            }
            output.push('\n');
        }

        if response.tests_run && self.include_test_details {
            let passed = response.test_results.iter().filter(|t| t.passed).count();
            let total = response.test_results.len();
            output.push_str(&format!("Tests: {}/{} passed\n", passed, total));
        }

        if !response.pending_tasks.is_empty() {
            output.push_str("\nPending tasks:\n");
            for task in &response.pending_tasks {
                output.push_str(&format!("  - {}\n", task));
            }
        }

        if !response.next_actions.is_empty() {
            output.push_str("\nNext actions:\n");
            for action in &response.next_actions {
                output.push_str(&format!("  - {}\n", action));
            }
        }

        output
    }
}

impl Default for ResponseSynthesizer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_synthesizer_new() {
        let synthesizer = ResponseSynthesizer::new();
        assert!(synthesizer.include_test_details);
        assert!(synthesizer.include_file_list);
    }

    #[test]
    fn test_synthesize_empty() {
        let synthesizer = ResponseSynthesizer::new();
        let result = synthesizer.synthesize("Done", &[], &[]);

        assert_eq!(result.summary, "Done");
        assert!(result.changed_files.is_empty());
        assert!(!result.tests_run);
    }

    #[test]
    fn test_extract_changed_files() {
        let synthesizer = ResponseSynthesizer::new();
        let tool_results = vec![ToolResult {
            tool_name: "WriteFile".to_string(),
            tool_call_id: "1".to_string(),
            content: "Created: src/main.rs".to_string(),
        }];

        let files = synthesizer.extract_changed_files(&tool_results);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0], "src/main.rs");
    }

    #[test]
    fn test_extract_pending_tasks() {
        let synthesizer = ResponseSynthesizer::new();
        let message = "Some work done\n[TODO: Fix bug in parser]\n[TODO: Add tests]";

        let tasks = synthesizer.extract_pending_tasks(message);
        assert_eq!(tasks.len(), 2);
    }

    #[test]
    fn test_suggest_next_actions() {
        let synthesizer = ResponseSynthesizer::new();
        let tool_results = vec![ToolResult {
            tool_name: "RunTests".to_string(),
            tool_call_id: "1".to_string(),
            content: "2 failures".to_string(),
        }];

        let actions = synthesizer.suggest_next_actions("Work done", &tool_results);
        assert!(actions.contains(&"Review failing tests".to_string()));
    }

    #[test]
    fn test_format_compact() {
        let synthesizer = ResponseSynthesizer::new();
        let response = SynthesizedResponse {
            summary: "Implementation complete".to_string(),
            changed_files: vec!["src/main.rs".to_string()],
            tests_run: true,
            test_results: vec![TestSummary {
                name: "test_main".to_string(),
                passed: true,
                duration_ms: 100,
            }],
            pending_tasks: vec!["Update docs".to_string()],
            unresolved_issues: vec![],
            next_actions: vec!["Run full tests".to_string()],
        };

        let formatted = synthesizer.format_compact(&response);
        assert!(formatted.contains("Implementation complete"));
        assert!(formatted.contains("src/main.rs"));
        assert!(formatted.contains("1/1 passed"));
    }
}
