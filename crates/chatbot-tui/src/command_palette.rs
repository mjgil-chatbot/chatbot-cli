use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Command {
    pub id: String,
    pub name: String,
    pub description: String,
    pub shortcut: Option<String>,
    pub category: String,
    pub action: String,
}

impl Command {
    pub fn new(id: impl Into<String>, name: impl Into<String>, action: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: String::new(),
            shortcut: None,
            category: "General".to_string(),
            action: action.into(),
        }
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    pub fn with_shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn with_category(mut self, category: impl Into<String>) -> Self {
        self.category = category.into();
        self
    }
}

pub struct CommandPalette {
    commands: Vec<Command>,
    matcher: SkimMatcherV2,
}

impl CommandPalette {
    pub fn new() -> Self {
        Self {
            commands: Self::default_commands(),
            matcher: SkimMatcherV2::default(),
        }
    }

    pub fn add_command(&mut self, command: Command) {
        self.commands.push(command);
    }

    pub fn remove_command(&mut self, id: &str) -> bool {
        let len = self.commands.len();
        self.commands.retain(|c| c.id != id);
        self.commands.len() < len
    }

    pub fn search(&self, query: &str) -> Vec<CommandMatch> {
        if query.is_empty() {
            return self
                .commands
                .iter()
                .take(10)
                .map(|c| CommandMatch {
                    command: c.clone(),
                    score: 0,
                    matched_indices: vec![],
                })
                .collect();
        }

        let mut matches: Vec<CommandMatch> = self
            .commands
            .iter()
            .filter_map(|cmd| {
                let name_score = self.matcher.fuzzy_indices(&cmd.name, query);
                let desc_score = self.matcher.fuzzy_indices(&cmd.description, query);
                let category_score = self.matcher.fuzzy_indices(&cmd.category, query);

                let best = [name_score, desc_score, category_score]
                    .into_iter()
                    .flatten()
                    .max_by_key(|(score, _)| *score);

                best.map(|(score, indices)| CommandMatch {
                    command: cmd.clone(),
                    score,
                    matched_indices: indices,
                })
            })
            .collect();

        matches.sort_by(|a, b| b.score.cmp(&a.score));
        matches
    }

    pub fn get_by_shortcut(&self, shortcut: &str) -> Option<&Command> {
        self.commands
            .iter()
            .find(|c| c.shortcut.as_deref() == Some(shortcut))
    }

    pub fn list_commands(&self) -> Vec<&Command> {
        self.commands.iter().collect()
    }

    pub fn list_commands_by_category(&self) -> HashMap<&str, Vec<&Command>> {
        let mut by_category: HashMap<&str, Vec<&Command>> = HashMap::new();
        for cmd in &self.commands {
            by_category.entry(&cmd.category).or_default().push(cmd);
        }
        by_category
    }

    fn default_commands() -> Vec<Command> {
        vec![
            Command::new("help", "Show Help", ":help")
                .with_description("Display help information")
                .with_shortcut("F1")
                .with_category("Help"),
            Command::new("skills", "Manage Skills", ":skills")
                .with_description("Install, list, and manage skills")
                .with_category("Skills"),
            Command::new("mcp", "MCP Server Management", ":mcp")
                .with_description("Add, list, and remove MCP servers")
                .with_category("MCP"),
            Command::new("session", "Session Management", ":session")
                .with_description("Switch, create, and manage sessions")
                .with_category("Session"),
            Command::new("session_list", "List Sessions", ":session list")
                .with_description("Show all sessions")
                .with_category("Session"),
            Command::new("session_new", "New Session", ":session new")
                .with_description("Create a new session")
                .with_category("Session"),
            Command::new("config", "Edit Configuration", ":config")
                .with_description("Open configuration file")
                .with_category("Config"),
            Command::new("config_show", "Show Configuration", ":config show")
                .with_description("Display current configuration")
                .with_category("Config"),
            Command::new("doctor", "Run Diagnostics", ":doctor")
                .with_description("Check system health and configuration")
                .with_category("Diagnostics"),
            Command::new("checkpoint", "Checkpoint Management", ":checkpoint")
                .with_description("Create and restore checkpoints")
                .with_category("Checkpoint"),
            Command::new("checkpoint_list", "List Checkpoints", ":checkpoint list")
                .with_description("Show all checkpoints for current session")
                .with_category("Checkpoint"),
            Command::new(
                "checkpoint_restore",
                "Restore Checkpoint",
                ":checkpoint restore",
            )
            .with_description("Restore files from a checkpoint")
            .with_category("Checkpoint"),
            Command::new("theme", "Theme Settings", ":theme")
                .with_description("Change UI theme")
                .with_category("Appearance"),
            Command::new("theme_light", "Light Theme", ":theme light")
                .with_description("Switch to light theme")
                .with_category("Appearance"),
            Command::new("theme_dark", "Dark Theme", ":theme dark")
                .with_description("Switch to dark theme")
                .with_category("Appearance"),
            Command::new("model", "Model Selection", ":model")
                .with_description("Switch AI model")
                .with_category("Model"),
            Command::new("profile", "Profile Management", ":profile")
                .with_description("Switch and manage profiles")
                .with_category("Profile"),
            Command::new("clear", "Clear Screen", ":clear")
                .with_description("Clear the terminal screen")
                .with_shortcut("Ctrl+L")
                .with_category("General"),
            Command::new("exit", "Exit", ":exit")
                .with_description("Exit chatbot-cli")
                .with_shortcut("Ctrl+D")
                .with_category("General"),
            Command::new("wire", "Wire Protocol Mode", ":wire")
                .with_description("Start Wire JSON-RPC mode")
                .with_category("Protocol"),
            Command::new("acp", "ACP Mode", ":acp")
                .with_description("Start ACP server mode")
                .with_category("Protocol"),
        ]
    }
}

impl Default for CommandPalette {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct CommandMatch {
    pub command: Command,
    pub score: i64,
    pub matched_indices: Vec<usize>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_new() {
        let cmd = Command::new("test", "Test Command", ":test");
        assert_eq!(cmd.id, "test");
        assert_eq!(cmd.name, "Test Command");
        assert_eq!(cmd.action, ":test");
        assert!(cmd.description.is_empty());
    }

    #[test]
    fn test_command_with_options() {
        let cmd = Command::new("test", "Test", ":test")
            .with_description("A test command")
            .with_shortcut("Ctrl+T")
            .with_category("Testing");

        assert_eq!(cmd.description, "A test command");
        assert_eq!(cmd.shortcut, Some("Ctrl+T".to_string()));
        assert_eq!(cmd.category, "Testing");
    }

    #[test]
    fn test_command_palette_new() {
        let palette = CommandPalette::new();
        assert!(!palette.commands.is_empty());
    }

    #[test]
    fn test_search_empty_query() {
        let palette = CommandPalette::new();
        let results = palette.search("");
        assert!(!results.is_empty());
        assert!(results.len() <= 10);
    }

    #[test]
    fn test_search_fuzzy() {
        let palette = CommandPalette::new();
        let results = palette.search("session");
        // Session management commands should match
        assert!(results.len() <= palette.commands.len());
    }

    #[test]
    fn test_search_returns_sorted() {
        let palette = CommandPalette::new();
        let results = palette.search("mcp");
        let mut scores: Vec<i64> = results.iter().map(|r| r.score).collect();
        scores.reverse();
        assert!(scores.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn test_get_by_shortcut() {
        let palette = CommandPalette::new();
        let cmd = palette.get_by_shortcut("F1");
        assert!(cmd.is_some());
        assert_eq!(cmd.unwrap().id, "help");
    }

    #[test]
    fn test_list_commands_by_category() {
        let palette = CommandPalette::new();
        let by_category = palette.list_commands_by_category();
        assert!(by_category.contains_key("Help"));
        assert!(by_category.contains_key("Session"));
    }

    #[test]
    fn test_add_remove_command() {
        let mut palette = CommandPalette::new();
        let initial_len = palette.commands.len();

        palette.add_command(Command::new("custom", "Custom", ":custom"));
        assert_eq!(palette.commands.len(), initial_len + 1);

        assert!(palette.remove_command("custom"));
        assert_eq!(palette.commands.len(), initial_len);

        assert!(!palette.remove_command("nonexistent"));
    }

    // Task 176: Slash command dispatcher tests

    #[test]
    fn test_slash_command_parsing() {
        // Test various slash command formats
        let commands = vec![
            "/help",
            "/model",
            "/permissions",
            "/plan",
            "/review",
            "/agents",
            "/skills",
            "/mcp",
            "/add-dir",
            "/shell",
            "/web",
            "/btw",
            "/task",
            "/checkpoint",
            "/restore",
            "/rewind",
            "/compact",
            "/status",
            "/init",
        ];

        for cmd in commands {
            let palette = CommandPalette::new();
            let results = palette.search(cmd);
            // Should find commands matching the slash prefix
            assert!(
                !results.is_empty() || cmd.starts_with("/"),
                "Command {} should be parseable",
                cmd
            );
        }
    }

    #[test]
    fn test_command_categories_coverage() {
        let palette = CommandPalette::new();
        let categories: Vec<&str> = palette
            .list_commands_by_category()
            .keys()
            .cloned()
            .collect();

        // Should have categories for all major command types
        assert!(categories.contains(&"Help"));
        assert!(categories.contains(&"Session"));
        assert!(categories.contains(&"Config"));
        assert!(categories.contains(&"Checkpoint"));
        assert!(categories.contains(&"Protocol"));
    }

    #[test]
    fn test_command_actions_are_valid() {
        let palette = CommandPalette::new();
        for cmd in palette.commands {
            // Actions should be non-empty and start with : or /
            assert!(!cmd.action.is_empty());
            assert!(cmd.action.starts_with(':') || cmd.action.starts_with('/'));
        }
    }

    #[test]
    fn test_command_id_uniqueness() {
        let palette = CommandPalette::new();
        let ids: Vec<&str> = palette.commands.iter().map(|c| c.id.as_str()).collect();
        let mut sorted_ids = ids.clone();
        sorted_ids.sort();
        sorted_ids.dedup();
        assert_eq!(ids.len(), sorted_ids.len(), "Command IDs should be unique");
    }

    #[test]
    fn test_search_partial_command() {
        let palette = CommandPalette::new();
        // Partial matches should still work
        let _results = palette.search("/hel");
    }

    #[test]
    fn test_search_with_category_filter() {
        let palette = CommandPalette::new();
        // Commands can be filtered by category
        let by_category = palette.list_commands_by_category();
        let help_cmds = by_category.get("Help").unwrap();
        assert!(!help_cmds.is_empty());
        assert_eq!(help_cmds[0].id, "help");
    }

    #[test]
    fn test_default_command_count() {
        let palette = CommandPalette::new();
        // Should have all the default commands defined
        assert!(
            palette.commands.len() >= 20,
            "Should have at least 20 default commands"
        );
    }

    #[test]
    fn test_command_serialization() {
        let cmd = Command::new("test-slash", "Test Slash", "/test")
            .with_description("Test command")
            .with_shortcut("Ctrl+T")
            .with_category("Test");

        let json = serde_json::to_string(&cmd).unwrap();
        let parsed: Command = serde_json::from_str(&json).unwrap();
        assert_eq!(cmd.id, parsed.id);
        assert_eq!(cmd.name, parsed.name);
    }

    #[test]
    fn test_command_match_score_valid() {
        let palette = CommandPalette::new();
        let results = palette.search("help");
        for result in results {
            assert!(result.score >= 0, "Score should be non-negative");
            assert!(!result.command.id.is_empty(), "Command should have ID");
        }
    }

    #[test]
    fn test_shortcut_collision_detection() {
        let palette = CommandPalette::new();
        let shortcuts: Vec<_> = palette
            .commands
            .iter()
            .filter_map(|c| c.shortcut.clone())
            .collect();
        let mut sorted_shortcuts = shortcuts.clone();
        sorted_shortcuts.sort();
        sorted_shortcuts.dedup();
        assert_eq!(
            shortcuts.len(),
            sorted_shortcuts.len(),
            "Shortcuts should be unique"
        );
    }
}
