use anyhow::{bail, Context, Result};
use chatbot_context::instructions::InstructionLoader;
use chatbot_provider_api::adapter::{Message, MessageRole};
use chatbot_skills::discovery::SkillDiscovery;
use chatbot_state::replay_transcript;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const TRACE: &str = "[chatbot loaded skills] ";
const TRACE_V2: &str = "[chatbot skill selection] ";

#[derive(Default)]
pub(crate) struct SkillOptions {
    pub roots: Vec<PathBuf>,
    pub names: Vec<String>,
    pub query: Option<String>,
    pub authorized_workflow: Option<String>,
}

pub(crate) struct RunContext {
    pub skills: Vec<String>,
    pub required_workflows: Vec<String>,
    pub resumed_workflow: Option<String>,
    selected_names: Vec<String>,
    roots: Vec<PathBuf>,
    sources: BTreeMap<String, PathBuf>,
    instructions: String,
}

#[derive(Default, Deserialize, Serialize)]
struct SkillSelection {
    names: Vec<String>,
    roots: Vec<PathBuf>,
    sources: BTreeMap<String, PathBuf>,
    workflow: Option<String>,
}

pub(crate) fn project_root(directory: &Path) -> &Path {
    directory
        .ancestors()
        .find(|path| path.join(".git").exists())
        .unwrap_or(directory)
}

pub(crate) fn load_resumed_messages(transcript_path: &Path) -> Result<Vec<Message>> {
    let conversation =
        replay_transcript(transcript_path).context("load persisted transcript for resume")?;
    Ok(conversation
        .messages
        .into_iter()
        .filter_map(|message| {
            let role = match message.role.as_str() {
                "user" => MessageRole::User,
                "assistant" => MessageRole::Assistant,
                "system" => MessageRole::System,
                "tool" => MessageRole::Tool,
                _ => return None,
            };
            Some(Message {
                role,
                content: message.content,
                name: None,
                tool_calls: None,
                tool_result: None,
            })
        })
        .collect())
}

impl RunContext {
    pub fn load(
        workspace: &Path,
        prompt: &str,
        options: &SkillOptions,
        messages: &mut Vec<Message>,
    ) -> Result<Self> {
        let previous = messages.iter().rev().find_map(selection_message);
        let previous = if let Some(saved) = previous.and_then(|text| text.strip_prefix(TRACE_V2)) {
            serde_json::from_str(saved).context("Read the saved skill selection")?
        } else {
            SkillSelection {
                names: previous
                    .and_then(|text| text.strip_prefix(TRACE))
                    .unwrap_or_default()
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect(),
                ..SkillSelection::default()
            }
        };
        let roots = if options.roots.is_empty() {
            previous.roots
        } else {
            options
                .roots
                .iter()
                .map(|root| workspace.join(root))
                .collect()
        };
        let mut discovery = SkillDiscovery::new();
        for directory in [".agents/skills", ".chatbot/skills", "skills"] {
            discovery.add_search_path(workspace.join(directory));
        }
        for root in &roots {
            discovery.add_search_path(root.clone());
        }
        if let Some(dirs) = directories::BaseDirs::new() {
            for directory in [".agents/skills", ".chatbot/skills"] {
                discovery.add_search_path(dirs.home_dir().join(directory));
            }
        }
        let discovered = discovery.discover();
        let lookup = |name: &str| {
            discovered
                .iter()
                .find(|entry| entry.skill.id.as_str() == name)
        };
        let prompt = options.query.as_deref().unwrap_or(prompt);
        let mut names = options.names.clone();
        let mut rest = prompt;
        while let Some((_, suffix)) = rest.split_once('$') {
            let name = suffix
                .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
                .next()
                .unwrap_or_default();
            if lookup(name).is_some() {
                names.push(name.to_owned());
            }
            rest = suffix;
        }
        if names.is_empty() && previous.workflow.is_none() {
            let words = normalized_words(prompt);
            names.extend(
                discovered
                    .iter()
                    .filter(|entry| {
                        mentions(&words, entry.skill.id.as_str())
                            || entry
                                .skill
                                .triggers
                                .iter()
                                .any(|trigger| mentions(&words, trigger))
                    })
                    .map(|entry| entry.skill.id.as_str().to_owned()),
            );
        }
        let inherited = names.is_empty();
        if inherited {
            names = previous.names;
        }
        let selected_names = names.clone();
        let mut skills = Vec::new();
        let mut sources = BTreeMap::new();
        let mut required_workflows = Vec::new();
        let mut instructions = InstructionLoader::new(workspace).load().combined_content;
        let mut index = 0;
        while let Some(name) = names.get(index).cloned() {
            index += 1;
            if sources.contains_key(&name) {
                continue;
            }
            let saved_entry;
            let entry = if let Some(path) = previous.sources.get(&name).filter(|_| inherited) {
                saved_entry = discovery
                    .discover_at(path)
                    .filter(|entry| entry.skill.id.as_str() == name);
                saved_entry.as_ref()
            } else {
                lookup(&name)
            };
            let Some(entry) = entry else {
                bail!("Skill '{name}' was selected but could not be loaded");
            };
            if entry.skill.instructions.trim().is_empty() {
                bail!("Skill '{name}' has no instructions");
            }
            instructions.push_str(&format!(
                "\n\n## Skill {}\nSource directory: {}\n\n{}",
                name,
                entry.skill.path.display(),
                entry.skill.instructions
            ));
            names.extend_from_slice(&entry.requires);
            if entry.requires_workflow {
                required_workflows.push(name.clone());
            }
            let path = entry
                .skill
                .path
                .canonicalize()
                .with_context(|| format!("Resolve the source of skill '{name}'"))?;
            sources.insert(name.clone(), path);
            skills.push(name);
        }
        messages.retain(|message| selection_message(message).is_none());
        Ok(Self {
            skills,
            instructions,
            required_workflows,
            resumed_workflow: previous.workflow.filter(|_| inherited),
            selected_names,
            roots,
            sources,
        })
    }

    pub fn trace(&self, workflow: Option<&str>) -> Result<String> {
        let selection = SkillSelection {
            names: self.selected_names.clone(),
            roots: self.roots.clone(),
            sources: self.sources.clone(),
            workflow: workflow.map(str::to_owned),
        };
        Ok(format!("{TRACE_V2}{}", serde_json::to_string(&selection)?))
    }

    pub fn system_message(&self, workflow: bool) -> Option<Message> {
        if self.instructions.trim().is_empty() {
            return None;
        }
        let mut content = format!("{TRACE}{}\n\n{}", self.skills.join(" "), self.instructions);
        if workflow {
            content.push_str("\n\nThis workspace exposes a verified workflow. Start with WorkflowInspect. Use WorkflowAction only within the user's request. After each action, inspect again. Report a blocked state and its reason instead of guessing or issuing raw device input.");
        }
        Some(Message {
            role: MessageRole::System,
            content,
            name: None,
            tool_calls: None,
            tool_result: None,
        })
    }
}

fn selection_message(message: &Message) -> Option<&str> {
    let content = &message.content;
    (matches!(message.role, MessageRole::System)
        && (content.starts_with(TRACE_V2) || content.starts_with(TRACE)))
    .then_some(content)
}

fn normalized_words(text: &str) -> String {
    format!(
        " {} ",
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    )
}

fn mentions(words: &str, phrase: &str) -> bool {
    !phrase.trim().is_empty() && words.contains(&normalized_words(phrase))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chatbot_state::{TranscriptEvent, TranscriptStore};
    use std::fs;

    fn write_skill(root: &Path, name: &str, metadata: &str, body: &str) {
        let directory = root.join(name);
        fs::create_dir_all(&directory).unwrap();
        fs::write(
            directory.join("SKILL.md"),
            format!(
                "---\nname: {name}\ndescription: |\n  Fixture description\n{metadata}---\n{body}\n"
            ),
        )
        .unwrap();
    }

    #[test]
    fn explicit_selection_resolves_local_companions_and_resumes_with_current_instructions() {
        let workspace = tempfile::tempdir().unwrap();
        let managed = tempfile::tempdir().unwrap();
        let root = workspace.path();
        fs::write(root.join("AGENTS.md"), "PROJECT_RULE").unwrap();
        write_skill(
            &root.join("skills"),
            "fixture-quest",
            "requires: [fixture-ocr]\nrequires_workflow: true\n",
            "QUEST_BODY",
        );
        write_skill(managed.path(), "fixture-ocr", "", "OCR_BODY");
        write_skill(managed.path(), "fixture-unrelated", "", "UNRELATED_BODY");
        let options = SkillOptions {
            roots: vec![managed.path().to_path_buf()],
            ..Default::default()
        };
        let mut messages = Vec::new();
        let context = RunContext::load(
            root,
            "$fixture-quest play one round",
            &options,
            &mut messages,
        )
        .unwrap();
        assert_eq!(context.skills, ["fixture-quest", "fixture-ocr"]);
        assert_eq!(context.required_workflows, ["fixture-quest"]);
        let message = context.system_message(true).unwrap().content;
        for marker in ["PROJECT_RULE", "QUEST_BODY", "OCR_BODY", "WorkflowInspect"] {
            assert!(message.contains(marker));
        }
        assert!(!message.contains("UNRELATED_BODY"));
        let transcript = root.join("fixture.jsonl");
        let store = TranscriptStore::new(transcript.clone()).unwrap();
        store.open().unwrap();
        store
            .append(&TranscriptEvent::message(
                "system",
                &context.trace(Some("fixture-quest")).unwrap(),
            ))
            .unwrap();
        let mut messages = load_resumed_messages(&transcript).unwrap();
        write_skill(managed.path(), "fixture-ocr", "", "UPDATED_OCR_BODY");
        write_skill(
            &root.join(".agents/skills"),
            "fixture-ocr",
            "",
            "SHADOWED_OCR_BODY",
        );
        let resumed = RunContext::load(
            root,
            "continue with fixture-unrelated in mind",
            &SkillOptions::default(),
            &mut messages,
        )
        .unwrap();
        assert_eq!(resumed.skills, context.skills);
        assert_eq!(resumed.resumed_workflow.as_deref(), Some("fixture-quest"));
        assert!(messages.is_empty());
        let message = resumed.system_message(true).unwrap().content;
        assert!(message.contains("UPDATED_OCR_BODY"));
        assert!(!message.contains("SHADOWED_OCR_BODY"));
        assert!(!message.contains("UNRELATED_BODY"));
    }

    #[test]
    fn resumes_legacy_name_only_trace() {
        let workspace = tempfile::tempdir().unwrap();
        let root = workspace.path();
        write_skill(&root.join("skills"), "fixture-legacy", "", "BODY");
        let mut messages = vec![Message {
            role: MessageRole::System,
            content: format!("{TRACE}fixture-legacy"),
            name: None,
            tool_calls: None,
            tool_result: None,
        }];
        let resumed =
            RunContext::load(root, "continue", &SkillOptions::default(), &mut messages).unwrap();
        assert_eq!(resumed.skills, ["fixture-legacy"]);
        assert!(messages.is_empty());
    }

    #[test]
    fn marked_triggers_match_whole_phrases_and_explicit_missing_skills_fail() {
        let workspace = tempfile::tempdir().unwrap();
        let root = workspace.path();
        write_skill(
            &root.join(".agents/skills"),
            "fixture-trigger",
            "triggers: [play fixture quest]\n",
            "BODY",
        );
        for (prompt, expected) in [
            ("Please play Fixture Quest.", true),
            ("play fixture questing", false),
        ] {
            let context =
                RunContext::load(root, prompt, &SkillOptions::default(), &mut vec![]).unwrap();
            assert_eq!(
                context
                    .skills
                    .iter()
                    .any(|skill| skill == "fixture-trigger"),
                expected
            );
        }
        let options = SkillOptions {
            names: vec!["fixture-missing".into()],
            ..Default::default()
        };
        assert!(RunContext::load(root, "ordinary prompt", &options, &mut vec![]).is_err());
    }
}
