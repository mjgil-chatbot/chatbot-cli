use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanStep {
    pub id: String,
    pub description: String,
    pub status: StepStatus,
    pub tool_calls: Vec<String>,
    pub checkpoints: Vec<String>,
    pub depends_on: Vec<String>,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum StepStatus {
    #[default]
    Pending,
    InProgress,
    Completed,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub id: String,
    pub title: String,
    pub description: String,
    pub steps: Vec<PlanStep>,
    pub workspace_root: PathBuf,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub approved: bool,
    pub approved_by: Option<String>,
}

impl Plan {
    pub fn new(title: impl Into<String>, workspace_root: PathBuf) -> Self {
        Self {
            id: generate_id(),
            title: title.into(),
            description: String::new(),
            steps: Vec::new(),
            workspace_root,
            created_at: chrono::Utc::now(),
            approved: false,
            approved_by: None,
        }
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    pub fn add_step(&mut self, description: &str, depends_on: Vec<String>) -> &mut PlanStep {
        let id = format!("step_{}", self.steps.len() + 1);
        let step = PlanStep {
            id,
            description: description.to_string(),
            status: StepStatus::Pending,
            tool_calls: Vec::new(),
            checkpoints: Vec::new(),
            depends_on,
            completed_at: None,
        };
        self.steps.push(step);
        self.steps.last_mut().unwrap()
    }

    pub fn approve(&mut self, user: &str) {
        self.approved = true;
        self.approved_by = Some(user.to_string());
    }

    pub fn get_step(&self, id: &str) -> Option<&PlanStep> {
        self.steps.iter().find(|s| s.id == id)
    }

    pub fn get_step_mut(&mut self, id: &str) -> Option<&mut PlanStep> {
        self.steps.iter_mut().find(|s| s.id == id)
    }

    pub fn mark_step_in_progress(&mut self, id: &str) {
        if let Some(step) = self.get_step_mut(id) {
            step.status = StepStatus::InProgress;
        }
    }

    pub fn mark_step_completed(&mut self, id: &str) {
        if let Some(step) = self.get_step_mut(id) {
            step.status = StepStatus::Completed;
            step.completed_at = Some(chrono::Utc::now());
        }
    }

    pub fn mark_step_failed(&mut self, id: &str) {
        if let Some(step) = self.get_step_mut(id) {
            step.status = StepStatus::Failed;
        }
    }

    pub fn can_execute_step(&self, id: &str) -> bool {
        if let Some(step) = self.get_step(id) {
            if step.status != StepStatus::Pending {
                return false;
            }
            step.depends_on.iter().all(|dep| {
                self.get_step(dep)
                    .map(|s| s.status == StepStatus::Completed)
                    .unwrap_or(false)
            })
        } else {
            false
        }
    }

    pub fn pending_count(&self) -> usize {
        self.steps
            .iter()
            .filter(|s| s.status == StepStatus::Pending)
            .count()
    }

    pub fn completed_count(&self) -> usize {
        self.steps
            .iter()
            .filter(|s| s.status == StepStatus::Completed)
            .count()
    }

    pub fn to_markdown(&self) -> String {
        let mut md = format!("# Plan: {}\n\n", self.title);
        md.push_str(&format!(
            "**Status:** {}\n\n",
            if self.approved {
                "Approved"
            } else {
                "Pending Approval"
            }
        ));

        if !self.description.is_empty() {
            md.push_str(&format!("{}\n\n", self.description));
        }

        md.push_str("## Steps\n\n");
        for (i, step) in self.steps.iter().enumerate() {
            let status_icon = match step.status {
                StepStatus::Pending => "[ ]",
                StepStatus::InProgress => "[>]",
                StepStatus::Completed => "[x]",
                StepStatus::Skipped => "[-]",
                StepStatus::Failed => "[!]",
            };
            md.push_str(&format!(
                "{}. {} {}\n",
                i + 1,
                status_icon,
                step.description
            ));
        }

        md
    }

    pub fn from_file(path: &PathBuf) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read plan file: {}", e))?;

        serde_json::from_str(&content).map_err(|e| format!("Failed to parse plan: {}", e))
    }

    pub fn save(&self, path: &PathBuf) -> Result<(), String> {
        let content = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize plan: {}", e))?;

        std::fs::write(path, content).map_err(|e| format!("Failed to write plan: {}", e))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewFinding {
    pub id: String,
    pub severity: FindingSeverity,
    pub category: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub title: String,
    pub description: String,
    pub suggestion: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindingSeverity {
    Critical,
    High,
    Medium,
    Low,
    Info,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewResult {
    pub session_id: String,
    pub findings: Vec<ReviewFinding>,
    pub summary: String,
    pub diff_stats: DiffStats,
    pub reviewed_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffStats {
    pub files_changed: usize,
    pub insertions: usize,
    pub deletions: usize,
}

impl ReviewResult {
    pub fn new(session_id: impl Into<String>) -> Self {
        Self {
            session_id: session_id.into(),
            findings: Vec::new(),
            summary: String::new(),
            diff_stats: DiffStats {
                files_changed: 0,
                insertions: 0,
                deletions: 0,
            },
            reviewed_at: chrono::Utc::now(),
        }
    }

    pub fn add_finding(&mut self, finding: ReviewFinding) {
        self.findings.push(finding);
    }

    pub fn critical_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == FindingSeverity::Critical)
            .count()
    }

    pub fn high_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == FindingSeverity::High)
            .count()
    }

    pub fn to_markdown(&self) -> String {
        let mut md = format!("# Review Results: {}\n\n", self.session_id);
        md.push_str(&format!("**Reviewed at:** {}\n\n", self.reviewed_at));
        md.push_str(&format!(
            "**Files changed:** {} | **Insertions:** +{} | **Deletions:** -{}\n\n",
            self.diff_stats.files_changed, self.diff_stats.insertions, self.diff_stats.deletions
        ));

        md.push_str("## Summary\n\n");
        md.push_str(&format!("{}\n\n", self.summary));

        md.push_str("## Findings\n\n");
        for finding in &self.findings {
            let severity_badge = match finding.severity {
                FindingSeverity::Critical => "🔴 CRITICAL",
                FindingSeverity::High => "🟠 HIGH",
                FindingSeverity::Medium => "🟡 MEDIUM",
                FindingSeverity::Low => "🔵 LOW",
                FindingSeverity::Info => "⚪ INFO",
            };

            md.push_str(&format!("### [{}] {}\n", severity_badge, finding.title));
            if let (Some(file), Some(line)) = (&finding.file, &finding.line) {
                md.push_str(&format!("**Location:** {}:{}\n", file, line));
            }
            md.push_str(&format!("\n{}\n", finding.description));
            if let Some(suggestion) = &finding.suggestion {
                md.push_str(&format!("\n**Suggestion:** {}\n", suggestion));
            }
            md.push_str("\n---\n\n");
        }

        md
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowState {
    pub workflow_type: WorkflowType,
    pub session_id: String,
    pub plan: Option<Plan>,
    pub review_result: Option<ReviewResult>,
    pub current_step: Option<String>,
    pub checkpoints_created: Vec<String>,
    pub status: WorkflowStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkflowType {
    PlanImplementReview,
    IssueTriage,
    Migration,
    ReleaseNotes,
    TestFailure,
    SecurityAudit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkflowStatus {
    Initialized,
    InProgress,
    AwaitingApproval,
    Completed,
    Failed,
    Cancelled,
}

impl WorkflowState {
    pub fn new(workflow_type: WorkflowType, session_id: impl Into<String>) -> Self {
        Self {
            workflow_type,
            session_id: session_id.into(),
            plan: None,
            review_result: None,
            current_step: None,
            checkpoints_created: Vec::new(),
            status: WorkflowStatus::Initialized,
        }
    }

    pub fn with_plan(mut self, plan: Plan) -> Self {
        self.plan = Some(plan);
        self
    }

    pub fn start(&mut self) {
        self.status = WorkflowStatus::InProgress;
    }

    pub fn pause_for_approval(&mut self) {
        self.status = WorkflowStatus::AwaitingApproval;
    }

    pub fn complete(&mut self) {
        self.status = WorkflowStatus::Completed;
    }

    pub fn fail(&mut self) {
        self.status = WorkflowStatus::Failed;
    }
}

fn generate_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("id_{}_{}", duration.as_nanos(), rand_u32())
}

fn rand_u32() -> u32 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    RandomState::new().build_hasher().finish() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plan_new() {
        let plan = Plan::new("Test Plan", PathBuf::from("/tmp"));
        assert_eq!(plan.title, "Test Plan");
        assert!(!plan.approved);
        assert!(plan.steps.is_empty());
    }

    #[test]
    fn test_plan_add_step() {
        let mut plan = Plan::new("Test", PathBuf::from("/tmp"));
        plan.add_step("First step", vec![]);
        plan.add_step("Second step", vec!["step_1".to_string()]);

        assert_eq!(plan.steps.len(), 2);
        assert_eq!(plan.steps[0].description, "First step");
    }

    #[test]
    fn test_plan_approve() {
        let mut plan = Plan::new("Test", PathBuf::from("/tmp"));
        assert!(!plan.approved);

        plan.approve("user@example.com");
        assert!(plan.approved);
        assert_eq!(plan.approved_by, Some("user@example.com".to_string()));
    }

    #[test]
    fn test_plan_mark_step_completed() {
        let mut plan = Plan::new("Test", PathBuf::from("/tmp"));
        plan.add_step("Test step", vec![]);
        plan.mark_step_completed("step_1");

        assert_eq!(plan.steps[0].status, StepStatus::Completed);
    }

    #[test]
    fn test_plan_to_markdown() {
        let mut plan = Plan::new("Test Plan", PathBuf::from("/tmp"));
        plan.add_step("Do something", vec![]);
        let md = plan.to_markdown();

        assert!(md.contains("Test Plan"));
        assert!(md.contains("Do something"));
    }

    #[test]
    fn test_review_result_new() {
        let result = ReviewResult::new("test-session");
        assert_eq!(result.session_id, "test-session");
        assert!(result.findings.is_empty());
    }

    #[test]
    fn test_review_result_counts() {
        let mut result = ReviewResult::new("test");
        result.add_finding(ReviewFinding {
            id: "1".to_string(),
            severity: FindingSeverity::Critical,
            category: "security".to_string(),
            file: Some("auth.rs".to_string()),
            line: Some(42),
            title: "SQL Injection".to_string(),
            description: "Found SQL injection".to_string(),
            suggestion: None,
        });
        result.add_finding(ReviewFinding {
            id: "2".to_string(),
            severity: FindingSeverity::High,
            category: "security".to_string(),
            file: None,
            line: None,
            title: "Weak crypto".to_string(),
            description: "Using weak encryption".to_string(),
            suggestion: None,
        });

        assert_eq!(result.critical_count(), 1);
        assert_eq!(result.high_count(), 1);
    }

    #[test]
    fn test_workflow_state_new() {
        let state = WorkflowState::new(WorkflowType::PlanImplementReview, "session-1");
        assert_eq!(state.workflow_type, WorkflowType::PlanImplementReview);
        assert_eq!(state.status, WorkflowStatus::Initialized);
    }

    #[test]
    fn test_workflow_state_lifecycle() {
        let mut state = WorkflowState::new(WorkflowType::PlanImplementReview, "session-1");
        state.start();
        assert_eq!(state.status, WorkflowStatus::InProgress);

        state.pause_for_approval();
        assert_eq!(state.status, WorkflowStatus::AwaitingApproval);

        state.complete();
        assert_eq!(state.status, WorkflowStatus::Completed);
    }

    // Task 178: Plan → implement → review workflow tests

    #[test]
    fn test_plan_step_dependencies() {
        let mut plan = Plan::new("Multi-step Plan", PathBuf::from("/project"));
        plan.add_step("Setup", vec![]);
        plan.add_step("Implement feature", vec!["step_1".to_string()]);
        plan.add_step("Test", vec!["step_2".to_string()]);

        // First step should be executable
        assert!(plan.can_execute_step("step_1"));

        // Second step depends on first - not executable yet
        assert!(!plan.can_execute_step("step_2"));

        // Complete first step
        plan.mark_step_completed("step_1");

        // Now second step should be executable
        assert!(plan.can_execute_step("step_2"));
    }

    #[test]
    fn test_plan_workflow_chain() {
        let mut plan = Plan::new("Implement Feature", PathBuf::from("/tmp"));
        plan.add_step("Create checkpoint", vec![]);
        plan.add_step("Make changes", vec!["step_1".to_string()]);
        plan.add_step("Run tests", vec!["step_2".to_string()]);
        plan.add_step("Review", vec!["step_3".to_string()]);

        // Complete the chain (4 steps total, marking first 3 complete)
        plan.mark_step_completed("step_1");
        plan.mark_step_completed("step_2");
        plan.mark_step_completed("step_3");

        assert_eq!(plan.completed_count(), 3);
        assert_eq!(plan.pending_count(), 1); // step_4 still pending
    }

    #[test]
    fn test_plan_save_and_load() {
        let mut plan = Plan::new("Save Test", PathBuf::from("/tmp"));
        plan.add_step("Step 1", vec![]);
        plan.add_step("Step 2", vec!["step_1".to_string()]);
        plan.approve("tester");

        let json = serde_json::to_string(&plan).unwrap();
        let loaded: Plan = serde_json::from_str(&json).unwrap();

        assert_eq!(loaded.title, plan.title);
        assert_eq!(loaded.steps.len(), plan.steps.len());
        assert!(loaded.approved);
    }

    #[test]
    fn test_workflow_with_plan_and_review() {
        let plan = Plan::new("Full Workflow", PathBuf::from("/project"))
            .with_description("Complete workflow test");

        let review = ReviewResult::new("workflow-session");

        let mut state =
            WorkflowState::new(WorkflowType::PlanImplementReview, "test-1").with_plan(plan);

        state.review_result = Some(review);
        state.start();

        assert!(state.plan.is_some());
        assert!(state.review_result.is_some());
        assert_eq!(state.status, WorkflowStatus::InProgress);
    }

    #[test]
    fn test_workflow_status_transitions() {
        let mut state = WorkflowState::new(WorkflowType::PlanImplementReview, "test");

        // Initial -> InProgress
        state.start();
        assert_eq!(state.status, WorkflowStatus::InProgress);

        // InProgress -> AwaitingApproval
        state.pause_for_approval();
        assert_eq!(state.status, WorkflowStatus::AwaitingApproval);

        // AwaitingApproval -> InProgress (approved and resumed)
        state.start();
        assert_eq!(state.status, WorkflowStatus::InProgress);

        // InProgress -> Completed
        state.complete();
        assert_eq!(state.status, WorkflowStatus::Completed);
    }

    #[test]
    fn test_workflow_failure_handling() {
        let mut state = WorkflowState::new(WorkflowType::PlanImplementReview, "test");
        state.start();

        // Simulate failure
        state.fail();
        assert_eq!(state.status, WorkflowStatus::Failed);
    }

    #[test]
    fn test_review_result_markdown_output() {
        let mut result = ReviewResult::new("pr-123");
        result.diff_stats = DiffStats {
            files_changed: 5,
            insertions: 100,
            deletions: 20,
        };
        result.summary = "Code review completed with 2 critical findings".to_string();

        result.add_finding(ReviewFinding {
            id: "f1".to_string(),
            severity: FindingSeverity::Critical,
            category: "security".to_string(),
            file: Some("auth.rs".to_string()),
            line: Some(100),
            title: "SQL Injection Vulnerability".to_string(),
            description: "User input directly concatenated into SQL query".to_string(),
            suggestion: Some("Use parameterized queries".to_string()),
        });

        let md = result.to_markdown();

        assert!(md.contains("SQL Injection"));
        assert!(md.contains("auth.rs:100"));
        assert!(md.contains("CRITICAL"));
        // The markdown shows "Files changed: 5 | Insertions: +100 | Deletions: -20"
        assert!(md.contains("5") && md.contains("Insertions:"));
    }

    #[test]
    fn test_diff_stats_serialization() {
        let stats = DiffStats {
            files_changed: 10,
            insertions: 500,
            deletions: 100,
        };

        let json = serde_json::to_string(&stats).unwrap();
        let parsed: DiffStats = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.files_changed, 10);
        assert_eq!(parsed.insertions, 500);
        assert_eq!(parsed.deletions, 100);
    }

    #[test]
    fn test_workflow_type_variants() {
        let types = vec![
            WorkflowType::PlanImplementReview,
            WorkflowType::IssueTriage,
            WorkflowType::Migration,
            WorkflowType::ReleaseNotes,
            WorkflowType::TestFailure,
            WorkflowType::SecurityAudit,
        ];

        assert_eq!(types.len(), 6);

        for t in types {
            let json = serde_json::to_string(&t).unwrap();
            let parsed: WorkflowType = serde_json::from_str(&json).unwrap();
            assert_eq!(t, parsed);
        }
    }

    #[test]
    fn test_workflow_status_variants() {
        let statuses = vec![
            WorkflowStatus::Initialized,
            WorkflowStatus::InProgress,
            WorkflowStatus::AwaitingApproval,
            WorkflowStatus::Completed,
            WorkflowStatus::Failed,
            WorkflowStatus::Cancelled,
        ];

        assert_eq!(statuses.len(), 6);

        for s in statuses {
            let json = serde_json::to_string(&s).unwrap();
            let parsed: WorkflowStatus = serde_json::from_str(&json).unwrap();
            assert_eq!(s, parsed);
        }
    }

    #[test]
    fn test_plan_markdown_contains_all_step_statuses() {
        let mut plan = Plan::new("Status Test", PathBuf::from("/tmp"));
        plan.add_step("Pending step", vec![]);
        plan.add_step("In progress step", vec![]);
        plan.add_step("Completed step", vec![]);

        plan.mark_step_in_progress("step_2");
        plan.mark_step_completed("step_3");

        let md = plan.to_markdown();

        assert!(md.contains("[ ]")); // Pending
        assert!(md.contains("[>]")); // InProgress
        assert!(md.contains("[x]")); // Completed
    }

    #[test]
    fn test_checkpoints_created_in_workflow() {
        let mut state = WorkflowState::new(WorkflowType::PlanImplementReview, "test");
        state.start();

        state.checkpoints_created.push("checkpoint-1".to_string());
        state.checkpoints_created.push("checkpoint-2".to_string());

        assert_eq!(state.checkpoints_created.len(), 2);
    }

    #[test]
    fn test_workflow_with_checkpoints() {
        let plan = Plan::new("Checkpoint Workflow", PathBuf::from("/project"));
        let mut state =
            WorkflowState::new(WorkflowType::PlanImplementReview, "test").with_plan(plan);

        state.start();
        state
            .checkpoints_created
            .push("ckpt-before-changes".to_string());

        assert_eq!(state.checkpoints_created.len(), 1);
        assert_eq!(state.status, WorkflowStatus::InProgress);
    }
}
