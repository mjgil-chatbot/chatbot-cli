use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct SubagentId(pub String);

impl fmt::Display for SubagentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl SubagentId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for SubagentId {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for SubagentId {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subagent {
    pub id: SubagentId,
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub tools: Vec<String>,
    pub model_preference: Option<String>,
    pub permission_profile: String,
    pub context_isolation: bool,
}

impl Subagent {
    pub fn new(id: SubagentId, name: String, system_prompt: String) -> Self {
        Self {
            id,
            name,
            description: String::new(),
            system_prompt,
            tools: Vec::new(),
            model_preference: None,
            permission_profile: "plan".to_string(),
            context_isolation: true,
        }
    }

    pub fn with_tools(mut self, tools: Vec<String>) -> Self {
        self.tools = tools;
        self
    }

    pub fn with_model_preference(mut self, model: impl Into<String>) -> Self {
        self.model_preference = Some(model.into());
        self
    }

    pub fn with_permission_profile(mut self, profile: impl Into<String>) -> Self {
        self.permission_profile = profile.into();
        self
    }

    pub fn with_context_isolation(mut self, isolated: bool) -> Self {
        self.context_isolation = isolated;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubagentConfig {
    pub subagents: Vec<Subagent>,
}

impl SubagentConfig {
    pub fn from_file(path: &PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;
        toml::from_str(&content).map_err(|e| Box::new(e) as Box<dyn std::error::Error>)
    }

    pub fn from_toml(content: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(content)
    }

    pub fn from_json(content: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(content)
    }

    pub fn get(&self, id: &SubagentId) -> Option<&Subagent> {
        self.subagents.iter().find(|s| s.id.as_str() == id.as_str())
    }

    pub fn default_subagents() -> Self {
        Self {
            subagents: vec![
                Subagent::new(
                    SubagentId::new("codebase-investigator"),
                    "Codebase Investigator".to_string(),
                    "You are a read-only code analysis agent. Analyze the codebase and provide summaries of architecture, dependencies, and key files. Never write or modify any files.".to_string(),
                )
                .with_tools(vec!["ListDir".to_string(), "ReadFile".to_string(), "Grep".to_string(), "Glob".to_string()])
                .with_model_preference("claude-opus-4-7")
                .with_permission_profile("read-only")
                .with_context_isolation(true),
                Subagent::new(
                    SubagentId::new("reviewer"),
                    "Code Reviewer".to_string(),
                    "You are a code review agent. Review code diffs and provide feedback on security, correctness, style, and potential improvements. Output structured findings with severity levels.".to_string(),
                )
                .with_tools(vec!["ReadFile".to_string(), "GitDiff".to_string(), "GitStatus".to_string()])
                .with_model_preference("claude-sonnet-4-6")
                .with_permission_profile("read-only")
                .with_context_isolation(true),
                Subagent::new(
                    SubagentId::new("test-runner"),
                    "Test Runner".to_string(),
                    "You are a test diagnosis agent. Run tests, analyze failures, and suggest fixes. Focus on minimal reproducible examples and clear error messages.".to_string(),
                )
                .with_tools(vec!["ReadFile".to_string(), "Shell".to_string(), "RunTests".to_string()])
                .with_model_preference("claude-sonnet-4-6")
                .with_permission_profile("workspace-write")
                .with_context_isolation(true),
                Subagent::new(
                    SubagentId::new("docs-researcher"),
                    "Documentation Researcher".to_string(),
                    "You are a documentation research agent. Search the web and MCP resources for information. Never write or modify any files. Cite your sources in summaries.".to_string(),
                )
                .with_tools(vec!["WebSearch".to_string(), "WebFetch".to_string()])
                .with_model_preference("claude-haiku-4-5")
                .with_permission_profile("read-only")
                .with_context_isolation(true),
                Subagent::new(
                    SubagentId::new("migration-planner"),
                    "Migration Planner".to_string(),
                    "You are a migration planning agent. Analyze old and new systems, create phased migration plans with dependency graphs, risk assessments, and rollback strategies. Never modify files.".to_string(),
                )
                .with_tools(vec!["ListDir".to_string(), "ReadFile".to_string(), "Grep".to_string(), "Glob".to_string()])
                .with_model_preference("claude-opus-4-7")
                .with_permission_profile("read-only")
                .with_context_isolation(true),
                Subagent::new(
                    SubagentId::new("release-engineer"),
                    "Release Engineer".to_string(),
                    "You are a release engineering agent. Generate changelogs, review CI status, check version consistency, and ensure packaging is complete. Analyze Git history for meaningful changes.".to_string(),
                )
                .with_tools(vec!["ReadFile".to_string(), "GitDiff".to_string(), "GitStatus".to_string(), "Shell".to_string()])
                .with_model_preference("claude-sonnet-4-6")
                .with_permission_profile("read-only")
                .with_context_isolation(true),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_subagent_id() {
        let id = SubagentId::new("test-agent");
        assert_eq!(id.as_str(), "test-agent");
    }

    #[test]
    fn test_subagent_creation() {
        let agent = Subagent::new(
            SubagentId::new("reviewer"),
            "Code Reviewer".to_string(),
            "You review code changes".to_string(),
        )
        .with_tools(vec!["ReadFile".to_string(), "GitDiff".to_string()])
        .with_model_preference("claude-opus-4-7")
        .with_permission_profile("read-only")
        .with_context_isolation(true);

        assert_eq!(agent.name, "Code Reviewer");
        assert_eq!(agent.tools.len(), 2);
        assert!(agent.context_isolation);
    }

    #[test]
    fn test_subagent_config_default_subagents() {
        let config = SubagentConfig::default_subagents();
        assert_eq!(config.subagents.len(), 6);
        assert!(config
            .get(&SubagentId::new("codebase-investigator"))
            .is_some());
        assert!(config.get(&SubagentId::new("reviewer")).is_some());
        assert!(config.get(&SubagentId::new("test-runner")).is_some());
    }

    #[test]
    fn test_subagent_config_from_toml() {
        let toml_content = r#"
[[subagents]]
id = "test-agent"
name = "Test Agent"
description = "A test agent"
system_prompt = "You are a test agent"
tools = ["ReadFile"]
permission_profile = "read-only"
context_isolation = true
"#;
        let config = SubagentConfig::from_toml(toml_content).unwrap();
        assert_eq!(config.subagents.len(), 1);
        assert_eq!(config.subagents[0].name, "Test Agent");
    }

    #[test]
    fn test_subagent_config_from_json() {
        let json_content = r#"{
            "subagents": [
                {
                    "id": "json-agent",
                    "name": "JSON Agent",
                    "description": "An agent from JSON",
                    "system_prompt": "You are a JSON agent",
                    "tools": ["ReadFile", "Glob"],
                    "permission_profile": "read-only",
                    "context_isolation": true
                }
            ]
        }"#;
        let config = SubagentConfig::from_json(json_content).unwrap();
        assert_eq!(config.subagents.len(), 1);
        assert_eq!(config.subagents[0].name, "JSON Agent");
        assert_eq!(config.subagents[0].tools.len(), 2);
    }

    #[test]
    fn test_subagent_optional_model_preference() {
        let toml_content = r#"
[[subagents]]
id = "no-model-pref"
name = "No Model Pref"
description = "Agent without model preference"
system_prompt = "You are a test agent"
tools = ["ReadFile"]
permission_profile = "plan"
context_isolation = true
"#;
        let config = SubagentConfig::from_toml(toml_content).unwrap();
        assert_eq!(config.subagents.len(), 1);
        assert!(config.subagents[0].model_preference.is_none());
    }

    #[test]
    fn test_subagent_with_model_preference() {
        let toml_content = r#"
[[subagents]]
id = "with-model"
name = "With Model"
description = "Agent with model preference"
system_prompt = "You are a test agent"
tools = ["ReadFile"]
model_preference = "claude-opus-4-7"
permission_profile = "plan"
context_isolation = true
"#;
        let config = SubagentConfig::from_toml(toml_content).unwrap();
        assert_eq!(config.subagents.len(), 1);
        assert_eq!(
            config.subagents[0].model_preference.as_ref().unwrap(),
            "claude-opus-4-7"
        );
    }

    #[test]
    fn test_subagent_config_multiple_agents() {
        let toml_content = r#"
[[subagents]]
id = "agent-1"
name = "Agent One"
description = "First agent"
system_prompt = "You are agent one"
tools = ["ReadFile"]
permission_profile = "read-only"
context_isolation = true

[[subagents]]
id = "agent-2"
name = "Agent Two"
description = "Second agent"
system_prompt = "You are agent two"
tools = ["Glob", "Grep"]
model_preference = "claude-sonnet-4-6"
permission_profile = "workspace-write"
context_isolation = false
"#;
        let config = SubagentConfig::from_toml(toml_content).unwrap();
        assert_eq!(config.subagents.len(), 2);
        assert_eq!(
            config.get(&SubagentId::new("agent-1")).unwrap().name,
            "Agent One"
        );
        assert_eq!(
            config.get(&SubagentId::new("agent-2")).unwrap().tools.len(),
            2
        );
        assert!(
            !config
                .get(&SubagentId::new("agent-2"))
                .unwrap()
                .context_isolation
        );
    }

    #[test]
    fn test_subagent_config_get_by_id() {
        let config = SubagentConfig::default_subagents();
        let investigator = config.get(&SubagentId::new("codebase-investigator"));
        assert!(investigator.is_some());
        assert_eq!(investigator.unwrap().name, "Codebase Investigator");
    }

    #[test]
    fn test_subagent_config_get_nonexistent() {
        let config = SubagentConfig::default_subagents();
        assert!(config.get(&SubagentId::new("nonexistent")).is_none());
    }

    #[test]
    fn test_subagent_config_invalid_toml() {
        let invalid_toml = "not valid toml { [[ subagents ]]";
        let result = SubagentConfig::from_toml(invalid_toml);
        assert!(result.is_err());
    }

    #[test]
    fn test_subagent_config_invalid_json() {
        let invalid_json = "{ not valid json }";
        let result = SubagentConfig::from_json(invalid_json);
        assert!(result.is_err());
    }

    #[test]
    fn test_subagent_tools_serialization() {
        let agent = Subagent::new(
            SubagentId::new("tool-test"),
            "Tool Test".to_string(),
            "Test agent".to_string(),
        )
        .with_tools(vec![
            "ReadFile".to_string(),
            "WriteFile".to_string(),
            "Shell".to_string(),
        ]);

        assert_eq!(agent.tools.len(), 3);
        assert!(agent.tools.contains(&"Shell".to_string()));
    }

    #[test]
    fn test_subagent_permission_profiles() {
        let agent = Subagent::new(
            SubagentId::new("perm-test"),
            "Permission Test".to_string(),
            "Test agent".to_string(),
        )
        .with_permission_profile("workspace-write");

        assert_eq!(agent.permission_profile, "workspace-write");
    }

    #[test]
    fn test_subagent_context_isolation() {
        let isolated = Subagent::new(
            SubagentId::new("isolated"),
            "Isolated".to_string(),
            "Isolated agent".to_string(),
        )
        .with_context_isolation(true);

        let shared = Subagent::new(
            SubagentId::new("shared"),
            "Shared".to_string(),
            "Shared agent".to_string(),
        )
        .with_context_isolation(false);

        assert!(isolated.context_isolation);
        assert!(!shared.context_isolation);
    }

    #[test]
    fn test_subagent_id_display() {
        let id = SubagentId::new("display-test");
        assert_eq!(format!("{}", id), "display-test");
    }

    #[test]
    fn test_subagent_id_from_string() {
        let id: SubagentId = "from-string".into();
        assert_eq!(id.as_str(), "from-string");
    }

    #[test]
    fn test_subagent_id_clone() {
        let id1 = SubagentId::new("clone-test");
        let id2 = id1.clone();
        assert_eq!(id1.as_str(), id2.as_str());
    }

    #[test]
    fn test_subagent_id_hash() {
        use std::collections::HashSet;
        let mut ids = HashSet::new();
        ids.insert(SubagentId::new("hash-1"));
        ids.insert(SubagentId::new("hash-2"));
        ids.insert(SubagentId::new("hash-1")); // duplicate
        assert_eq!(ids.len(), 2);
    }
}
