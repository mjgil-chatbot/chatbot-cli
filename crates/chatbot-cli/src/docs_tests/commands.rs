#[cfg(test)]
mod tests {
    use super::super::*;

    // Task 2: Canonical command names tests
    #[test]
    fn test_command_glossary_exists() {
        // Verify the Command Glossary section exists
        let task_list_path = workspace_root().join("docs").join("task-list-4.md");
        let content =
            fs::read_to_string(&task_list_path).expect("Should be able to read task-list-4.md");

        assert!(
            content.contains("## Command Glossary"),
            "task-list-4.md must have a Command Glossary section"
        );
    }

    #[test]
    fn test_command_glossary_canonical_commands() {
        // Verify all canonical commands are listed
        let task_list_path = workspace_root().join("docs").join("task-list-4.md");
        let content =
            fs::read_to_string(&task_list_path).expect("Should be able to read task-list-4.md");

        let canonical_commands = [
            "chat",
            "exec",
            "provider",
            "auth",
            "mcp",
            "config",
            "session",
            "system",
            "doctor",
            "import legacy",
        ];
        for cmd in canonical_commands {
            assert!(
                content.contains(&format!("| `{}` |", cmd)),
                "Command Glossary must list `{}`",
                cmd
            );
        }
    }

    #[test]
    fn test_command_glossary_alias_policy() {
        // Verify alias policy is documented
        let task_list_path = workspace_root().join("docs").join("task-list-4.md");
        let content =
            fs::read_to_string(&task_list_path).expect("Should be able to read task-list-4.md");

        assert!(
            content.contains("### Alias Policy"),
            "Command Glossary must have an Alias Policy section"
        );
        assert!(
            content.contains("Provider shorthands"),
            "Alias Policy must cover provider shorthands"
        );
    }

    #[test]
    fn test_command_glossary_rejection_policy() {
        // Verify rejection policy is documented
        let task_list_path = workspace_root().join("docs").join("task-list-4.md");
        let content =
            fs::read_to_string(&task_list_path).expect("Should be able to read task-list-4.md");

        assert!(
            content.contains("### Rejection Policy"),
            "Command Glossary must have a Rejection Policy section"
        );
        assert!(
            content.contains("chatbot run"),
            "Rejection Policy must cover removed 'run' spelling"
        );
    }

    #[test]
    fn test_unified_spec_command_surface() {
        // Verify unified-cli-spec.md has updated command surface
        let spec_path = workspace_root()
            .join("docs")
            .join("architecture")
            .join("unified-cli-spec.md");
        let content =
            fs::read_to_string(&spec_path).expect("Should be able to read unified-cli-spec.md");

        // Should document the canonical commands
        assert!(
            content.contains("`chatbot exec`"),
            "unified-cli-spec.md must document `chatbot exec`"
        );
        assert!(
            content.contains("`chatbot session"),
            "unified-cli-spec.md must document session commands"
        );
    }
}
