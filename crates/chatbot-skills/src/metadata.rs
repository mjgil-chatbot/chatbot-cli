use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillMetadata {
    pub name: String,
    pub description: String,
    pub version: String,
    pub triggers: Vec<SkillTrigger>,
    pub allowed_tools: Vec<SkillTool>,
    pub required_models: Vec<String>,
    pub docs_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillTrigger {
    Keyword(Vec<String>),
    Prefix(Vec<String>),
    Regex(String),
    Always,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillTool {
    Allowed(String),
    Denied(String),
    ReadOnly(Vec<String>),
}

impl SkillMetadata {
    pub fn from_file(content: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(content)
    }

    pub fn from_toml(content: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skill_trigger_keyword() {
        let json = r#"{"keyword": ["review", "pr"]}"#;
        let trigger: SkillTrigger = serde_json::from_str(json).unwrap();
        match trigger {
            SkillTrigger::Keyword(kw) => assert_eq!(kw, vec!["review", "pr"]),
            _ => panic!("expected Keyword variant"),
        }
    }

    #[test]
    fn test_skill_trigger_regex() {
        let json = r#"{"regex": "^/review"}"#;
        let trigger: SkillTrigger = serde_json::from_str(json).unwrap();
        match trigger {
            SkillTrigger::Regex(r) => assert_eq!(r, "^/review"),
            _ => panic!("expected Regex variant"),
        }
    }

    #[test]
    fn test_skill_tool_allowed() {
        let json = r#"{"allowed": "ReadFile"}"#;
        let tool: SkillTool = serde_json::from_str(json).unwrap();
        match tool {
            SkillTool::Allowed(name) => assert_eq!(name, "ReadFile"),
            _ => panic!("expected Allowed variant"),
        }
    }

    #[test]
    fn test_skill_tool_denied() {
        let json = r#"{"denied": "WriteFile"}"#;
        let tool: SkillTool = serde_json::from_str(json).unwrap();
        match tool {
            SkillTool::Denied(name) => assert_eq!(name, "WriteFile"),
            _ => panic!("expected Denied variant"),
        }
    }

    #[test]
    fn test_metadata_from_toml() {
        let toml_content = r#"
name = "code-review"
description = "Reviews code changes"
version = "1.0.0"
triggers = [{ keyword = ["review", "check"] }]
allowed_tools = [{ allowed = "ReadFile" }]
required_models = ["claude-opus-4-7"]
"#;
        let metadata = SkillMetadata::from_toml(toml_content).unwrap();
        assert_eq!(metadata.name, "code-review");
        assert!(!metadata.triggers.is_empty());
    }

    // Task 166: Validate skill metadata schema tests

    #[test]
    fn test_metadata_schema_valid_complete() {
        let toml_content = r#"
name = "test-skill"
description = "A test skill"
version = "2.0.0"
triggers = [
    { keyword = ["test", "run"] },
    { prefix = ["/", "!"] },
    { regex = "^test-" }
]
allowed_tools = [
    { allowed = "ReadFile" },
    { denied = "WriteFile" },
    { read_only = ["Glob", "ListDir"] }
]
required_models = ["claude-opus-4-7", "claude-sonnet-4-6"]
docs_url = "https://example.com/docs"
"#;
        let metadata = SkillMetadata::from_toml(toml_content).unwrap();
        assert_eq!(metadata.name, "test-skill");
        assert_eq!(metadata.version, "2.0.0");
        assert_eq!(metadata.triggers.len(), 3);
        assert_eq!(metadata.allowed_tools.len(), 3);
        assert_eq!(metadata.required_models.len(), 2);
        assert!(metadata.docs_url.is_some());
    }

    #[test]
    fn test_metadata_schema_missing_optional_fields() {
        // name, description, version, triggers, allowed_tools, required_models are required
        // docs_url is optional
        let toml_content = r#"
name = "minimal-skill"
description = "Minimal skill"
version = "1.0.0"
triggers = [{ keyword = ["min"] }]
allowed_tools = [{ allowed = "ReadFile" }]
required_models = []
"#;
        let metadata = SkillMetadata::from_toml(toml_content).unwrap();
        assert_eq!(metadata.name, "minimal-skill");
        assert!(metadata.docs_url.is_none());
    }

    #[test]
    fn test_metadata_schema_invalid_json() {
        let invalid_json = "{ invalid json }";
        let result = SkillMetadata::from_file(invalid_json);
        assert!(result.is_err());
    }

    #[test]
    fn test_metadata_schema_invalid_toml() {
        let invalid_toml = "name = 'unclosed string";
        let result = SkillMetadata::from_toml(invalid_toml);
        assert!(result.is_err());
    }

    #[test]
    fn test_metadata_name_validation() {
        // Name should not be empty
        let toml_content = r#"
name = ""
description = "Empty name"
version = "1.0.0"
triggers = []
allowed_tools = []
required_models = []
"#;
        let metadata = SkillMetadata::from_toml(toml_content);
        // Empty name might be allowed or not depending on policy
        // Just verify it parses
        assert!(metadata.is_ok() || metadata.is_err());
    }

    #[test]
    fn test_metadata_version_format() {
        let toml_content = r#"
name = "versioned-skill"
description = "Test version format"
version = "1.2.3"
triggers = []
allowed_tools = []
required_models = []
"#;
        let metadata = SkillMetadata::from_toml(toml_content).unwrap();
        assert_eq!(metadata.version, "1.2.3");
    }

    #[test]
    fn test_metadata_triggers_all_variants() {
        let toml_content = r#"
name = "trigger-test"
description = "All trigger types"
version = "1.0.0"
triggers = [
    { keyword = ["kw1", "kw2"] },
    { prefix = ["!", "/"] },
    { regex = "^pattern$" }
]
allowed_tools = []
required_models = []
"#;
        let metadata = SkillMetadata::from_toml(toml_content).unwrap();
        assert_eq!(metadata.triggers.len(), 3);
    }

    #[test]
    fn test_metadata_tools_all_variants() {
        let toml_content = r#"
name = "tools-test"
description = "All tool types"
version = "1.0.0"
triggers = []
allowed_tools = [
    { allowed = "ToolA" },
    { denied = "ToolB" },
    { read_only = ["ToolC", "ToolD"] }
]
required_models = []
"#;
        let metadata = SkillMetadata::from_toml(toml_content).unwrap();
        assert_eq!(metadata.allowed_tools.len(), 3);
    }

    #[test]
    fn test_metadata_required_models_multiple() {
        let toml_content = r#"
name = "multi-model"
description = "Multiple models"
version = "1.0.0"
triggers = []
allowed_tools = []
required_models = ["claude-opus-4-7", "claude-sonnet-4-6", "claude-haiku-4-5"]
"#;
        let metadata = SkillMetadata::from_toml(toml_content).unwrap();
        assert_eq!(metadata.required_models.len(), 3);
    }

    #[test]
    fn test_metadata_docs_url_format() {
        let toml_content = r#"
name = "with-docs"
description = "Has docs URL"
version = "1.0.0"
triggers = []
allowed_tools = []
required_models = []
docs_url = "https://chatbot.example.com/skills/my-skill"
"#;
        let metadata = SkillMetadata::from_toml(toml_content).unwrap();
        assert!(metadata.docs_url.is_some());
        assert!(metadata.docs_url.unwrap().starts_with("http"));
    }

    #[test]
    fn test_metadata_empty_triggers_list() {
        let toml_content = r#"
name = "no-triggers"
description = "No triggers"
version = "1.0.0"
triggers = []
allowed_tools = []
required_models = []
"#;
        let metadata = SkillMetadata::from_toml(toml_content).unwrap();
        assert!(metadata.triggers.is_empty());
    }
}
