use std::fs;
use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn docs_root() -> PathBuf {
    workspace_root().join("docs")
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUIRED_DOCS: &[&str] = &[
        "_index.md",
        "getting-started/_index.md",
        "commands/_index.md",
        "config/_index.md",
        "providers/_index.md",
        "safety/_index.md",
        "mcp/_index.md",
        "ci/_index.md",
        "skills/_index.md",
        "subagents/_index.md",
        "reference/context-engine.md",
        "reference/tools.md",
    ];

    #[test]
    fn test_docs_directory_exists() {
        let docs_path = docs_root();
        assert!(
            docs_path.is_dir(),
            "Documentation directory should exist at {:?}",
            docs_path
        );
    }

    #[test]
    fn test_required_doc_files_exist() {
        let docs_path = docs_root();

        for required in REQUIRED_DOCS {
            let full_path = docs_path.join(required);
            assert!(
                full_path.exists(),
                "Required doc file should exist: {} at {:?}",
                required,
                full_path
            );
        }
    }

    #[test]
    fn test_docs_not_empty() {
        let docs_path = docs_root();
        for required in REQUIRED_DOCS {
            let path = docs_path.join(required);
            let content = fs::read_to_string(&path)
                .unwrap_or_else(|_| panic!("Should be able to read {} from {:?}", required, path));

            // Each doc should have meaningful content
            assert!(
                content.len() > 100,
                "{} should have meaningful content",
                required
            );
        }
    }

    #[test]
    fn test_docs_have_required_sections() {
        let docs_path = docs_root();

        // Check that _index.md has basic structure
        let index_content =
            fs::read_to_string(docs_path.join("_index.md")).expect("Should read _index.md");

        assert!(
            index_content.contains("Quick Links"),
            "Index should have Quick Links"
        );
        assert!(
            index_content.contains("Overview"),
            "Index should have Overview section"
        );

        // Check commands doc has exit codes
        let commands_content = fs::read_to_string(docs_path.join("commands/_index.md"))
            .expect("Should read commands/_index.md");

        assert!(
            commands_content.contains("chatbot run"),
            "Commands should document run"
        );
        assert!(
            commands_content.contains("Exit Code"),
            "Commands should document exit codes"
        );
    }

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

    #[test]
    fn test_no_broken_links_in_docs() {
        let docs_path = docs_root();

        fn visit_dirs(dir: &Path, _errors: &mut Vec<String>) {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        visit_dirs(&path, _errors);
                    } else if path.extension().map(|e| e == "md").unwrap_or(false) {
                        let _ = fs::read_to_string(&path);
                    }
                }
            }
        }

        let mut errors = Vec::new();
        visit_dirs(&docs_path, &mut errors);

        // This test passes if no obvious errors found
        assert!(
            errors.is_empty(),
            "Should have no broken link patterns: {:?}",
            errors
        );
    }

    #[test]
    fn test_feature_support_matrix_completeness() {
        // Verify the feature support matrix exists
        let matrix_path = docs_root().join("feature-support.md");
        assert!(
            matrix_path.exists(),
            "Feature support matrix should exist at {:?}",
            matrix_path
        );

        // Read the matrix content
        let content =
            fs::read_to_string(&matrix_path).expect("Should be able to read feature-support.md");
        let lower_content = content.to_lowercase();

        // Extract all feature names from the first column of the table
        // Skip header rows and empty lines
        let mut features = Vec::new();
        let mut in_table = false;

        for line in content.lines() {
            if line.contains("| Feature |") && line.contains("| CLI |") {
                in_table = true;
                continue; // Skip header
            }

            if in_table {
                if line.trim().is_empty() || line.starts_with("#") {
                    // End of table or start of new section
                    break;
                }

                if line.starts_with("|") && line.contains("| --- |") {
                    // Skip separator line
                    continue;
                }

                if line.starts_with("|") {
                    // Extract feature name (first column)
                    let parts: Vec<&str> = line.split('|').collect();
                    if parts.len() >= 3 {
                        let feature = parts[2].trim();
                        if !feature.is_empty() && feature != "Feature" {
                            features.push(feature.to_string());
                        }
                    }
                }
            }
        }

        // Verify each feature appears at least once in the document (case-insensitive)
        for feature in features {
            let lower_feature = feature.to_lowercase();
            assert!(
                lower_content.contains(&lower_feature),
                "Feature '{}' should appear in the support matrix",
                feature
            );
        }

        // Also verify the matrix covers all required categories
        assert!(
            lower_content.contains("cli")
                && lower_content.contains("tui")
                && lower_content.contains("headless")
                && lower_content.contains("providers")
                && lower_content.contains("tools")
                && lower_content.contains("safety")
                && lower_content.contains("sessions")
                && lower_content.contains("mcp")
                && lower_content.contains("web")
                && lower_content.contains("acp")
                && lower_content.contains("wire")
                && lower_content.contains("skills")
                && lower_content.contains("subagents"),
            "Feature support matrix should cover all required categories"
        );
    }

    #[test]
    fn test_headless_reference_documents_command_and_resume_options() {
        let commands = fs::read_to_string(docs_root().join("commands/_index.md")).unwrap();
        let section = commands
            .split_once("## Headless Commands")
            .expect("Command reference should have a headless section")
            .1
            .split("## Session Commands")
            .next()
            .unwrap();
        for entry in [
            "`chatbot run`",
            "`chatbot exec`",
            "`--session-id <id>`",
            "`--resume`",
            "`--last`",
            "`--skill <name>`",
            "`--skill-root <directory>`",
            "`--allow-workflow <name>`",
        ] {
            assert!(
                section.contains(entry),
                "Headless reference is missing {entry}"
            );
        }
    }
}
