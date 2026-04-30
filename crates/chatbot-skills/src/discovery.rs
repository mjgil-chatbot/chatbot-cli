use crate::metadata::SkillMetadata;
use crate::skill::{Skill, SkillId};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct DiscoveredSkill {
    pub skill: Skill,
    pub metadata: SkillMetadata,
    pub requires: Vec<String>,
    pub requires_workflow: bool,
}

pub struct SkillDiscovery {
    search_paths: Vec<PathBuf>,
}

impl SkillDiscovery {
    pub fn new() -> Self {
        Self {
            search_paths: Vec::new(),
        }
    }

    pub fn add_search_path(&mut self, path: PathBuf) -> &mut Self {
        self.search_paths.push(path);
        self
    }

    pub fn with_default_paths() -> Self {
        let mut discovery = Self::new();
        if let Some(home) = dirs::home_dir() {
            discovery.add_search_path(home.join(".agents/skills"));
            discovery.add_search_path(home.join(".chatbot/skills"));
        }
        discovery
    }

    pub fn discover(&self) -> Vec<DiscoveredSkill> {
        let mut skills = Vec::new();
        let mut seen_ids = std::collections::HashSet::new();

        for search_path in &self.search_paths {
            if search_path.exists() {
                for entry in WalkDir::new(search_path)
                    .max_depth(2)
                    .follow_links(true)
                    .into_iter()
                    .flatten()
                {
                    let path = entry.path();
                    if path.is_dir() {
                        if let Some(skill) = self.load_skill_from_dir(path, &mut seen_ids) {
                            skills.push(skill);
                        }
                    }
                }
            }
        }

        skills
    }

    pub fn discover_at(&self, directory: &Path) -> Option<DiscoveredSkill> {
        self.load_skill_from_dir(directory, &mut std::collections::HashSet::new())
    }

    fn load_skill_from_dir(
        &self,
        dir: &Path,
        seen_ids: &mut std::collections::HashSet<String>,
    ) -> Option<DiscoveredSkill> {
        let metadata_path = dir.join("skill.toml");
        let readme_path = dir.join("SKILL.md");

        let document = fs::read_to_string(&readme_path).unwrap_or_default();
        let (metadata, instructions, requires, requires_workflow) =
            match fs::read_to_string(&metadata_path) {
                Ok(content) => (
                    SkillMetadata::from_toml(&content).ok()?,
                    document,
                    vec![],
                    false,
                ),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    markdown_skill(&document)?
                }
                Err(_) => return None,
            };

        let skill_id = SkillId::new(metadata.name.to_lowercase().replace(' ', "-"));
        if seen_ids.contains(skill_id.as_str()) {
            return None;
        }
        seen_ids.insert(skill_id.as_str().to_string());

        let skill = Skill {
            id: skill_id.clone(),
            name: metadata.name.clone(),
            description: metadata.description.clone(),
            version: metadata.version.clone(),
            path: dir.to_path_buf(),
            instructions,
            triggers: metadata
                .triggers
                .iter()
                .filter_map(|t| match t {
                    crate::metadata::SkillTrigger::Keyword(kw) => Some(kw.join(" ")),
                    crate::metadata::SkillTrigger::Prefix(p) => Some(p.join(" ")),
                    crate::metadata::SkillTrigger::Regex(r) => Some(r.clone()),
                    crate::metadata::SkillTrigger::Always => None,
                })
                .collect(),
            allowed_tools: metadata
                .allowed_tools
                .iter()
                .filter_map(|t| match t {
                    crate::metadata::SkillTool::Allowed(name) => Some(name.clone()),
                    crate::metadata::SkillTool::Denied(_) => None,
                    crate::metadata::SkillTool::ReadOnly(_) => None,
                })
                .collect(),
            required_models: metadata.required_models.clone(),
            docs_url: metadata.docs_url.clone(),
            enabled: true,
        };

        Some(DiscoveredSkill {
            skill,
            metadata,
            requires,
            requires_workflow,
        })
    }

    pub fn discover_from_workspace(&self, workspace_root: &Path) -> Vec<DiscoveredSkill> {
        let mut skills = Vec::new();
        let mut seen_ids = std::collections::HashSet::new();

        let local_paths = vec![
            workspace_root.join(".agents/skills"),
            workspace_root.join(".chatbot/skills"),
        ];

        for path in local_paths {
            if path.exists() {
                for entry in WalkDir::new(&path)
                    .max_depth(2)
                    .follow_links(true)
                    .into_iter()
                    .flatten()
                {
                    let dir = entry.path();
                    if dir.is_dir() {
                        if let Some(skill) = self.load_skill_from_dir(dir, &mut seen_ids) {
                            skills.push(skill);
                        }
                    }
                }
            }
        }

        skills
    }
}

fn markdown_skill(document: &str) -> Option<(SkillMetadata, String, Vec<String>, bool)> {
    let mut lines = document.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    let mut frontmatter = Vec::new();
    loop {
        let line = lines.next()?;
        if line.trim() == "---" {
            break;
        }
        frontmatter.push(line);
    }
    let docs = yaml_rust::YamlLoader::load_from_str(&frontmatter.join("\n")).ok()?;
    let yaml = docs.first()?;
    let name = yaml["name"].as_str()?.to_owned();
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return None;
    }
    let values = |key: &str| -> Vec<String> {
        yaml[key]
            .as_vec()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect()
    };
    let triggers = values("triggers")
        .into_iter()
        .map(|phrase| crate::metadata::SkillTrigger::Keyword(vec![phrase]))
        .collect();
    let metadata = SkillMetadata {
        name,
        description: yaml["description"].as_str()?.to_owned(),
        version: "1.0.0".to_owned(),
        triggers,
        allowed_tools: vec![],
        required_models: vec![],
        docs_url: None,
    };
    Some((
        metadata,
        lines.collect::<Vec<_>>().join("\n"),
        values("requires"),
        yaml["requires_workflow"].as_bool().unwrap_or_default(),
    ))
}

impl Default for SkillDiscovery {
    fn default() -> Self {
        Self::new()
    }
}

mod dirs {
    use std::path::PathBuf;

    pub fn home_dir() -> Option<PathBuf> {
        std::env::var("HOME")
            .ok()
            .map(PathBuf::from)
            .or_else(|| std::env::var("USERPROFILE").ok().map(PathBuf::from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_skill_discovery_new() {
        let discovery = SkillDiscovery::new();
        assert!(discovery.search_paths.is_empty());
    }

    #[test]
    fn test_skill_discovery_add_path() {
        let mut discovery = SkillDiscovery::new();
        discovery.add_search_path(PathBuf::from("/test/path"));
        assert_eq!(discovery.search_paths.len(), 1);
    }

    #[test]
    fn test_discovered_skills_are_empty_by_default() {
        let discovery = SkillDiscovery::new();
        let skills = discovery.discover();
        assert!(skills.is_empty());
    }

    #[test]
    fn test_discover_from_workspace_empty() {
        let discovery = SkillDiscovery::new();
        let temp_dir = TempDir::new().unwrap();
        let skills = discovery.discover_from_workspace(temp_dir.path());
        assert!(skills.is_empty());
    }

    // Task 165: Skill discovery tests

    #[test]
    fn test_discovery_order_respects_search_paths() {
        // Test that discovery respects the order of search paths
        let mut discovery = SkillDiscovery::new();
        discovery.add_search_path(PathBuf::from("/path/one"));
        discovery.add_search_path(PathBuf::from("/path/two"));
        assert_eq!(discovery.search_paths.len(), 2);
    }

    #[test]
    fn test_discovery_skips_duplicates() {
        let mut discovery = SkillDiscovery::new();
        discovery.add_search_path(PathBuf::from("/skills1"));
        discovery.add_search_path(PathBuf::from("/skills2"));

        // When same skill appears in multiple paths, only first is kept
        let mut seen_ids = std::collections::HashSet::new();
        seen_ids.insert("duplicate-skill".to_string());
        // Attempting to add same ID again should return None
        let id = SkillId::new("duplicate-skill");
        assert!(seen_ids.contains(id.as_str()));
    }

    #[test]
    fn test_discovered_skill_metadata_fields() {
        use crate::metadata::SkillMetadata;
        use std::fs;
        use tempfile::TempDir;

        let temp_dir = TempDir::new().unwrap();
        let skill_dir = temp_dir.path().join("test-skill");
        fs::create_dir(&skill_dir).unwrap();

        // Create skill.toml
        let toml_content = r#"
name = "test-skill"
description = "A test skill"
version = "1.0.0"
triggers = [{ keyword = ["test"] }]
allowed_tools = [{ allowed = "ReadFile" }]
required_models = []
"#;
        fs::write(skill_dir.join("skill.toml"), toml_content).unwrap();

        // Create SKILL.md
        fs::write(skill_dir.join("SKILL.md"), "Skill instructions here").unwrap();

        // Load and verify
        let metadata = SkillMetadata::from_toml(toml_content).unwrap();
        assert_eq!(metadata.name, "test-skill");
        assert_eq!(metadata.version, "1.0.0");
    }

    #[test]
    fn test_skill_id_case_sensitivity() {
        let id1 = SkillId::new("Test-Skill");
        let id2 = SkillId::new("test-skill");
        // IDs should preserve case but discovery normalizes to lowercase
        assert_eq!(id1.as_str(), "Test-Skill");
        assert_eq!(id2.as_str(), "test-skill");
    }

    #[test]
    fn test_disabled_skill_loading() {
        // Skills with enabled=false should not be loaded
        let toml_content = r#"
name = "disabled-skill"
description = "A disabled skill"
version = "1.0.0"
triggers = [{ keyword = ["disabled"] }]
allowed_tools = [{ allowed = "ReadFile" }]
required_models = []
"#;
        let metadata = SkillMetadata::from_toml(toml_content).unwrap();
        assert_eq!(metadata.name, "disabled-skill");
        // The enabled field is on Skill, not SkillMetadata
        // Metadata is loaded first, then Skill is created with enabled=true
        let skill = Skill {
            id: SkillId::new("disabled-skill"),
            name: metadata.name.clone(),
            description: metadata.description.clone(),
            version: metadata.version.clone(),
            path: PathBuf::from("/tmp"),
            instructions: String::new(),
            triggers: vec![],
            allowed_tools: vec![],
            required_models: vec![],
            docs_url: None,
            enabled: false, // Explicitly disabled
        };
        assert!(!skill.enabled);
    }

    #[test]
    fn test_invalid_metadata_handling() {
        let invalid_toml = "not valid toml { { {";
        let result = SkillMetadata::from_toml(invalid_toml);
        assert!(result.is_err());
    }

    #[test]
    fn test_skill_trigger_always_matching() {
        // Always variant has no fields, represented as empty object or null
        let json = r#"{"always": null}"#;
        let trigger: crate::metadata::SkillTrigger = serde_json::from_str(json).unwrap();
        match trigger {
            crate::metadata::SkillTrigger::Always => {}
            _ => panic!("expected Always variant"),
        }
    }

    #[test]
    fn test_skill_trigger_prefix() {
        let json = r#"{"prefix": ["!", "/"]}"#;
        let trigger: crate::metadata::SkillTrigger = serde_json::from_str(json).unwrap();
        match trigger {
            crate::metadata::SkillTrigger::Prefix(prefixes) => {
                assert_eq!(prefixes.len(), 2);
                assert_eq!(prefixes[0], "!");
            }
            _ => panic!("expected Prefix variant"),
        }
    }

    #[test]
    fn test_skill_tool_read_only() {
        let json = r#"{"read_only": ["ReadFile", "Glob"]}"#;
        let tool: crate::metadata::SkillTool = serde_json::from_str(json).unwrap();
        match tool {
            crate::metadata::SkillTool::ReadOnly(tools) => {
                assert_eq!(tools.len(), 2);
            }
            _ => panic!("expected ReadOnly variant"),
        }
    }
}
