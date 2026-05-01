use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct SkillId(pub String);

impl SkillId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for SkillId {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for SkillId {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    pub id: SkillId,
    pub name: String,
    pub description: String,
    pub version: String,
    pub path: PathBuf,
    pub instructions: String,
    pub triggers: Vec<String>,
    pub allowed_tools: Vec<String>,
    pub required_models: Vec<String>,
    pub docs_url: Option<String>,
    pub enabled: bool,
}

impl Skill {
    pub fn new(id: SkillId, name: String, path: PathBuf) -> Self {
        Self {
            id,
            name,
            description: String::new(),
            version: "1.0.0".to_string(),
            path,
            instructions: String::new(),
            triggers: Vec::new(),
            allowed_tools: Vec::new(),
            required_models: Vec::new(),
            docs_url: None,
            enabled: true,
        }
    }

    pub fn with_instructions(mut self, instructions: impl Into<String>) -> Self {
        self.instructions = instructions.into();
        self
    }

    pub fn with_triggers(mut self, triggers: Vec<String>) -> Self {
        self.triggers = triggers;
        self
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skill_id() {
        let id = SkillId::new("test-skill");
        assert_eq!(id.as_str(), "test-skill");
    }

    #[test]
    fn test_skill_creation() {
        let skill = Skill::new(
            SkillId::new("code-review"),
            "Code Review".to_string(),
            PathBuf::from("/skills/code-review"),
        )
        .with_description("Reviews code changes")
        .with_triggers(vec!["review".to_string(), "pr".to_string()]);

        assert_eq!(skill.name, "Code Review");
        assert!(skill.enabled);
        assert_eq!(skill.triggers.len(), 2);
    }
}
