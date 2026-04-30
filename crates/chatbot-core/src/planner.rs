use serde::{Deserialize, Serialize};

use crate::error::ErrorCode;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PlannerMode {
    ReadOnly,
    WritePlan,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannerConfig {
    pub mode: PlannerMode,
    pub max_research_iterations: usize,
    pub plan_file_path: Option<String>,
}

impl Default for PlannerConfig {
    fn default() -> Self {
        Self {
            mode: PlannerMode::ReadOnly,
            max_research_iterations: 10,
            plan_file_path: None,
        }
    }
}

pub struct Planner {
    config: PlannerConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchFinding {
    pub file_path: String,
    pub summary: String,
    pub relevance_score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanStep {
    pub id: usize,
    pub description: String,
    pub affected_files: Vec<String>,
    pub rationale: String,
    pub status: PlanStepStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PlanStepStatus {
    Pending,
    InProgress,
    Completed,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanResult {
    pub title: String,
    pub description: String,
    pub steps: Vec<PlanStep>,
    pub risks: Vec<String>,
    pub estimated_duration: String,
}

impl Planner {
    pub fn new(config: PlannerConfig) -> Self {
        Self { config }
    }

    pub fn research(&mut self, _query: &str) -> Result<(), PlannerError> {
        if matches!(self.config.mode, PlannerMode::ReadOnly) {
            // Read-only research would search context here
            Ok(())
        } else {
            Err(PlannerError::MutationNotAllowed(
                "Research is read-only".to_string(),
            ))
        }
    }

    pub fn create_plan(&mut self, title: String, description: String) -> PlanResult {
        PlanResult {
            title,
            description,
            steps: Vec::new(),
            risks: Vec::new(),
            estimated_duration: "unknown".to_string(),
        }
    }

    pub fn add_step(&mut self, plan: &mut PlanResult, step: PlanStep) {
        plan.steps.push(step);
    }

    pub fn write_plan_to_file(&self, plan: &PlanResult) -> Result<(), PlannerError> {
        if let Some(path) = &self.config.plan_file_path {
            let json = serde_json::to_string_pretty(plan)
                .map_err(|e| PlannerError::Serialize(e.to_string()))?;
            std::fs::write(path, json).map_err(|e| PlannerError::FileWrite(e.to_string()))?;
            Ok(())
        } else {
            Err(PlannerError::NoPlanFilePath)
        }
    }

    pub fn is_read_only(&self) -> bool {
        matches!(self.config.mode, PlannerMode::ReadOnly)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PlannerError {
    #[error("Mutation not allowed: {0}")]
    MutationNotAllowed(String),

    #[error("Serialization error: {0}")]
    Serialize(String),

    #[error("File write error: {0}")]
    FileWrite(String),

    #[error("No plan file path configured")]
    NoPlanFilePath,
}

impl PlannerError {
    pub fn code(&self) -> ErrorCode {
        match self {
            PlannerError::MutationNotAllowed(_) => ErrorCode::PlannerMutation,
            PlannerError::Serialize(_) => ErrorCode::PlannerSerialize,
            PlannerError::FileWrite(_) => ErrorCode::PlannerFileWrite,
            PlannerError::NoPlanFilePath => ErrorCode::PlannerNoPlanPath,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_planner_config_default() {
        let config = PlannerConfig::default();
        assert!(matches!(config.mode, PlannerMode::ReadOnly));
        assert_eq!(config.max_research_iterations, 10);
        assert_eq!(config.plan_file_path, None);
    }

    #[test]
    fn test_planner_read_only_mode() {
        let config = PlannerConfig {
            mode: PlannerMode::ReadOnly,
            max_research_iterations: 5,
            plan_file_path: None,
        };
        let planner = Planner::new(config);
        assert!(planner.is_read_only());
    }

    #[test]
    fn test_plan_result_creation() {
        let plan = PlanResult {
            title: "Test Plan".to_string(),
            description: "A test implementation plan".to_string(),
            steps: Vec::new(),
            risks: Vec::new(),
            estimated_duration: "1 hour".to_string(),
        };
        assert_eq!(plan.title, "Test Plan");
        assert!(plan.steps.is_empty());
    }

    #[test]
    fn test_plan_step_status() {
        let step = PlanStep {
            id: 1,
            description: "Test step".to_string(),
            affected_files: vec!["test.rs".to_string()],
            rationale: "Testing".to_string(),
            status: PlanStepStatus::Pending,
        };
        assert!(matches!(step.status, PlanStepStatus::Pending));
    }

    #[test]
    fn test_research_finding() {
        let finding = ResearchFinding {
            file_path: "src/main.rs".to_string(),
            summary: "Main entry point".to_string(),
            relevance_score: 0.9,
        };
        assert_eq!(finding.file_path, "src/main.rs");
        assert_eq!(finding.relevance_score, 0.9);
    }
}
