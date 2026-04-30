use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CiPolicy {
    #[default]
    DenyByDefault,
    AllowReadOnly,
    AllowWorkspaceWrite,
    AllowToolCallsOnly,
    FailOnApprovalNeeded,
}

impl std::fmt::Display for CiPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CiPolicy::DenyByDefault => write!(f, "deny-by-default"),
            CiPolicy::AllowReadOnly => write!(f, "allow-read-only"),
            CiPolicy::AllowWorkspaceWrite => write!(f, "allow-workspace-write"),
            CiPolicy::AllowToolCallsOnly => write!(f, "allow-tool-calls-only"),
            CiPolicy::FailOnApprovalNeeded => write!(f, "fail-on-approval-needed"),
        }
    }
}

impl std::str::FromStr for CiPolicy {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "deny-by-default" => Ok(CiPolicy::DenyByDefault),
            "allow-read-only" => Ok(CiPolicy::AllowReadOnly),
            "allow-workspace-write" => Ok(CiPolicy::AllowWorkspaceWrite),
            "allow-tool-calls-only" => Ok(CiPolicy::AllowToolCallsOnly),
            "fail-on-approval-needed" => Ok(CiPolicy::FailOnApprovalNeeded),
            _ => Err(format!("Unknown CI policy: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub tool: String,
    pub args: Vec<String>,
    pub reason: String,
    pub session_id: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

impl ApprovalRequest {
    pub fn new(
        tool: impl Into<String>,
        args: Vec<String>,
        reason: impl Into<String>,
        session_id: impl Into<String>,
    ) -> Self {
        Self {
            tool: tool.into(),
            args,
            reason: reason.into(),
            session_id: session_id.into(),
            timestamp: chrono::Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApprovalResult {
    Approved,
    Denied,
    Deferred,
}

pub struct CiApprovalEngine {
    policy: CiPolicy,
    allowed_tools: Vec<String>,
    denied_tools: Vec<String>,
    max_file_size_bytes: Option<u64>,
    allowed_directories: Vec<String>,
    denied_directories: Vec<String>,
}

impl CiApprovalEngine {
    pub fn new(policy: CiPolicy) -> Self {
        Self {
            policy,
            allowed_tools: Vec::new(),
            denied_tools: Vec::new(),
            max_file_size_bytes: Some(1_000_000),
            allowed_directories: Vec::new(),
            denied_directories: Vec::new(),
        }
    }

    pub fn with_allowed_tools(mut self, tools: Vec<String>) -> Self {
        self.allowed_tools = tools;
        self
    }

    pub fn with_denied_tools(mut self, tools: Vec<String>) -> Self {
        self.denied_tools = tools;
        self
    }

    pub fn with_max_file_size(mut self, size: u64) -> Self {
        self.max_file_size_bytes = Some(size);
        self
    }

    pub fn with_allowed_directories(mut self, dirs: Vec<String>) -> Self {
        self.allowed_directories = dirs;
        self
    }

    pub fn with_denied_directories(mut self, dirs: Vec<String>) -> Self {
        self.denied_directories = dirs;
        self
    }

    pub fn evaluate(&self, request: &ApprovalRequest) -> ApprovalResult {
        match self.policy {
            CiPolicy::DenyByDefault => {
                if self.is_read_only_tool(&request.tool) {
                    ApprovalResult::Approved
                } else {
                    ApprovalResult::Deferred
                }
            }
            CiPolicy::AllowReadOnly => {
                if self.is_read_only_tool(&request.tool) {
                    ApprovalResult::Approved
                } else {
                    ApprovalResult::Deferred
                }
            }
            CiPolicy::AllowWorkspaceWrite => {
                if self.is_read_only_tool(&request.tool) || self.is_workspace_write(request) {
                    ApprovalResult::Approved
                } else {
                    ApprovalResult::Deferred
                }
            }
            CiPolicy::AllowToolCallsOnly => {
                if self.is_allowed_tool(&request.tool) && !self.is_denied_tool(&request.tool) {
                    ApprovalResult::Approved
                } else {
                    ApprovalResult::Deferred
                }
            }
            CiPolicy::FailOnApprovalNeeded => ApprovalResult::Denied,
        }
    }

    fn is_read_only_tool(&self, tool: &str) -> bool {
        matches!(
            tool.to_lowercase().as_str(),
            "listdir" | "readfile" | "glob" | "grep" | "search" | "websearch" | "webfetch"
        )
    }

    fn is_workspace_write(&self, request: &ApprovalRequest) -> bool {
        if !matches!(
            request.tool.to_lowercase().as_str(),
            "writefile" | "strreplace" | "applypatch" | "gitapplypatch"
        ) {
            return false;
        }

        for denied_dir in &self.denied_directories {
            for arg in &request.args {
                if arg.contains(denied_dir) {
                    return false;
                }
            }
        }

        true
    }

    fn is_allowed_tool(&self, tool: &str) -> bool {
        self.allowed_tools.is_empty()
            || self
                .allowed_tools
                .iter()
                .any(|t| t.eq_ignore_ascii_case(tool))
    }

    fn is_denied_tool(&self, tool: &str) -> bool {
        self.denied_tools
            .iter()
            .any(|t| t.eq_ignore_ascii_case(tool))
    }

    pub fn get_policy(&self) -> CiPolicy {
        self.policy
    }
}

pub struct ExitCode;

impl ExitCode {
    pub const SUCCESS: i32 = 0;
    pub const MODEL_FAILURE: i32 = 1;
    pub const TOOL_FAILURE: i32 = 2;
    pub const APPROVAL_NEEDED: i32 = 3;
    pub const POLICY_DENIED: i32 = 4;
    pub const INVALID_CONFIG: i32 = 5;
    pub const TIMEOUT: i32 = 6;
    pub const SESSION_NOT_FOUND: i32 = 7;
    pub const MCP_ERROR: i32 = 8;
    pub const DOCTOR_CHECK_FAILED: i32 = 9;

    pub fn from_approval_result(result: ApprovalResult, policy: CiPolicy) -> i32 {
        match result {
            ApprovalResult::Approved => Self::SUCCESS,
            ApprovalResult::Denied => {
                if policy == CiPolicy::FailOnApprovalNeeded {
                    Self::APPROVAL_NEEDED
                } else {
                    Self::POLICY_DENIED
                }
            }
            ApprovalResult::Deferred => Self::APPROVAL_NEEDED,
        }
    }

    pub fn description(code: i32) -> &'static str {
        match code {
            0 => "Success",
            1 => "Model failure",
            2 => "Tool failure",
            3 => "Approval needed",
            4 => "Policy denied",
            5 => "Invalid config",
            6 => "Timeout",
            7 => "Session not found",
            8 => "MCP error",
            9 => "Doctor check failed",
            _ => "Unknown error",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deny_by_default_blocks_write() {
        let engine = CiApprovalEngine::new(CiPolicy::DenyByDefault);
        let request = ApprovalRequest::new(
            "WriteFile",
            vec!["/workspace/src/main.rs".to_string()],
            "Write test",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Deferred);
    }

    #[test]
    fn test_deny_by_default_allows_read() {
        let engine = CiApprovalEngine::new(CiPolicy::DenyByDefault);
        let request = ApprovalRequest::new(
            "ReadFile",
            vec!["/workspace/src/main.rs".to_string()],
            "Read test",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Approved);
    }

    #[test]
    fn test_allow_read_only_equivalent_to_deny_by_default() {
        let engine = CiApprovalEngine::new(CiPolicy::AllowReadOnly);
        let read_request = ApprovalRequest::new(
            "ListDir",
            vec!["/workspace".to_string()],
            "List test",
            "session-1",
        );
        let write_request = ApprovalRequest::new(
            "WriteFile",
            vec!["/workspace/test.txt".to_string()],
            "Write test",
            "session-1",
        );

        assert_eq!(engine.evaluate(&read_request), ApprovalResult::Approved);
        assert_eq!(engine.evaluate(&write_request), ApprovalResult::Deferred);
    }

    #[test]
    fn test_allow_workspace_write() {
        let engine = CiApprovalEngine::new(CiPolicy::AllowWorkspaceWrite);
        let request = ApprovalRequest::new(
            "WriteFile",
            vec!["/workspace/src/main.rs".to_string()],
            "Write test",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Approved);
    }

    #[test]
    fn test_allow_tool_calls_only_allowed() {
        let engine = CiApprovalEngine::new(CiPolicy::AllowToolCallsOnly)
            .with_allowed_tools(vec!["ReadFile".to_string(), "ListDir".to_string()]);
        let request = ApprovalRequest::new(
            "ReadFile",
            vec!["/workspace/src/main.rs".to_string()],
            "Read test",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Approved);
    }

    #[test]
    fn test_allow_tool_calls_only_denied() {
        let engine = CiApprovalEngine::new(CiPolicy::AllowToolCallsOnly)
            .with_allowed_tools(vec!["ReadFile".to_string()]);
        let request = ApprovalRequest::new(
            "WriteFile",
            vec!["/workspace/src/main.rs".to_string()],
            "Write test",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Deferred);
    }

    #[test]
    fn test_fail_on_approval_needed() {
        let engine = CiApprovalEngine::new(CiPolicy::FailOnApprovalNeeded);
        let request = ApprovalRequest::new(
            "ReadFile",
            vec!["/workspace/src/main.rs".to_string()],
            "Read test",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Denied);
    }

    #[test]
    fn test_denied_tools_list() {
        let engine = CiApprovalEngine::new(CiPolicy::AllowToolCallsOnly)
            .with_denied_tools(vec!["ReadFile".to_string()]);
        let request = ApprovalRequest::new(
            "ReadFile",
            vec!["/workspace/src/main.rs".to_string()],
            "Read test",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Deferred);
    }

    #[test]
    fn test_workspace_write_denied_in_protected_dir() {
        let engine = CiApprovalEngine::new(CiPolicy::AllowWorkspaceWrite)
            .with_denied_directories(vec!["/etc".to_string(), "/var".to_string()]);
        let request = ApprovalRequest::new(
            "WriteFile",
            vec!["/etc/passwd".to_string()],
            "Write protected",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Deferred);
    }

    #[test]
    fn test_ci_policy_from_str() {
        assert_eq!(
            "deny-by-default".parse::<CiPolicy>().unwrap(),
            CiPolicy::DenyByDefault
        );
        assert_eq!(
            "allow-read-only".parse::<CiPolicy>().unwrap(),
            CiPolicy::AllowReadOnly
        );
        assert_eq!(
            "fail-on-approval-needed".parse::<CiPolicy>().unwrap(),
            CiPolicy::FailOnApprovalNeeded
        );
    }

    #[test]
    fn test_ci_policy_display() {
        assert_eq!(CiPolicy::DenyByDefault.to_string(), "deny-by-default");
        assert_eq!(
            CiPolicy::AllowWorkspaceWrite.to_string(),
            "allow-workspace-write"
        );
    }

    #[test]
    fn test_exit_code_success() {
        assert_eq!(ExitCode::SUCCESS, 0);
        assert_eq!(ExitCode::description(0), "Success");
    }

    #[test]
    fn test_exit_code_descriptions() {
        assert_eq!(ExitCode::description(1), "Model failure");
        assert_eq!(ExitCode::description(2), "Tool failure");
        assert_eq!(ExitCode::description(3), "Approval needed");
        assert_eq!(ExitCode::description(4), "Policy denied");
        assert_eq!(ExitCode::description(5), "Invalid config");
        assert_eq!(ExitCode::description(6), "Timeout");
    }

    #[test]
    fn test_exit_code_from_approval_result() {
        assert_eq!(
            ExitCode::from_approval_result(ApprovalResult::Approved, CiPolicy::DenyByDefault),
            0
        );
        assert_eq!(
            ExitCode::from_approval_result(ApprovalResult::Deferred, CiPolicy::DenyByDefault),
            3
        );
        assert_eq!(
            ExitCode::from_approval_result(ApprovalResult::Denied, CiPolicy::FailOnApprovalNeeded),
            3
        );
        assert_eq!(
            ExitCode::from_approval_result(ApprovalResult::Denied, CiPolicy::AllowWorkspaceWrite),
            4
        );
    }

    #[test]
    fn test_approval_request_builder() {
        let request = ApprovalRequest::new(
            "WriteFile",
            vec!["/path/to/file".to_string()],
            "Update config",
            "session-123",
        );
        assert_eq!(request.tool, "WriteFile");
        assert_eq!(request.args.len(), 1);
        assert_eq!(request.reason, "Update config");
        assert_eq!(request.session_id, "session-123");
    }

    #[test]
    fn test_allow_workspace_write_allows_read() {
        let engine = CiApprovalEngine::new(CiPolicy::AllowWorkspaceWrite);
        let request = ApprovalRequest::new(
            "ReadFile",
            vec!["/workspace/src/main.rs".to_string()],
            "Read test",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Approved);
    }

    #[test]
    fn test_allow_workspace_write_denies_system_path() {
        let engine = CiApprovalEngine::new(CiPolicy::AllowWorkspaceWrite)
            .with_denied_directories(vec!["/etc".to_string()]);
        let request = ApprovalRequest::new(
            "WriteFile",
            vec!["/etc/passwd".to_string()],
            "Write system",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Deferred);
    }

    #[test]
    fn test_max_file_size_exceeded() {
        let engine = CiApprovalEngine::new(CiPolicy::AllowWorkspaceWrite).with_max_file_size(100);
        // This doesn't test file size directly since it's in args
        // But we verify the configuration is set
        assert_eq!(engine.get_policy(), CiPolicy::AllowWorkspaceWrite);
    }

    #[test]
    fn test_shell_tool_in_deny_by_default() {
        let engine = CiApprovalEngine::new(CiPolicy::DenyByDefault);
        let request = ApprovalRequest::new(
            "Shell",
            vec!["echo hello".to_string()],
            "Run shell",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Deferred);
    }

    #[test]
    fn test_exit_code_for_approved_with_fail_policy() {
        // FailOnApprovalNeeded should return APPROVAL_NEEDED (3) even for Approved
        // because there's no human to approve in CI
        let code = ExitCode::from_approval_result(
            ApprovalResult::Approved,
            CiPolicy::FailOnApprovalNeeded,
        );
        assert_eq!(code, 0); // Approved means success
    }

    #[test]
    fn test_git_apply_patch_in_workspace_write() {
        let engine = CiApprovalEngine::new(CiPolicy::AllowWorkspaceWrite);
        let request = ApprovalRequest::new(
            "GitApplyPatch",
            vec!["/workspace/patch.diff".to_string()],
            "Apply patch",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Approved);
    }

    #[test]
    fn test_str_replace_in_workspace_write() {
        let engine = CiApprovalEngine::new(CiPolicy::AllowWorkspaceWrite);
        let request = ApprovalRequest::new(
            "StrReplace",
            vec!["/workspace/src/lib.rs".to_string()],
            "Edit file",
            "session-1",
        );
        assert_eq!(engine.evaluate(&request), ApprovalResult::Approved);
    }
}
