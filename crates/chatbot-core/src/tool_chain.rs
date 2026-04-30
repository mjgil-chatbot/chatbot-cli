//! Tool chaining API for composing tools with dependencies.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Execution mode for a tool chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChainMode {
    /// Execute all tools sequentially.
    Sequential,
    /// Execute tools in parallel where possible.
    Parallel,
    /// Execute with a dependency graph.
    DAG,
}

/// A step in a tool chain.
#[derive(Debug, Clone)]
pub struct ChainStep {
    /// Tool name.
    pub tool_name: String,
    /// Tool input/parameters.
    pub input: serde_json::Value,
    /// Dependencies (other step IDs that must complete first).
    pub dependencies: Vec<String>,
    /// Whether this step is optional.
    pub optional: bool,
}

impl ChainStep {
    /// Create a new chain step.
    pub fn new(tool_name: impl Into<String>, input: serde_json::Value) -> Self {
        Self {
            tool_name: tool_name.into(),
            input,
            dependencies: Vec::new(),
            optional: false,
        }
    }

    /// Add a dependency.
    pub fn depends_on(mut self, dep: impl Into<String>) -> Self {
        self.dependencies.push(dep.into());
        self
    }

    /// Mark as optional.
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }
}

/// Result of a chain execution.
#[derive(Debug, Clone)]
pub struct ChainResult {
    /// Whether execution succeeded.
    pub success: bool,
    /// Results by step ID.
    pub step_results: HashMap<String, StepResult>,
    /// Total execution time in milliseconds.
    pub execution_time_ms: u64,
    /// Error message if failed.
    pub error: Option<String>,
}

/// Result of a single step.
#[derive(Debug, Clone)]
pub struct StepResult {
    /// Step ID.
    pub step_id: String,
    /// Tool output.
    pub output: Option<serde_json::Value>,
    /// Execution time in milliseconds.
    pub execution_time_ms: u64,
    /// Whether this step succeeded.
    pub success: bool,
    /// Error message if failed.
    pub error: Option<String>,
}

impl StepResult {
    /// Create a successful result.
    pub fn success(step_id: &str, output: serde_json::Value, time_ms: u64) -> Self {
        Self {
            step_id: step_id.to_string(),
            output: Some(output),
            execution_time_ms: time_ms,
            success: true,
            error: None,
        }
    }

    /// Create a failed result.
    pub fn failure(step_id: &str, error: String, time_ms: u64) -> Self {
        Self {
            step_id: step_id.to_string(),
            output: None,
            execution_time_ms: time_ms,
            success: false,
            error: Some(error),
        }
    }
}

/// Tool chain for composing tools with dependencies.
#[derive(Debug, Clone)]
pub struct ToolChain {
    /// Chain ID.
    pub id: String,
    /// Chain steps.
    pub steps: Vec<ChainStep>,
    /// Execution mode.
    pub mode: ChainMode,
    /// Chain description.
    pub description: Option<String>,
}

impl ToolChain {
    /// Create a new tool chain.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            steps: Vec::new(),
            mode: ChainMode::Sequential,
            description: None,
        }
    }

    /// Add a step.
    pub fn add_step(&mut self, step: ChainStep) {
        self.steps.push(step);
    }

    /// Set execution mode.
    pub fn with_mode(mut self, mode: ChainMode) -> Self {
        self.mode = mode;
        self
    }

    /// Set description.
    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    /// Get step by ID.
    pub fn get_step(&self, step_id: &str) -> Option<&ChainStep> {
        self.steps.iter().find(|s| s.tool_name == step_id)
    }

    /// Get all step IDs.
    pub fn step_ids(&self) -> Vec<&str> {
        self.steps.iter().map(|s| s.tool_name.as_str()).collect()
    }

    /// Validate the chain (check for circular dependencies).
    pub fn validate(&self) -> Result<(), ChainValidationError> {
        // Check for circular dependencies
        let mut visited = HashMap::new();
        let mut stack = Vec::new();

        for step in &self.steps {
            self.check_circular_dependency(step, &mut visited, &mut stack)?;
        }

        Ok(())
    }

    fn check_circular_dependency(
        &self,
        step: &ChainStep,
        visited: &mut HashMap<String, bool>,
        stack: &mut Vec<String>,
    ) -> Result<(), ChainValidationError> {
        if let Some(&in_stack) = visited.get(&step.tool_name) {
            if in_stack {
                return Err(ChainValidationError::CircularDependency(
                    step.tool_name.clone(),
                    stack.clone(),
                ));
            }
        }

        visited.insert(step.tool_name.clone(), true);
        stack.push(step.tool_name.clone());

        for dep in &step.dependencies {
            if let Some(dep_step) = self.get_step(dep) {
                self.check_circular_dependency(dep_step, visited, stack)?;
            }
        }

        stack.pop();
        visited.insert(step.tool_name.clone(), false);

        Ok(())
    }

    /// Compute execution order based on dependencies.
    pub fn execution_order(&self) -> Vec<Vec<&ChainStep>> {
        match self.mode {
            ChainMode::Sequential => vec![self.steps.iter().collect()],
            ChainMode::Parallel | ChainMode::DAG => self.compute_dag_order(),
        }
    }

    fn compute_dag_order(&self) -> Vec<Vec<&ChainStep>> {
        let mut in_degree: HashMap<&str, usize> = HashMap::new();
        let mut dependents: HashMap<&str, Vec<&str>> = HashMap::new();

        for step in &self.steps {
            *in_degree.entry(&step.tool_name).or_insert(0) += 0;
            for dep in &step.dependencies {
                dependents.entry(dep).or_default().push(&step.tool_name);
                *in_degree.entry(&step.tool_name).or_insert(0) += 1;
            }
        }

        let mut layers = Vec::new();
        let mut remaining: HashMap<&str, usize> = in_degree.clone();

        while !remaining.is_empty() {
            let layer: Vec<&ChainStep> = self
                .steps
                .iter()
                .filter(|s| {
                    if let Some(&count) = remaining.get(&s.tool_name as &str) {
                        count == 0
                    } else {
                        false
                    }
                })
                .collect();

            if layer.is_empty() {
                break;
            }

            for step in &layer {
                if let Some(deps) = dependents.get(&step.tool_name as &str) {
                    for dep in deps {
                        if let Some(count) = remaining.get_mut(dep) {
                            *count -= 1;
                        }
                    }
                }
                remaining.remove(&step.tool_name as &str);
            }

            layers.push(layer);
        }

        layers
    }
}

/// Chain validation errors.
#[derive(Debug, Clone)]
pub enum ChainValidationError {
    /// Circular dependency detected.
    CircularDependency(String, Vec<String>),
    /// Step not found.
    StepNotFound(String),
    /// Empty chain.
    EmptyChain,
}

impl std::fmt::Display for ChainValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::result::Result<(), std::fmt::Error> {
        match self {
            ChainValidationError::CircularDependency(id, stack) => {
                write!(
                    f,
                    "Circular dependency detected at '{}'. Stack: {}",
                    id,
                    stack.join(" -> ")
                )
            }
            ChainValidationError::StepNotFound(id) => {
                write!(f, "Step not found: {}", id)
            }
            ChainValidationError::EmptyChain => {
                write!(f, "Chain has no steps")
            }
        }
    }
}

impl std::error::Error for ChainValidationError {}

/// Tool chain builder for fluent construction.
pub struct ChainBuilder {
    id: String,
    steps: Vec<ChainStep>,
    mode: ChainMode,
    description: Option<String>,
}

impl ChainBuilder {
    /// Create a new chain builder.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            steps: Vec::new(),
            mode: ChainMode::Sequential,
            description: None,
        }
    }

    /// Add a step.
    pub fn add_step(mut self, tool_name: impl Into<String>, input: serde_json::Value) -> Self {
        self.steps.push(ChainStep::new(tool_name, input));
        self
    }

    /// Add a step with dependencies.
    pub fn add_step_with_deps(
        mut self,
        tool_name: impl Into<String>,
        input: serde_json::Value,
        deps: Vec<String>,
    ) -> Self {
        let mut step = ChainStep::new(tool_name, input);
        step.dependencies = deps;
        self.steps.push(step);
        self
    }

    /// Set execution mode.
    pub fn mode(mut self, mode: ChainMode) -> Self {
        self.mode = mode;
        self
    }

    /// Set description.
    pub fn description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    /// Build the tool chain.
    pub fn build(self) -> ToolChain {
        let mut chain = ToolChain::new(self.id);
        chain.steps = self.steps;
        chain.mode = self.mode;
        chain.description = self.description;
        chain
    }
}

/// Aggregated chain results.
#[derive(Debug, Clone)]
pub struct AggregatedResults {
    /// All step results.
    pub results: Vec<StepResult>,
    /// Success count.
    pub success_count: usize,
    /// Failure count.
    pub failure_count: usize,
    /// Total execution time.
    pub total_time_ms: u64,
}

impl From<Vec<StepResult>> for AggregatedResults {
    fn from(results: Vec<StepResult>) -> Self {
        let success_count = results.iter().filter(|r| r.success).count();
        let failure_count = results.len() - success_count;
        let total_time_ms: u64 = results.iter().map(|r| r.execution_time_ms).sum();

        Self {
            results,
            success_count,
            failure_count,
            total_time_ms,
        }
    }
}

impl AggregatedResults {
    /// Check if all steps succeeded.
    pub fn is_success(&self) -> bool {
        self.failure_count == 0
    }

    /// Get all outputs as a JSON array.
    pub fn outputs_json(&self) -> serde_json::Value {
        serde_json::json!(self
            .results
            .iter()
            .filter(|r| r.success)
            .map(|r| r.output.clone())
            .collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chain_step_new() {
        let step = ChainStep::new("Read", serde_json::json!({"path": "/test.txt"}));
        assert_eq!(step.tool_name, "Read");
        assert!(!step.optional);
    }

    #[test]
    fn test_chain_step_with_dependencies() {
        let step = ChainStep::new("Write", serde_json::json!({"path": "/out.txt"}))
            .depends_on("Read")
            .depends_on("Process");
        assert_eq!(step.dependencies.len(), 2);
    }

    #[test]
    fn test_chain_step_optional() {
        let step = ChainStep::new("OptionalTool", serde_json::json!({})).optional();
        assert!(step.optional);
    }

    #[test]
    fn test_tool_chain_new() {
        let chain = ToolChain::new("chain-1");
        assert_eq!(chain.id, "chain-1");
        assert!(chain.steps.is_empty());
    }

    #[test]
    fn test_tool_chain_add_step() {
        let mut chain = ToolChain::new("chain-1");
        chain.add_step(ChainStep::new("Step1", serde_json::json!({})));
        assert_eq!(chain.steps.len(), 1);
    }

    #[test]
    fn test_tool_chain_validate_success() {
        let mut chain = ToolChain::new("chain-1");
        chain.add_step(ChainStep::new("Step1", serde_json::json!({})));
        chain.add_step(ChainStep::new("Step2", serde_json::json!({})).depends_on("Step1"));
        assert!(chain.validate().is_ok());
    }

    #[test]
    fn test_tool_chain_validate_circular() {
        let mut chain = ToolChain::new("chain-1");
        chain.add_step(ChainStep::new("Step1", serde_json::json!({})).depends_on("Step2"));
        chain.add_step(ChainStep::new("Step2", serde_json::json!({})).depends_on("Step1"));
        assert!(matches!(
            chain.validate(),
            Err(ChainValidationError::CircularDependency(_, _))
        ));
    }

    #[test]
    fn test_chain_builder() {
        let chain = ChainBuilder::new("build-chain")
            .add_step("Read", serde_json::json!({"path": "/in.txt"}))
            .add_step("Process", serde_json::json!({}))
            .add_step_with_deps(
                "Write",
                serde_json::json!({"path": "/out.txt"}),
                vec!["Process".to_string()],
            )
            .mode(ChainMode::DAG)
            .description("Process and write")
            .build();

        assert_eq!(chain.id, "build-chain");
        assert_eq!(chain.steps.len(), 3);
        assert_eq!(chain.mode, ChainMode::DAG);
        assert_eq!(chain.description, Some("Process and write".to_string()));
    }

    #[test]
    fn test_chain_execution_order_sequential() {
        let mut chain = ToolChain::new("seq-chain");
        chain.add_step(ChainStep::new("A", serde_json::json!({})));
        chain.add_step(ChainStep::new("B", serde_json::json!({})));
        chain.mode = ChainMode::Sequential;

        let order = chain.execution_order();
        assert_eq!(order.len(), 1);
        assert_eq!(order[0].len(), 2);
    }

    #[test]
    fn test_step_result_success() {
        let result = StepResult::success("step1", serde_json::json!({"output": "data"}), 100);
        assert!(result.success);
        assert!(result.output.is_some());
    }

    #[test]
    fn test_step_result_failure() {
        let result = StepResult::failure("step1", "Something went wrong".to_string(), 50);
        assert!(!result.success);
        assert!(result.error.is_some());
    }

    #[test]
    fn test_aggregated_results_from_step_results() {
        let results = vec![
            StepResult::success("s1", serde_json::json!({"a": 1}), 100),
            StepResult::failure("s2", "error".to_string(), 50),
            StepResult::success("s3", serde_json::json!({"b": 2}), 150),
        ];

        let aggregated = AggregatedResults::from(results);
        assert_eq!(aggregated.success_count, 2);
        assert_eq!(aggregated.failure_count, 1);
        assert_eq!(aggregated.total_time_ms, 300);
        assert!(!aggregated.is_success()); // Because one failed
    }

    #[test]
    fn test_aggregated_results_outputs_json() {
        let results = vec![
            StepResult::success("s1", serde_json::json!({"a": 1}), 100),
            StepResult::success("s2", serde_json::json!({"b": 2}), 100),
        ];

        let aggregated = AggregatedResults::from(results);
        let outputs = aggregated.outputs_json();
        assert!(outputs.is_array());
        assert_eq!(outputs.as_array().unwrap().len(), 2);
    }

    #[test]
    fn test_chain_validation_empty() {
        let chain = ToolChain::new("empty-chain");
        assert!(chain.validate().is_ok()); // Empty chain is valid
    }

    #[test]
    fn test_chain_get_step() {
        let mut chain = ToolChain::new("chain-1");
        chain.add_step(ChainStep::new("Read", serde_json::json!({})));
        chain.add_step(ChainStep::new("Write", serde_json::json!({})));

        assert!(chain.get_step("Read").is_some());
        assert!(chain.get_step("Write").is_some());
        assert!(chain.get_step("Missing").is_none());
    }

    #[test]
    fn test_chain_step_ids() {
        let mut chain = ToolChain::new("chain-1");
        chain.add_step(ChainStep::new("A", serde_json::json!({})));
        chain.add_step(ChainStep::new("B", serde_json::json!({})));

        let ids = chain.step_ids();
        assert_eq!(ids, vec!["A", "B"]);
    }
}
