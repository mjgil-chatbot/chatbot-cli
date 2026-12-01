#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn test_providers_documentation() {
        let docs_path = docs_root();
        let providers_content = fs::read_to_string(docs_path.join("providers/_index.md"))
            .expect("Should read providers/_index.md");

        // Should document major providers
        assert!(
            providers_content.contains("OpenAI"),
            "Should document OpenAI"
        );
        assert!(
            providers_content.contains("Anthropic"),
            "Should document Anthropic"
        );
        assert!(
            providers_content.contains("Gemini"),
            "Should document Gemini"
        );
    }

    #[test]
    fn test_safety_documentation() {
        let docs_path = docs_root();
        let safety_content = fs::read_to_string(docs_path.join("safety/_index.md"))
            .expect("Should read safety/_index.md");

        // Should document approval workflow
        assert!(
            safety_content.contains("Permission"),
            "Should document permissions"
        );
        assert!(
            safety_content.contains("Approval"),
            "Should document approval workflow"
        );
        // Should document sandboxing
        assert!(
            safety_content.contains("Sandboxing") || safety_content.contains("sandbox"),
            "Should document sandboxing"
        );
        // Should document full-access warnings
        assert!(
            safety_content.contains("FullAccess") || safety_content.contains("Full Access"),
            "Should document full-access"
        );
        // Should document network policy
        assert!(
            safety_content.contains("Network") || safety_content.contains("network"),
            "Should document network"
        );
        // Should document secret handling
        assert!(
            safety_content.contains("Secret") || safety_content.contains("redact"),
            "Should document secret handling"
        );
        // Should document managed policies
        assert!(
            safety_content.contains("Policy") || safety_content.contains("policy"),
            "Should document policies"
        );
        // Should document audit trail
        assert!(
            safety_content.contains("Audit") || safety_content.contains("audit"),
            "Should document audit trail"
        );
    }

    #[test]
    fn test_ci_documentation() {
        let docs_path = docs_root();
        let ci_content =
            fs::read_to_string(docs_path.join("ci/_index.md")).expect("Should read ci/_index.md");

        // Should have GitHub Actions example
        assert!(
            ci_content.contains("GitHub Actions"),
            "Should document GitHub Actions"
        );
        assert!(
            ci_content.contains("Exit Code"),
            "Should document CI exit codes"
        );
    }

    #[test]
    fn test_context_engine_documentation() {
        let docs_path = docs_root();
        let context_content =
            fs::read_to_string(docs_path.join("reference").join("context-engine.md"))
                .expect("Should read reference/context-engine.md");

        // Should document major context engine components
        assert!(
            context_content.contains("Workspace Discovery"),
            "Should document workspace discovery"
        );
        assert!(
            context_content.contains("Ignore Rules"),
            "Should document ignore rules"
        );
        assert!(
            context_content.contains("File Mentions"),
            "Should document file mentions"
        );
        assert!(
            context_content.contains("Context Ranking"),
            "Should document context ranking"
        );
        assert!(
            context_content.contains("Token Budget"),
            "Should document token budget"
        );
    }

    #[test]
    fn test_tools_documentation() {
        let docs_path = docs_root();
        let tools_content = fs::read_to_string(docs_path.join("reference").join("tools.md"))
            .expect("Should read reference/tools.md");

        // Should document major built-in tools
        assert!(
            tools_content.contains("## ListDir"),
            "Should document ListDir tool"
        );
        assert!(
            tools_content.contains("## ReadFile"),
            "Should document ReadFile tool"
        );
        assert!(
            tools_content.contains("## Glob"),
            "Should document Glob tool"
        );
        assert!(
            tools_content.contains("## Grep"),
            "Should document Grep tool"
        );
        assert!(
            tools_content.contains("## WriteFile"),
            "Should document WriteFile tool"
        );
        assert!(
            tools_content.contains("## Shell"),
            "Should document Shell tool"
        );
    }
}
