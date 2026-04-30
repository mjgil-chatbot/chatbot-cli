use crate::builtin::BuiltinSkills;
use crate::discovery::SkillDiscovery;
use crate::skill::{Skill, SkillId};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

pub struct SkillLoader {
    discovery: SkillDiscovery,
    loaded_skills: Arc<RwLock<HashMap<SkillId, Skill>>>,
    builtin_skills: HashMap<SkillId, Skill>,
    invoked_skills: Arc<RwLock<HashMap<SkillId, Skill>>>,
}

impl SkillLoader {
    pub fn new() -> Self {
        let mut discovery = SkillDiscovery::new();
        if let Some(home) = dirs::home_dir() {
            discovery.add_search_path(home.join(".chatbot/skills"));
        }
        let builtin_skills = BuiltinSkills::get_all()
            .into_iter()
            .map(|s| (s.id.clone(), s))
            .collect();

        Self {
            discovery,
            loaded_skills: Arc::new(RwLock::new(HashMap::new())),
            builtin_skills,
            invoked_skills: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn with_discovery(discovery: SkillDiscovery) -> Self {
        let builtin_skills = BuiltinSkills::get_all()
            .into_iter()
            .map(|s| (s.id.clone(), s))
            .collect();

        Self {
            discovery,
            loaded_skills: Arc::new(RwLock::new(HashMap::new())),
            builtin_skills,
            invoked_skills: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn get_skill(&self, id: &SkillId) -> Option<Skill> {
        if let Some(skill) = self.builtin_skills.get(id) {
            return Some(skill.clone());
        }

        let loaded = self.loaded_skills.read().await;
        loaded.get(id).cloned()
    }

    pub async fn invoke_skill(&self, id: &SkillId) -> Option<Skill> {
        if let Some(skill) = self.get_skill(id).await {
            let mut invoked = self.invoked_skills.write().await;
            invoked.insert(id.clone(), skill.clone());
            Some(skill)
        } else {
            None
        }
    }

    pub async fn get_invoked_skills(&self) -> Vec<Skill> {
        let invoked = self.invoked_skills.read().await;
        invoked.values().cloned().collect()
    }

    pub async fn load_all_user_skills(&self) -> Vec<Skill> {
        let discovered = self.discovery.discover();
        let mut skills = Vec::new();

        for discovered_skill in discovered {
            let skill = discovered_skill.skill;
            let id = skill.id.clone();
            let mut loaded = self.loaded_skills.write().await;
            loaded.insert(id, skill.clone());
            skills.push(skill);
        }

        skills
    }

    pub fn find_skill_by_trigger(&self, trigger_text: &str) -> Vec<Skill> {
        let trigger_lower = trigger_text.to_lowercase();
        let mut matches = Vec::new();

        for skill in self.builtin_skills.values() {
            if skill.triggers.iter().any(|t| {
                let trigger_part = t.to_lowercase();
                trigger_lower.contains(&trigger_part) || trigger_part.contains(&trigger_lower)
            }) {
                matches.push(skill.clone());
            }
        }

        matches
    }

    pub fn list_all_available(&self) -> Vec<Skill> {
        let mut skills: Vec<Skill> = self.builtin_skills.values().cloned().collect();
        skills.sort_by(|a, b| a.name.cmp(&b.name));
        skills
    }

    pub async fn disable_skill(&self, id: &SkillId) -> bool {
        let mut loaded = self.loaded_skills.write().await;
        if let Some(skill) = loaded.get_mut(id) {
            skill.enabled = false;
            true
        } else {
            false
        }
    }

    pub async fn enable_skill(&self, id: &SkillId) -> bool {
        let mut loaded = self.loaded_skills.write().await;
        if let Some(skill) = loaded.get_mut(id) {
            skill.enabled = true;
            true
        } else {
            false
        }
    }
}

impl Default for SkillLoader {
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

    #[tokio::test]
    async fn test_skill_loader_new() {
        let loader = SkillLoader::new();
        let skills = loader.list_all_available();
        assert!(!skills.is_empty());
    }

    #[tokio::test]
    async fn test_get_builtin_skill() {
        let loader = SkillLoader::new();
        let skill = loader.get_skill(&SkillId::new("builtin-code-review")).await;
        assert!(skill.is_some());
        assert_eq!(skill.unwrap().name, "Code Review");
    }

    #[tokio::test]
    async fn test_invoke_skill() {
        let loader = SkillLoader::new();
        let skill = loader
            .invoke_skill(&SkillId::new("builtin-code-review"))
            .await;
        assert!(skill.is_some());

        let invoked = loader.get_invoked_skills().await;
        assert_eq!(invoked.len(), 1);
    }

    #[tokio::test]
    async fn test_find_skill_by_trigger() {
        let loader = SkillLoader::new();
        let matches = loader.find_skill_by_trigger("I need to review this PR");
        assert!(!matches.is_empty());
        assert!(matches.iter().any(|s| s.name == "Code Review"));
    }

    #[tokio::test]
    async fn test_disable_skill() {
        let loader = SkillLoader::new();
        let id = SkillId::new("builtin-code-review");

        let result = loader.disable_skill(&id).await;
        assert!(!result);

        let skills = loader.load_all_user_skills().await;
        assert!(skills.is_empty());
    }

    #[tokio::test]
    async fn test_enable_skill() {
        let loader = SkillLoader::new();
        let id = SkillId::new("builtin-code-review");

        let result = loader.enable_skill(&id).await;
        assert!(!result);
    }

    #[test]
    fn test_find_skill_by_trigger_partial() {
        let loader = SkillLoader::new();
        let matches = loader.find_skill_by_trigger("security audit needed");
        assert!(!matches.is_empty());
        assert!(matches.iter().any(|s| s.name == "Security Audit"));
    }

    // Task 167: Progressive skill loading tests

    #[tokio::test]
    async fn test_progressive_loading_requires_invocation() {
        // Verify that skill instructions are only loaded when invoked
        let loader = SkillLoader::new();

        // Get skill without invoking - instructions should be available but not marked as loaded
        let skill = loader.get_skill(&SkillId::new("builtin-code-review")).await;
        assert!(skill.is_some());

        // The skill exists but only full invocation marks it as "invoked"
        assert!(loader.get_invoked_skills().await.is_empty());
    }

    #[tokio::test]
    async fn test_skill_instructions_not_preloaded_unless_triggered() {
        let loader = SkillLoader::new();

        // List available skills - this should not invoke them
        let skills = loader.list_all_available();
        assert!(!skills.is_empty());

        // Check invoked skills is still empty (not pre-loaded)
        let invoked = loader.get_invoked_skills().await;
        assert_eq!(invoked.len(), 0);
    }

    #[tokio::test]
    async fn test_invoke_marks_skill_as_loaded() {
        let loader = SkillLoader::new();

        // Initially no invoked skills
        assert_eq!(loader.get_invoked_skills().await.len(), 0);

        // Invoke a skill
        let skill_id = SkillId::new("builtin-code-review");
        let result = loader.invoke_skill(&skill_id).await;
        assert!(result.is_some());

        // Now invoked skills should have one entry
        let invoked = loader.get_invoked_skills().await;
        assert_eq!(invoked.len(), 1);
    }

    #[tokio::test]
    async fn test_unrelated_skill_instructions_do_not_enter_context() {
        let loader = SkillLoader::new();

        // Only explicitly invoked skills should be in invoked list
        // Other skills' instructions should not leak
        let skill_id = SkillId::new("builtin-code-review");
        loader.invoke_skill(&skill_id).await;

        let invoked = loader.get_invoked_skills().await;
        assert_eq!(invoked.len(), 1);
        assert_eq!(invoked[0].id.as_str(), "builtin-code-review");

        // Verify other skills are not in invoked list
        let other_id = SkillId::new("builtin-security-audit");
        let other_skill = loader.get_skill(&other_id).await;
        assert!(other_skill.is_some());

        // Other skill should not be in invoked list
        let invoked_ids: Vec<_> = invoked.iter().map(|s| s.id.as_str()).collect();
        assert!(!invoked_ids.contains(&"builtin-security-audit"));
    }

    #[tokio::test]
    async fn test_multiple_invocations_same_skill() {
        let loader = SkillLoader::new();
        let skill_id = SkillId::new("builtin-code-review");

        // Invoke same skill twice
        loader.invoke_skill(&skill_id).await;
        loader.invoke_skill(&skill_id).await;

        // Should still only have one entry in invoked (dedup)
        let invoked = loader.get_invoked_skills().await;
        assert_eq!(invoked.len(), 1);
    }

    #[tokio::test]
    async fn test_trigger_matching_does_not_invoke() {
        let loader = SkillLoader::new();

        // Find skills by trigger - this should not invoke them
        let matches = loader.find_skill_by_trigger("review this code");
        assert!(!matches.is_empty());

        // Invoked list should still be empty after trigger matching
        let invoked = loader.get_invoked_skills().await;
        assert_eq!(invoked.len(), 0);
    }

    #[tokio::test]
    async fn test_get_skill_does_not_invoke() {
        let loader = SkillLoader::new();
        let skill_id = SkillId::new("builtin-code-review");

        // Get skill without invoking
        let skill = loader.get_skill(&skill_id).await;
        assert!(skill.is_some());

        // Invoked list should still be empty
        let invoked = loader.get_invoked_skills().await;
        assert_eq!(invoked.len(), 0);
    }

    #[tokio::test]
    async fn test_disable_affects_only_loaded_skills() {
        let loader = SkillLoader::new();

        // Disable a skill that hasn't been loaded yet
        let skill_id = SkillId::new("builtin-code-review");
        let result = loader.disable_skill(&skill_id).await;

        // Should return false since skill is not in loaded_skills (only in builtin)
        assert!(!result);

        // Note: invoke_skill does NOT add to loaded_skills, only to invoked_skills
        // So disable will still fail after invoke
        loader.invoke_skill(&skill_id).await;

        // disable/enable only affect loaded_skills, not builtin or invoked
        let result = loader.disable_skill(&skill_id).await;
        assert!(!result);
    }

    #[tokio::test]
    async fn test_enable_affects_only_loaded_skills() {
        let loader = SkillLoader::new();
        let skill_id = SkillId::new("builtin-code-review");

        // Enable a skill that hasn't been loaded yet
        let result = loader.enable_skill(&skill_id).await;
        assert!(!result); // Not in loaded_skills

        // invoke_skill doesn't add to loaded_skills
        loader.invoke_skill(&skill_id).await;
        let result = loader.enable_skill(&skill_id).await;
        assert!(!result); // Still not in loaded_skills
    }
}
