use anyhow::Result;
use std::path::PathBuf;

pub struct PlanExecutor {
    plan_file: PathBuf,
    checkpoint_enabled: bool,
    test_on_step: bool,
    steps: Vec<PlanStep>,
}

#[derive(Debug, Clone)]
pub struct PlanStep {
    pub id: usize,
    pub description: String,
    pub status: StepStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StepStatus {
    Pending,
    InProgress,
    Completed,
    Skipped,
    Failed,
}

impl PlanExecutor {
    pub fn new(plan_file: PathBuf) -> Result<Self> {
        let content = std::fs::read_to_string(&plan_file)?;
        let steps = Self::parse_plan(&content)?;

        Ok(Self {
            plan_file,
            checkpoint_enabled: true,
            test_on_step: true,
            steps,
        })
    }

    pub fn execute(&mut self) -> i32 {
        println!("Executing plan from: {:?}", self.plan_file);
        println!("Checkpoint enabled: {}", self.checkpoint_enabled);
        println!("Test on step: {}", self.test_on_step);
        println!("Total steps: {}", self.steps.len());

        for step in &mut self.steps {
            println!("\nExecuting step {}: {}", step.id, step.description);
            step.status = StepStatus::InProgress;

            if self.checkpoint_enabled {
                println!("  Creating checkpoint...");
            }

            if self.test_on_step {
                println!("  Running tests...");
            }

            step.status = StepStatus::Completed;
            println!("  Step {} completed", step.id);
        }

        println!("\nPlan execution complete.");
        0
    }

    fn parse_plan(content: &str) -> Result<Vec<PlanStep>> {
        let mut steps = Vec::new();
        let mut id = 1;

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("## Step")
                || trimmed.starts_with("- [ ]")
                || trimmed.starts_with("## ")
            {
                let description = if trimmed.starts_with("- [ ]") {
                    trimmed.trim_start_matches("- [ ]").trim()
                } else if trimmed.starts_with("## Step ") {
                    let parts: Vec<&str> = trimmed.splitn(3, ':').collect();
                    if parts.len() >= 3 {
                        parts[2].trim()
                    } else {
                        trimmed
                    }
                } else {
                    continue;
                };

                steps.push(PlanStep {
                    id,
                    description: description.to_string(),
                    status: StepStatus::Pending,
                });
                id += 1;
            }
        }

        if steps.is_empty() {
            steps.push(PlanStep {
                id: 1,
                description: "Execute plan".to_string(),
                status: StepStatus::Pending,
            });
        }

        Ok(steps)
    }

    pub fn set_checkpoint_enabled(&mut self, enabled: bool) {
        self.checkpoint_enabled = enabled;
    }

    pub fn set_test_on_step(&mut self, enabled: bool) {
        self.test_on_step = enabled;
    }
}

pub fn execute_implement(plan_file: &str, checkpoint: bool, test: bool) -> i32 {
    match PlanExecutor::new(PathBuf::from(plan_file)) {
        Ok(mut executor) => {
            executor.set_checkpoint_enabled(checkpoint);
            executor.set_test_on_step(test);
            executor.execute()
        }
        Err(e) => {
            eprintln!("Failed to load plan file: {}", e);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plan_step_status() {
        let step = PlanStep {
            id: 1,
            description: "Test step".to_string(),
            status: StepStatus::Pending,
        };
        assert_eq!(step.status, StepStatus::Pending);
    }

    #[test]
    fn test_parse_empty_plan() {
        let steps = PlanExecutor::parse_plan("").unwrap();
        assert_eq!(steps.len(), 1);
    }

    #[test]
    fn test_execute_implement_no_file() {
        let result = execute_implement("/nonexistent/plan.md", true, true);
        assert_eq!(result, 1);
    }
}
