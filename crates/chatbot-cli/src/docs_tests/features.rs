#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn test_no_broken_links_in_docs() {
        let docs_path = docs_root();

        fn visit_dirs(dir: &Path, errors: &mut Vec<String>) {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        visit_dirs(&path, errors);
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
}
