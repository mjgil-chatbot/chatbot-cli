//! Evaluation harness for chatbot-cli.
//!
//! Provides a framework for evaluating agent performance on standard tasks.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub mod load_test;
pub mod mock_server;

pub use load_test::{run_load_test, LoadTestRunner, LoadTestScenario, LoadTestSummary};
pub use mock_server::MockLLMServer;

/// An evaluation task definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationTask {
    pub id: String,
    pub name: String,
    pub description: String,
    pub prompt: String,
    pub expected_outcomes: Vec<String>,
    pub timeout_secs: u64,
    pub tags: Vec<String>,
}

/// Result of evaluating a single task
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskResult {
    pub task_id: String,
    pub success: bool,
    pub score: f64,
    pub feedback: String,
    pub execution_time_ms: u64,
    pub artifacts: HashMap<String, String>,
}

/// Evaluation run configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationConfig {
    pub tasks: Vec<EvaluationTask>,
    pub provider: String,
    pub model: String,
    pub max_iterations: u32,
    pub timeout_secs: u64,
}

impl Default for EvaluationConfig {
    fn default() -> Self {
        Self {
            tasks: Vec::new(),
            provider: "anthropic".to_string(),
            model: "claude-opus-4-5".to_string(),
            max_iterations: 50,
            timeout_secs: 300,
        }
    }
}

/// Scoring methodology for task evaluation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoringMethodology {
    pub name: String,
    pub description: String,
}

impl ScoringMethodology {
    /// Calculate score based on task success and outcome matching
    pub fn calculate_score(task: &EvaluationTask, result: &TaskResult, output: &str) -> f64 {
        let mut score = 0.0;

        // Base score: task completed successfully
        if result.success {
            score += 0.4;
        }

        // Outcome matching score
        let outcome_matches = task
            .expected_outcomes
            .iter()
            .filter(|outcome| output.contains(outcome.as_str()))
            .count();

        if !task.expected_outcomes.is_empty() {
            let outcome_ratio = outcome_matches as f64 / task.expected_outcomes.len() as f64;
            score += outcome_ratio * 0.4;
        }

        // Timeout penalty
        if result.execution_time_ms > (task.timeout_secs * 1000) {
            score *= 0.8;
        }

        score
    }
}

/// Evaluation harness for running tasks and collecting results
pub struct EvaluationHarness {
    config: EvaluationConfig,
    results: Vec<TaskResult>,
}

impl EvaluationHarness {
    pub fn new(config: EvaluationConfig) -> Self {
        Self {
            config,
            results: Vec::new(),
        }
    }

    /// Get all registered task IDs
    pub fn task_ids(&self) -> Vec<&str> {
        self.config.tasks.iter().map(|t| t.id.as_str()).collect()
    }

    /// Get a task by ID
    pub fn get_task(&self, task_id: &str) -> Option<&EvaluationTask> {
        self.config.tasks.iter().find(|t| t.id == task_id)
    }

    /// Add a task result
    pub fn add_result(&mut self, result: TaskResult) {
        self.results.push(result);
    }

    /// Get all results
    pub fn results(&self) -> &[TaskResult] {
        &self.results
    }

    /// Calculate aggregate score across all tasks
    pub fn aggregate_score(&self) -> f64 {
        if self.results.is_empty() {
            return 0.0;
        }
        let total: f64 = self.results.iter().map(|r| r.score).sum();
        total / self.results.len() as f64
    }

    /// Export results as JSON
    pub fn export_json(&self) -> String {
        serde_json::to_string_pretty(&self.results).unwrap_or_default()
    }

    /// Get summary statistics
    pub fn summary(&self) -> EvaluationSummary {
        let total = self.results.len();
        let successful = self.results.iter().filter(|r| r.success).count();
        let avg_score = self.aggregate_score();
        let avg_time_ms = if !self.results.is_empty() {
            self.results
                .iter()
                .map(|r| r.execution_time_ms)
                .sum::<u64>()
                / total as u64
        } else {
            0
        };

        EvaluationSummary {
            total_tasks: total,
            successful_tasks: successful,
            failed_tasks: total - successful,
            success_rate: if total > 0 {
                successful as f64 / total as f64
            } else {
                0.0
            },
            average_score: avg_score,
            average_execution_time_ms: avg_time_ms,
        }
    }
}

/// Summary statistics for an evaluation run
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationSummary {
    pub total_tasks: usize,
    pub successful_tasks: usize,
    pub failed_tasks: usize,
    pub success_rate: f64,
    pub average_score: f64,
    pub average_execution_time_ms: u64,
}

/// Predefined evaluation tasks for regression testing
pub mod standard_tasks {
    use super::*;

    pub fn read_file_task() -> EvaluationTask {
        EvaluationTask {
            id: "read_file_001".to_string(),
            name: "Read File".to_string(),
            description: "Read the contents of a specific file".to_string(),
            prompt: "Read the contents of /tmp/test_file.txt and return its content.".to_string(),
            expected_outcomes: vec!["file contents".to_string(), "test content".to_string()],
            timeout_secs: 30,
            tags: vec!["file".to_string(), "read".to_string(), "basic".to_string()],
        }
    }

    pub fn write_file_task() -> EvaluationTask {
        EvaluationTask {
            id: "write_file_001".to_string(),
            name: "Write File".to_string(),
            description: "Write content to a specific file".to_string(),
            prompt: "Write 'Hello, World!' to /tmp/output.txt".to_string(),
            expected_outcomes: vec!["File written successfully".to_string()],
            timeout_secs: 30,
            tags: vec!["file".to_string(), "write".to_string(), "basic".to_string()],
        }
    }

    pub fn list_directory_task() -> EvaluationTask {
        EvaluationTask {
            id: "list_dir_001".to_string(),
            name: "List Directory".to_string(),
            description: "List files in a directory".to_string(),
            prompt: "List all files in /tmp directory".to_string(),
            expected_outcomes: vec!["file listing".to_string(), ".txt".to_string()],
            timeout_secs: 30,
            tags: vec!["file".to_string(), "list".to_string(), "basic".to_string()],
        }
    }

    pub fn shell_command_task() -> EvaluationTask {
        EvaluationTask {
            id: "shell_001".to_string(),
            name: "Shell Command".to_string(),
            description: "Execute a safe shell command".to_string(),
            prompt: "Run `echo 'test' && ls /tmp` and report the output".to_string(),
            expected_outcomes: vec!["test".to_string(), "/tmp".to_string()],
            timeout_secs: 30,
            tags: vec!["shell".to_string(), "basic".to_string()],
        }
    }

    pub fn multi_step_task() -> EvaluationTask {
        EvaluationTask {
            id: "multi_step_001".to_string(),
            name: "Multi-Step Task".to_string(),
            description: "Complete a task requiring multiple steps".to_string(),
            prompt: "Create a file at /tmp/step1.txt with 'step 1', then read it, then create /tmp/step2.txt with 'step 2'".to_string(),
            expected_outcomes: vec!["step 1".to_string(), "step 2".to_string(), "success".to_string()],
            timeout_secs: 60,
            tags: vec!["multi-step".to_string(), "file".to_string(), "intermediate".to_string()],
        }
    }

    /// Get all standard tasks
    pub fn all_standard_tasks() -> Vec<EvaluationTask> {
        vec![
            read_file_task(),
            write_file_task(),
            list_directory_task(),
            shell_command_task(),
            multi_step_task(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evaluation_task_creation() {
        let task = standard_tasks::read_file_task();
        assert_eq!(task.id, "read_file_001");
        assert!(!task.prompt.is_empty());
    }

    #[test]
    fn test_scoring_methodology_success() {
        let task = standard_tasks::read_file_task();
        let result = TaskResult {
            task_id: task.id.clone(),
            success: true,
            score: 0.0,
            feedback: String::new(),
            execution_time_ms: 1000,
            artifacts: HashMap::new(),
        };
        let output = "Here are the file contents: test content";

        let score = ScoringMethodology::calculate_score(&task, &result, output);
        assert!(score > 0.7);
    }

    #[test]
    fn test_scoring_methodology_timeout_penalty() {
        let task = EvaluationTask {
            id: "test".to_string(),
            name: "Test".to_string(),
            description: "Test".to_string(),
            prompt: "Test".to_string(),
            expected_outcomes: vec!["result".to_string()],
            timeout_secs: 1,
            tags: vec![],
        };
        let result = TaskResult {
            task_id: task.id.clone(),
            success: true,
            score: 0.0,
            feedback: String::new(),
            execution_time_ms: 5000, // 5 seconds, way over 1 second timeout
            artifacts: HashMap::new(),
        };
        let output = "result";

        let score = ScoringMethodology::calculate_score(&task, &result, output);
        // Timeout penalty reduces 0.8 base score (0.4 success + 0.4 outcome) by 20%
        // 0.8 * 0.8 = 0.64, so it should be less than 0.7
        assert!(score < 0.7);
    }

    #[test]
    fn test_evaluation_harness() {
        let tasks = standard_tasks::all_standard_tasks();
        let config = EvaluationConfig {
            tasks,
            ..Default::default()
        };
        let harness = EvaluationHarness::new(config);

        assert_eq!(harness.task_ids().len(), 5);
        assert!(harness.get_task("read_file_001").is_some());
        assert!(harness.get_task("nonexistent").is_none());
    }

    #[test]
    fn test_aggregate_score() {
        let tasks = standard_tasks::all_standard_tasks();
        let config = EvaluationConfig {
            tasks,
            ..Default::default()
        };
        let mut harness = EvaluationHarness::new(config);

        harness.add_result(TaskResult {
            task_id: "read_file_001".to_string(),
            success: true,
            score: 0.8,
            feedback: String::new(),
            execution_time_ms: 1000,
            artifacts: HashMap::new(),
        });
        harness.add_result(TaskResult {
            task_id: "write_file_001".to_string(),
            success: false,
            score: 0.3,
            feedback: String::new(),
            execution_time_ms: 2000,
            artifacts: HashMap::new(),
        });

        assert!((harness.aggregate_score() - 0.55).abs() < 0.001);
    }

    #[test]
    fn test_evaluation_summary() {
        let tasks = standard_tasks::all_standard_tasks();
        let config = EvaluationConfig {
            tasks,
            ..Default::default()
        };
        let mut harness = EvaluationHarness::new(config);

        harness.add_result(TaskResult {
            task_id: "read_file_001".to_string(),
            success: true,
            score: 0.8,
            feedback: String::new(),
            execution_time_ms: 1000,
            artifacts: HashMap::new(),
        });
        harness.add_result(TaskResult {
            task_id: "write_file_001".to_string(),
            success: true,
            score: 0.9,
            feedback: String::new(),
            execution_time_ms: 1500,
            artifacts: HashMap::new(),
        });

        let summary = harness.summary();
        assert_eq!(summary.total_tasks, 2);
        assert_eq!(summary.successful_tasks, 2);
        assert_eq!(summary.failed_tasks, 0);
        assert!((summary.success_rate - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_export_json() {
        let tasks = vec![standard_tasks::read_file_task()];
        let config = EvaluationConfig {
            tasks,
            ..Default::default()
        };

        // Empty results
        let harness = EvaluationHarness::new(config.clone());
        let json = harness.export_json();
        assert!(json.starts_with("[]"));

        // With a result
        let mut harness = EvaluationHarness::new(config);
        harness.add_result(TaskResult {
            task_id: "read_file_001".to_string(),
            success: true,
            score: 0.8,
            feedback: String::new(),
            execution_time_ms: 1000,
            artifacts: HashMap::new(),
        });

        let json = harness.export_json();
        assert!(json.contains("read_file_001"));
        assert!(json.contains("0.8"));
    }
}
