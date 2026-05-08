use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelpEntry {
    pub id: String,
    pub title: String,
    pub category: String,
    pub content: String,
    pub examples: Vec<HelpExample>,
    pub related: Vec<String>,
    pub see_also: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelpExample {
    pub command: String,
    pub description: String,
    pub output: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelpCategory {
    pub id: String,
    pub name: String,
    pub description: String,
    pub entries: Vec<String>,
}

pub struct HelpSystem {
    entries: HashMap<String, HelpEntry>,
    categories: HashMap<String, HelpCategory>,
}

impl HelpSystem {
    pub fn new() -> Self {
        let mut system = Self {
            entries: HashMap::new(),
            categories: HashMap::new(),
        };
        system.register_builtins();
        system
    }

    fn register_builtins(&mut self) {
        self.register_category(
            "Getting Started",
            "getting-started",
            "Basic usage and setup",
        );
        self.register_category("Commands", "commands", "Available commands");
        self.register_category("Skills", "skills", "Skill management");
        self.register_category("Sessions", "sessions", "Session management");
        self.register_category("MCP", "mcp", "MCP server management");
        self.register_category("Configuration", "config", "Configuration options");
        self.register_category("Keyboard", "keyboard", "Keyboard shortcuts");

        self.register(HelpEntry {
            id: "help".to_string(),
            title: "Help Command".to_string(),
            category: "Getting Started".to_string(),
            content: r#"# Help Command

Display help information for commands and topics.

## Usage

```
:help [topic]
```

## Arguments

- `topic` (optional): The topic to get help for. If not provided, shows the general help menu.

## Examples

```
:help              # Show general help
:help skills       # Show help for skills
:help keyboard     # Show keyboard shortcuts
```"#
                .to_string(),
            examples: vec![
                HelpExample {
                    command: ":help".to_string(),
                    description: "Show general help menu".to_string(),
                    output: None,
                },
                HelpExample {
                    command: ":help mcp".to_string(),
                    description: "Show MCP help".to_string(),
                    output: None,
                },
            ],
            related: vec!["intro".to_string(), "keyboard".to_string()],
            see_also: vec![":help <topic>".to_string()],
        });

        self.register(HelpEntry {
            id: "skills".to_string(),
            title: "Skills".to_string(),
            category: "Skills".to_string(),
            content: r#"# Skills

Skills are specialized instruction sets that augment the agent's capabilities.

## Available Commands

- `:skills install <name>` - Install a new skill
- `:skills list` - List all available skills
- `:skills enable <name>` - Enable a skill
- `:skills disable <name>` - Disable a skill
- `:skills remove <name>` - Remove a skill
- `:skills doctor` - Diagnose skill issues

## Built-in Skills

1. **Code Review** - Analyzes code for security, correctness, style
2. **Test Diagnosis** - Diagnoses failing tests
3. **Migration Planning** - Creates phased migration plans
4. **Documentation** - Generates and improves docs
5. **Security Audit** - Audits code for vulnerabilities
6. **Release Notes** - Generates changelogs

## Custom Skills

Create skills in `~/.chatbot/skills/` or `.chatbot/skills/` in your project.
Each skill needs a `skill.toml` metadata file and `SKILL.md` with instructions.
"#
            .to_string(),
            examples: vec![HelpExample {
                command: ":skills list".to_string(),
                description: "List all skills".to_string(),
                output: None,
            }],
            related: vec!["subagents".to_string()],
            see_also: vec!["skill.toml format".to_string()],
        });

        self.register(HelpEntry {
            id: "mcp".to_string(),
            title: "MCP Server Management".to_string(),
            category: "MCP".to_string(),
            content: r#"# MCP Server Management

Manage Model Context Protocol servers for extended tool capabilities.

## Commands

- `:mcp add <name>` - Add an MCP server
- `:mcp list` - List configured servers
- `:mcp remove <name>` - Remove a server
- `:mcp auth <name>` - Configure authentication

## Transport Types

- **Stdio**: Local subprocess communication
- **HTTP**: Remote server via HTTP
- **SSE**: Server-Sent Events for streaming

## Examples

```
:mcp add myserver --type stdio --command npx --args "mcp-server"
:mcp add remote --type http --url https://api.example.com/mcp
:mcp list
```
"#
            .to_string(),
            examples: vec![],
            related: vec!["skills".to_string()],
            see_also: vec!["MCP authentication".to_string()],
        });

        self.register(HelpEntry {
            id: "session".to_string(),
            title: "Session Management".to_string(),
            category: "Sessions".to_string(),
            content: r#"# Session Management

Sessions keep your conversations organized and allow switching between contexts.

## Commands

- `:session new [name]` - Create a new session
- `:session list` - List all sessions
- `:session switch <id>` - Switch to a session
- `:session rename <id> <name>` - Rename a session
- `:session delete <id>` - Delete a session

## Session Features

- Persistent conversation history
- Per-session tool call tracking
- Workspace associations
- Profile isolation

## Examples

```
:session new my-project
:session list
:session switch abc123
```
"#
            .to_string(),
            examples: vec![],
            related: vec!["checkpoint".to_string()],
            see_also: vec!["session storage".to_string()],
        });

        self.register(HelpEntry {
            id: "keyboard".to_string(),
            title: "Keyboard Shortcuts".to_string(),
            category: "Keyboard".to_string(),
            content: r#"# Keyboard Shortcuts

## Normal Mode

| Key | Action |
|-----|--------|
| `:` | Enter command mode |
| `i` | Enter insert mode |
| `q` | Quit |
| `j` | Move down |
| `k` | Move up |
| `h` | Move left |
| `l` | Move right |
| `g` | Go to top |
| `G` | Go to bottom |
| `c` | New session |
| `s` | Switch session |

## Insert Mode

| Key | Action |
|-----|--------|
| `Esc` | Return to normal mode |
| `Ctrl+C` | Cancel input |
| `Ctrl+W` | Delete word |
| `Ctrl+U` | Delete line |

## Command Mode

| Key | Action |
|-----|--------|
| `Esc` | Cancel command |
| `Enter` | Execute command |
| `Up` | Previous command |
| `Down` | Next command |
"#
            .to_string(),
            examples: vec![],
            related: vec!["help".to_string()],
            see_also: vec!["custom keybindings".to_string()],
        });

        self.register(HelpEntry {
            id: "checkpoint".to_string(),
            title: "Checkpoint Management".to_string(),
            category: "Sessions".to_string(),
            content: r#"# Checkpoints

Checkpoints capture file state before mutations, enabling safe restoration.

## Commands

- `:checkpoint create [name]` - Create a checkpoint
- `:checkpoint list` - List checkpoints
- `:checkpoint restore <id>` - Restore files
- `:checkpoint preview <id>` - Preview changes

## Automatic Checkpoints

Checkpoints are automatically created before:
- File writes
- Patch applications
- Shell commands that modify files
- Directory operations

## Restoration

Restoring a checkpoint will:
1. Show diff between current and checkpoint
2. Require confirmation
3. Restore all files to checkpoint state
4. Roll back conversation to that point
"#
            .to_string(),
            examples: vec![],
            related: vec!["session".to_string()],
            see_also: vec!["restore".to_string()],
        });
    }

    fn register(&mut self, entry: HelpEntry) {
        self.entries.insert(entry.id.clone(), entry);
    }

    fn register_category(&mut self, name: &str, id: &str, description: &str) {
        self.categories.insert(
            id.to_string(),
            HelpCategory {
                id: id.to_string(),
                name: name.to_string(),
                description: description.to_string(),
                entries: Vec::new(),
            },
        );
    }

    pub fn get(&self, id: &str) -> Option<&HelpEntry> {
        self.entries.get(id)
    }

    pub fn search(&self, query: &str) -> Vec<&HelpEntry> {
        let query_lower = query.to_lowercase();
        self.entries
            .values()
            .filter(|entry| {
                entry.id.contains(&query_lower)
                    || entry.title.to_lowercase().contains(&query_lower)
                    || entry.category.to_lowercase().contains(&query_lower)
                    || entry.content.contains(&query_lower)
            })
            .collect()
    }

    pub fn list_by_category(&self, category: &str) -> Vec<&HelpEntry> {
        self.entries
            .values()
            .filter(|e| e.category == category)
            .collect()
    }

    pub fn list_categories(&self) -> Vec<&HelpCategory> {
        self.categories.values().collect()
    }

    pub fn list_all(&self) -> Vec<&HelpEntry> {
        self.entries.values().collect()
    }

    pub fn render_markdown(&self, id: &str) -> Option<String> {
        self.get(id).map(|e| e.content.clone())
    }
}

impl Default for HelpSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl HelpEntry {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            category: String::new(),
            content: String::new(),
            examples: Vec::new(),
            related: Vec::new(),
            see_also: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_help_system_new() {
        let system = HelpSystem::new();
        assert!(!system.list_all().is_empty());
    }

    #[test]
    fn test_help_system_get() {
        let system = HelpSystem::new();
        let help = system.get("help");
        assert!(help.is_some());
        assert_eq!(help.unwrap().title, "Help Command");
    }

    #[test]
    fn test_help_system_search() {
        let system = HelpSystem::new();
        let results = system.search("session");
        assert!(!results.is_empty());
    }

    #[test]
    fn test_help_system_categories() {
        let system = HelpSystem::new();
        let categories = system.list_categories();
        assert!(!categories.is_empty());
    }

    #[test]
    fn test_help_system_list_by_category() {
        let system = HelpSystem::new();
        let entries = system.list_by_category("Skills");
        assert!(!entries.is_empty());
    }

    #[test]
    fn test_help_entry_new() {
        let entry = HelpEntry::new("test", "Test Entry");
        assert_eq!(entry.id, "test");
        assert_eq!(entry.title, "Test Entry");
    }

    #[test]
    fn test_render_markdown() {
        let system = HelpSystem::new();
        let rendered = system.render_markdown("keyboard");
        assert!(rendered.is_some());
        assert!(rendered.unwrap().contains("Keyboard Shortcuts"));
    }
}
