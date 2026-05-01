use std::fs;
use std::path::{Path, PathBuf};

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

pub fn docs_root() -> PathBuf {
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
            docs_path.exists(),
            "docs directory should exist at {:?}",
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
}
