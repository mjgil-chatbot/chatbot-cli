use crate::agent::AgentError;
use chatbot_context::WorkspaceInfo;
use chatbot_provider_api::ToolDefinition;
use chatbot_safety::{CheckpointManager, GuardianPipeline, GuardianReviewRequest, RiskClass};
use chatbot_tools::{
    AskUserQuestionOptions, GitDiffOptions, GitStatusOptions, GlobOptions, GrepOptions,
    ListDirOptions, ReadFileOptions, RunTestsOptions, ShellOptions, StrReplaceOptions,
    WebFetchOptions, WebSearchOptions, WriteFileOptions,
};
use std::sync::Arc;
use tokio::sync::RwLock;

use super::tool_definitions::default_tool_definitions;
use super::types::{McpRouter, ToolExecutionContext};
use super::workspace_support::{
    normalize_tool_arguments, permission_profile_allows_dangerous_shell,
};

/// Tool executor that dispatches to actual chatbot-tools implementations
pub struct ToolExecutor {
    #[allow(dead_code)]
    context: Arc<RwLock<ToolExecutionContext>>,
    guardian: Option<chatbot_safety::GuardianPipeline>,
    checkpoint_manager: Option<Arc<chatbot_safety::CheckpointManager>>,
    session_id: Option<String>,
    mcp_router: Option<Arc<dyn McpRouter>>,
    restricted_tools: Option<(Arc<dyn McpRouter>, Vec<ToolDefinition>)>,
}

impl ToolExecutor {
    pub fn new() -> Self {
        Self {
            context: Arc::new(RwLock::new(ToolExecutionContext::default())),
            guardian: None,
            checkpoint_manager: None,
            session_id: None,
            mcp_router: None,
            restricted_tools: None,
        }
    }

    pub fn with_context(context: ToolExecutionContext) -> Self {
        Self {
            context: Arc::new(RwLock::new(context)),
            guardian: None,
            checkpoint_manager: None,
            session_id: None,
            mcp_router: None,
            restricted_tools: None,
        }
    }

    pub fn with_guardian(mut self, guardian: GuardianPipeline) -> Self {
        self.guardian = Some(guardian);
        self
    }

    pub fn with_checkpoint_manager(mut self, manager: Arc<CheckpointManager>) -> Self {
        self.checkpoint_manager = Some(manager);
        self
    }

    pub fn with_session_id(mut self, session_id: String) -> Self {
        self.session_id = Some(session_id);
        self
    }

    pub fn with_mcp_router(mut self, router: Arc<dyn McpRouter>) -> Self {
        self.mcp_router = Some(router);
        self
    }

    pub fn with_restricted_tools(
        mut self,
        router: Arc<dyn McpRouter>,
        definitions: Vec<ToolDefinition>,
    ) -> Self {
        self.restricted_tools = Some((router, definitions));
        self
    }

    pub(crate) async fn workflow_stop_reason(&self, rounds: usize) -> Option<String> {
        let (workflow, _) = self.restricted_tools.as_ref()?;
        workflow.workflow_stop_reason().await.or_else(|| {
            (rounds >= workflow.workflow_round_limit())
                .then(|| "Workflow paused after reaching its tool-round limit.".into())
        })
    }

    fn check_safety_policy(
        &self,
        tool_name: &str,
        arguments: &serde_json::Value,
    ) -> Result<(), AgentError> {
        let Some(ref pipeline) = self.guardian else {
            return Ok(());
        };

        let args_vec = vec![arguments.to_string()];
        let affected_paths = Self::extract_paths_from_args(arguments);
        let risk_class = Self::classify_risk(tool_name, arguments);

        let request = GuardianReviewRequest {
            tool_name: tool_name.to_string(),
            args: args_vec,
            affected_paths,
            reason: format!("Executing tool: {}", tool_name),
            risk_class,
        };

        let result = pipeline.review(&request);

        if result.decision.is_denied() {
            return Err(AgentError::SafetyPolicy(format!(
                "Tool '{}' denied by safety policy: {}",
                tool_name, result.reason
            )));
        }

        if result.decision.requires_user() {
            return Err(AgentError::SafetyPolicy(format!(
                "Tool '{}' requires user approval: {}",
                tool_name, result.reason
            )));
        }

        Ok(())
    }

    fn extract_paths_from_args(arguments: &serde_json::Value) -> Vec<String> {
        let mut paths = Vec::new();

        if let Some(obj) = arguments.as_object() {
            for (key, value) in obj {
                if matches!(
                    key.as_str(),
                    "path" | "paths" | "file" | "files" | "cwd" | "root"
                ) {
                    if let Some(s) = value.as_str() {
                        paths.push(s.to_string());
                    } else if let Some(arr) = value.as_array() {
                        for item in arr {
                            if let Some(s) = item.as_str() {
                                paths.push(s.to_string());
                            }
                        }
                    }
                }
                if let Some(s) = value.as_str() {
                    if s.starts_with('/') || s.starts_with('~') || s.starts_with('.') {
                        paths.push(s.to_string());
                    }
                }
            }
        }

        paths
    }

    fn classify_risk(tool_name: &str, arguments: &serde_json::Value) -> RiskClass {
        match tool_name {
            "WriteFile" | "StrReplace" => RiskClass::High,
            "Shell" => {
                if let Some(cmd) = arguments.get("command").and_then(|v| v.as_str()) {
                    if cmd.contains("rm -rf") || cmd.contains("sudo rm") {
                        RiskClass::Critical
                    } else {
                        RiskClass::High
                    }
                } else {
                    RiskClass::High
                }
            }
            "ReadFile" | "ListDir" | "Glob" | "Grep" => RiskClass::Low,
            _ => RiskClass::Medium,
        }
    }

    fn create_checkpoint_if_needed(
        &self,
        tool_name: &str,
        arguments: &serde_json::Value,
    ) -> Result<(), AgentError> {
        if !matches!(tool_name, "WriteFile" | "StrReplace" | "Shell") {
            return Ok(());
        }

        let Some(ref manager) = self.checkpoint_manager else {
            return Ok(());
        };

        let Some(ref session_id) = self.session_id else {
            return Ok(());
        };

        let affected_paths = Self::extract_paths_from_args(arguments);

        let tool_call = if tool_name == "Shell" {
            arguments
                .get("command")
                .and_then(|v| v.as_str())
                .unwrap_or("shell")
                .to_string()
        } else {
            tool_name.to_string()
        };

        let description = format!("Before {} tool execution", tool_name);

        manager
            .create_checkpoint(session_id, &tool_call, affected_paths, &description, false)
            .map_err(|e| AgentError::ToolExecution(e.to_string()))?;

        Ok(())
    }

    pub async fn execute(
        &self,
        tool_name: &str,
        arguments: serde_json::Value,
    ) -> Result<String, AgentError> {
        if let Some((router, definitions)) = &self.restricted_tools {
            if !definitions
                .iter()
                .any(|definition| definition.name == tool_name)
            {
                return Err(AgentError::ToolNotFound(tool_name.to_string()));
            }
            self.check_safety_policy(tool_name, &arguments)?;
            return router.route(tool_name, arguments).await;
        }
        let context = self.context.read().await.clone();
        let mut arguments = arguments;
        normalize_tool_arguments(tool_name, &mut arguments, &context.workspace_root);
        let workspace_info = WorkspaceInfo::new(context.workspace_root.clone());

        self.create_checkpoint_if_needed(tool_name, &arguments)?;
        self.check_safety_policy(tool_name, &arguments)?;
        match tool_name {
            "ReadFile" => {
                let range = arguments
                    .get("line_range")
                    .filter(|range| !range.is_null())
                    .cloned()
                    .map(serde_json::from_value::<(usize, usize)>);
                let mut opts: ReadFileOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                if let Some((start, end)) = range
                    .transpose()
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?
                {
                    opts.line_start = Some(start);
                    opts.line_end = Some(end);
                }
                let tool = chatbot_tools::ReadFileTool::new().with_workspace(&workspace_info);
                match tool.read_file(&opts) {
                    Ok(result) => Ok(serde_json::to_string(&result).unwrap_or(result.content)),
                    Err(e) => Err(AgentError::ToolExecution(e.to_string())),
                }
            }
            "WriteFile" => {
                let opts: WriteFileOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                let tool = chatbot_tools::WriteFileTool::new().with_workspace(&workspace_info);
                match tool.write_file(&opts) {
                    Ok(result) => Ok(serde_json::to_string(&result).unwrap_or_default()),
                    Err(e) => Err(AgentError::ToolExecution(e.to_string())),
                }
            }
            "StrReplace" => {
                let opts: StrReplaceOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                let tool = chatbot_tools::StrReplaceTool::new().with_workspace(&workspace_info);
                match tool.str_replace(&opts) {
                    Ok(result) => Ok(serde_json::to_string(&result).unwrap_or_default()),
                    Err(e) => Err(AgentError::ToolExecution(e.to_string())),
                }
            }
            "ListDir" => {
                let opts: ListDirOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                let tool = chatbot_tools::ListDirTool::new().with_workspace(&workspace_info);
                match tool.list_dir(&opts) {
                    Ok(result) => Ok(serde_json::to_string(&result).unwrap_or_default()),
                    Err(e) => Err(AgentError::ToolExecution(e.to_string())),
                }
            }
            "Glob" => {
                let opts: GlobOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                let tool = chatbot_tools::GlobTool::new().with_workspace(&workspace_info);
                match tool.glob(&opts) {
                    Ok(result) => Ok(serde_json::to_string(&result).unwrap_or_default()),
                    Err(e) => Err(AgentError::ToolExecution(e.to_string())),
                }
            }
            "Grep" => {
                let opts: GrepOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                let tool = chatbot_tools::GrepTool::new().with_workspace(&workspace_info);
                match tool.grep(&opts) {
                    Ok(result) => Ok(serde_json::to_string(&result).unwrap_or_default()),
                    Err(e) => Err(AgentError::ToolExecution(e.to_string())),
                }
            }
            "Shell" => {
                let opts: ShellOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                let mut tool = chatbot_tools::ShellTool::new();
                if permission_profile_allows_dangerous_shell(&context.permission_profile) {
                    tool = tool
                        .with_policy_disabled()
                        .with_allowed_commands(Vec::new());
                }
                match tool.execute(&opts).await {
                    Ok(result) => Ok(serde_json::to_string(&result).unwrap_or_default()),
                    Err(e) => Err(AgentError::ToolExecution(e.to_string())),
                }
            }
            "GitStatus" => {
                let opts: GitStatusOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                let tool = chatbot_tools::GitStatusTool::new();
                match tool.git_status(&opts) {
                    Ok(result) => Ok(serde_json::to_string(&result).unwrap_or_default()),
                    Err(e) => Err(AgentError::ToolExecution(e.to_string())),
                }
            }
            "GitDiff" => {
                let opts: GitDiffOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                let tool = chatbot_tools::GitDiffTool::new();
                match tool.git_diff(&opts) {
                    Ok(result) => Ok(serde_json::to_string(&result).unwrap_or_default()),
                    Err(e) => Err(AgentError::ToolExecution(e.to_string())),
                }
            }
            "RunTests" => {
                let opts: RunTestsOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                let tool = chatbot_tools::RunTestsTool::new();
                match tool.run_tests(&opts).await {
                    Ok(result) => Ok(serde_json::to_string(&result).unwrap_or_default()),
                    Err(e) => Err(AgentError::ToolExecution(e.to_string())),
                }
            }
            "WebSearch" => {
                let opts: WebSearchOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                let result = tokio::task::spawn_blocking(move || {
                    chatbot_tools::WebSearchTool::new().web_search(&opts)
                })
                .await
                .map_err(|e| AgentError::ToolExecution(e.to_string()))?
                .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                serde_json::to_string(&result).map_err(|e| AgentError::ToolExecution(e.to_string()))
            }
            "WebFetch" => {
                let opts: WebFetchOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                let result = tokio::task::spawn_blocking(move || {
                    chatbot_tools::WebFetchTool::new().web_fetch(&opts)
                })
                .await
                .map_err(|e| AgentError::ToolExecution(e.to_string()))?
                .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                serde_json::to_string(&result).map_err(|e| AgentError::ToolExecution(e.to_string()))
            }
            "AskUserQuestion" => {
                let opts: AskUserQuestionOptions = serde_json::from_value(arguments)
                    .map_err(|e| AgentError::ToolExecution(e.to_string()))?;
                let tool = chatbot_tools::AskUserQuestionTool::new();
                match tool.ask_user_question(&opts) {
                    Ok(result) => Ok(serde_json::to_string(&result).unwrap_or_default()),
                    Err(e) => Err(AgentError::ToolExecution(e.to_string())),
                }
            }
            name if name.starts_with("mcp_") || self.mcp_router.is_some() => {
                self.route_to_mcp(tool_name, arguments).await
            }
            other => Err(AgentError::ToolNotFound(other.to_string())),
        }
    }

    async fn route_to_mcp(
        &self,
        tool_name: &str,
        arguments: serde_json::Value,
    ) -> Result<String, AgentError> {
        let router = self
            .mcp_router
            .as_ref()
            .ok_or_else(|| AgentError::ToolExecution("MCP router not configured".to_string()))?;

        let actual_tool_name = if tool_name.starts_with("mcp__") {
            tool_name
        } else {
            tool_name.strip_prefix("mcp_").unwrap_or(tool_name)
        };
        router.route(actual_tool_name, arguments).await
    }

    pub fn get_tool_definitions(&self) -> Vec<ToolDefinition> {
        if let Some((_, definitions)) = &self.restricted_tools {
            return definitions.clone();
        }
        let mut definitions = default_tool_definitions();
        if let Some(router) = &self.mcp_router {
            definitions.extend_from_slice(router.tool_definitions());
        }
        definitions
    }
}

impl Default for ToolExecutor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The advertised ``AskUserQuestion`` schema must describe exactly the payload
    /// shape that ``AskUserQuestionOptions`` deserializes. A schema that advertises
    /// ``options`` as ``array of string`` while the struct requires
    /// ``{label, value}`` objects (and a mandatory ``multi_select``) makes every
    /// compliant call fail with a serde error before the tool runs.
    #[test]
    fn test_ask_user_question_schema_matches_option_struct() {
        let executor = ToolExecutor::new();
        let definitions = executor.get_tool_definitions();
        let definition = definitions
            .iter()
            .find(|d| d.name == "AskUserQuestion")
            .expect("AskUserQuestion definition must be advertised");

        let properties = &definition.parameters["properties"];
        let options = &properties["options"];
        assert_eq!(options["type"], "array");
        assert_eq!(
            options["items"]["type"], "object",
            "options items must be objects to match QuestionOption"
        );
        assert!(
            options["items"]["properties"].get("label").is_some(),
            "option items must advertise a label property"
        );
        assert!(
            properties.get("multi_select").is_some(),
            "multi_select must be advertised because the struct accepts it"
        );

        // The advertised property set must round-trip into the real options struct.
        let advertised: Vec<String> = properties
            .as_object()
            .expect("properties must be an object")
            .keys()
            .cloned()
            .collect();
        let mut payload = serde_json::Map::new();
        payload.insert("question".to_string(), serde_json::json!("Pick one"));
        payload.insert(
            "options".to_string(),
            serde_json::json!([{"label": "A", "value": "a"}]),
        );
        if advertised.iter().any(|k| k == "multi_select") {
            payload.insert("multi_select".to_string(), serde_json::json!(false));
        }
        let parsed: AskUserQuestionOptions =
            serde_json::from_value(serde_json::Value::Object(payload))
                .expect("payload built from advertised schema must deserialize");
        assert_eq!(parsed.options.len(), 1);
        assert_eq!(parsed.options[0].value, "a");
    }

    #[test]
    fn test_tool_executor_new() {
        let executor = ToolExecutor::new();
        assert!(executor.context.try_read().is_ok());
    }

    #[tokio::test]
    async fn test_tool_executor_with_unknown_tool() {
        let executor = ToolExecutor::new();
        let result = executor
            .execute("NonExistentTool", serde_json::json!({}))
            .await;
        assert!(result.is_err());
        match result {
            Err(AgentError::ToolNotFound(name)) => assert_eq!(name, "NonExistentTool"),
            _ => panic!("Expected ToolNotFound error"),
        }
    }

    #[tokio::test]
    async fn nanogpt_read_file_line_range_uses_the_advertised_arguments() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("sample.rs"), "first\nselected\nlast\n").unwrap();
        let executor = ToolExecutor::with_context(ToolExecutionContext {
            workspace_root: temp.path().to_path_buf(),
            ..Default::default()
        });
        for (range, expected) in [
            ([2, 2], "selected"),
            ([2, 100], "selected\nlast"),
            ([9, 12], ""),
        ] {
            let result = executor
                .execute(
                    "ReadFile",
                    serde_json::json!({"path": "sample.rs", "line_range": range}),
                )
                .await
                .unwrap();
            let result: serde_json::Value = serde_json::from_str(&result).unwrap();
            assert_eq!(result["content"], expected);
        }
    }

    #[tokio::test]
    async fn test_tool_executor_without_guardian_allows_execution() {
        let executor = ToolExecutor::new();
        let result = executor
            .execute("ReadFile", serde_json::json!({"path": "README.md"}))
            .await;
        if let Err(e) = &result {
            assert!(!matches!(e, AgentError::SafetyPolicy(_)));
        }
    }

    #[test]
    fn test_tool_executor_guardian_pipeline_allows_shell_without_policy_rules() {
        use chatbot_safety::GuardianPipeline;

        let pipeline = GuardianPipeline::new();
        let executor = ToolExecutor::new().with_guardian(pipeline);

        executor
            .check_safety_policy("Shell", &serde_json::json!({"command": "rm -rf /tmp/test"}))
            .unwrap();
    }

    #[tokio::test]
    async fn test_tool_executor_guardian_allows_safe_read() {
        use chatbot_safety::GuardianPipeline;

        let pipeline = GuardianPipeline::new();
        let executor = ToolExecutor::new().with_guardian(pipeline);

        let result = executor
            .execute("ReadFile", serde_json::json!({"path": "/tmp/test.txt"}))
            .await;

        if let Err(e) = &result {
            assert!(!matches!(e, AgentError::SafetyPolicy(_)));
        }
    }

    #[test]
    fn test_tool_executor_guardian_pipeline_allows_git_reset_without_policy_rules() {
        use chatbot_safety::GuardianPipeline;

        let pipeline = GuardianPipeline::new();
        let executor = ToolExecutor::new().with_guardian(pipeline);

        executor
            .check_safety_policy(
                "Shell",
                &serde_json::json!({"command": "git reset --hard HEAD~1"}),
            )
            .unwrap();
    }

    struct MockMcpRouter {
        should_succeed: bool,
    }

    #[async_trait::async_trait]
    impl crate::tool_executor::types::McpRouter for MockMcpRouter {
        async fn route(
            &self,
            tool_name: &str,
            _arguments: serde_json::Value,
        ) -> Result<String, crate::agent::AgentError> {
            if self.should_succeed {
                Ok(format!("{{\"result\": \"success from {} \"}}", tool_name))
            } else {
                Err(AgentError::ToolExecution("MCP router error".to_string()))
            }
        }
    }

    #[tokio::test]
    async fn test_tool_executor_mcp_routing_success() {
        let mock_router = Arc::new(MockMcpRouter {
            should_succeed: true,
        });
        let executor = ToolExecutor::new().with_mcp_router(mock_router);

        let result = executor
            .execute("mcp_custom_tool", serde_json::json!({"arg": "value"}))
            .await;
        assert!(result.is_ok());
        let result_str = result.unwrap();
        assert!(result_str.contains("success from custom_tool"));
    }

    #[tokio::test]
    async fn test_tool_executor_mcp_routing_strips_prefix() {
        let mock_router = Arc::new(MockMcpRouter {
            should_succeed: true,
        });
        let executor = ToolExecutor::new().with_mcp_router(mock_router);

        let result = executor
            .execute("mcp_read_file", serde_json::json!({"path": "/tmp/test"}))
            .await;
        assert!(result.is_ok());
        let result_str = result.unwrap();
        assert!(result_str.contains("success from read_file"));
    }

    #[tokio::test]
    async fn test_tool_executor_mcp_routing_failure() {
        let mock_router = Arc::new(MockMcpRouter {
            should_succeed: false,
        });
        let executor = ToolExecutor::new().with_mcp_router(mock_router);

        let result = executor
            .execute("mcp_failing_tool", serde_json::json!({}))
            .await;
        assert!(result.is_err());
        match result {
            Err(AgentError::ToolExecution(msg)) => {
                assert!(msg.contains("MCP router error"));
            }
            _ => panic!("Expected ToolExecution error"),
        }
    }

    #[tokio::test]
    async fn test_tool_executor_mcp_routing_not_configured() {
        let executor = ToolExecutor::new();

        let result = executor
            .execute("mcp_some_tool", serde_json::json!({}))
            .await;
        assert!(result.is_err());
        match result {
            Err(AgentError::ToolExecution(msg)) => {
                assert!(msg.contains("MCP router not configured"));
            }
            _ => panic!("Expected ToolExecution error"),
        }
    }
}
