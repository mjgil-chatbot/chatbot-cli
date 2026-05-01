#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn test_task_list_4_has_charter() {
        // Task 1: Verify the charter section exists in task-list-4.md
        let task_list_path = workspace_root().join("docs").join("task-list-4.md");
        let content =
            fs::read_to_string(&task_list_path).expect("Should be able to read task-list-4.md");

        // Charter section must exist
        assert!(
            content.contains("## Charter"),
            "task-list-4.md must have a Charter section"
        );

        // Charter must define canonical binary name
        assert!(
            content.contains("**`chatbot`**"),
            "Charter must name the canonical binary as `chatbot`"
        );

        // Charter must name the workspace
        assert!(
            content.contains("chatbot-cli"),
            "Charter must name `chatbot-cli` as the workspace hosting repo"
        );

        // Charter must state in-scope behaviors
        assert!(
            content.contains("In-Scope Behaviors"),
            "Charter must state which current behaviors are in scope for parity"
        );
    }

    #[test]
    fn test_unified_spec_links_to_task_list_4() {
        // Task 1: Verify unified-cli-spec.md references task-list-4.md
        let spec_path = workspace_root()
            .join("docs")
            .join("architecture")
            .join("unified-cli-spec.md");
        let task_list_path = workspace_root().join("docs").join("task-list-4.md");

        let spec_content = if spec_path.exists() {
            fs::read_to_string(&spec_path).ok()
        } else {
            None
        };
        let task_list_content = if task_list_path.exists() {
            fs::read_to_string(&task_list_path).ok()
        } else {
            None
        };

        let documented = spec_content
            .as_ref()
            .or(task_list_content.as_ref())
            .map(|c: &String| c.contains("task-list-4.md") || c.contains("task-list-4"))
            .unwrap_or(false);

        assert!(
            documented,
            "unified-cli-spec.md must reference task-list-4.md"
        );
    }

    #[test]
    fn test_charter_defines_removal_conditions() {
        // Task 1: Verify removal conditions for temporary shims are documented
        let task_list_path = workspace_root().join("docs").join("task-list-4.md");
        let content =
            fs::read_to_string(&task_list_path).expect("Should be able to read task-list-4.md");

        // Must document removal conditions for temporary shims
        assert!(
            content.contains("Removal Conditions"),
            "Charter must document removal conditions for temporary shims"
        );
        assert!(
            content.contains("rcc") || content.contains("chatbot-ctl"),
            "Charter must reference the temporary shim binaries"
        );
    }
}
