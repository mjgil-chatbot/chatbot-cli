use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct ToolNameMapping {
    pub canonical: String,
    pub aliases: Vec<String>,
    pub description: &'static str,
}

pub struct ToolNames;

impl ToolNames {
    pub fn get_all_mappings() -> HashMap<String, ToolNameMapping> {
        let mut map = HashMap::new();

        map.insert(
            "apply_patch".to_string(),
            ToolNameMapping {
                canonical: "apply_patch".to_string(),
                aliases: vec!["patch".to_string(), "apply".to_string()],
                description: "Apply a unified diff patch to files",
            },
        );

        map.insert(
            "ask_user_question".to_string(),
            ToolNameMapping {
                canonical: "ask_user_question".to_string(),
                aliases: vec![
                    "ask".to_string(),
                    "question".to_string(),
                    "ask_user".to_string(),
                ],
                description: "Ask the user a question with multiple choice options",
            },
        );

        map.insert(
            "git_apply_patch".to_string(),
            ToolNameMapping {
                canonical: "git_apply_patch".to_string(),
                aliases: vec!["gitapply".to_string(), "git_apply".to_string()],
                description: "Apply patches using git apply command",
            },
        );

        map.insert(
            "git_diff".to_string(),
            ToolNameMapping {
                canonical: "git_diff".to_string(),
                aliases: vec!["diff".to_string(), "gitdiff".to_string()],
                description: "Get git diff output between commits, branches, or paths",
            },
        );

        map.insert(
            "git_status".to_string(),
            ToolNameMapping {
                canonical: "git_status".to_string(),
                aliases: vec![
                    "status".to_string(),
                    "gitstatus".to_string(),
                    "git".to_string(),
                ],
                description: "Get git repository status",
            },
        );

        map.insert(
            "glob".to_string(),
            ToolNameMapping {
                canonical: "glob".to_string(),
                aliases: vec![
                    "find".to_string(),
                    "glob_files".to_string(),
                    "find_files".to_string(),
                ],
                description: "Find files matching glob patterns",
            },
        );

        map.insert(
            "grep".to_string(),
            ToolNameMapping {
                canonical: "grep".to_string(),
                aliases: vec![
                    "search_text".to_string(),
                    "find_text".to_string(),
                    "grep_text".to_string(),
                ],
                description: "Search for text patterns in files",
            },
        );

        map.insert(
            "image_input".to_string(),
            ToolNameMapping {
                canonical: "image_input".to_string(),
                aliases: vec![
                    "image".to_string(),
                    "validate_image".to_string(),
                    "image_preview".to_string(),
                ],
                description: "Validate image file for input",
            },
        );

        map.insert(
            "list_dir".to_string(),
            ToolNameMapping {
                canonical: "list_dir".to_string(),
                aliases: vec![
                    "ls".to_string(),
                    "dir".to_string(),
                    "list".to_string(),
                    "listdir".to_string(),
                ],
                description: "List directory contents",
            },
        );

        map.insert(
            "open_browser_preview".to_string(),
            ToolNameMapping {
                canonical: "open_browser_preview".to_string(),
                aliases: vec![
                    "open_url".to_string(),
                    "browser".to_string(),
                    "preview".to_string(),
                    "open_preview".to_string(),
                ],
                description: "Open URL in browser preview",
            },
        );

        map.insert(
            "read_file".to_string(),
            ToolNameMapping {
                canonical: "read_file".to_string(),
                aliases: vec![
                    "read".to_string(),
                    "cat".to_string(),
                    "file".to_string(),
                    "view".to_string(),
                ],
                description: "Read file contents",
            },
        );

        map.insert(
            "run_tests".to_string(),
            ToolNameMapping {
                canonical: "run_tests".to_string(),
                aliases: vec![
                    "test".to_string(),
                    "runtest".to_string(),
                    "tests".to_string(),
                    "run_test".to_string(),
                ],
                description: "Run test suite",
            },
        );

        map.insert(
            "shell".to_string(),
            ToolNameMapping {
                canonical: "shell".to_string(),
                aliases: vec![
                    "exec".to_string(),
                    "command".to_string(),
                    "bash".to_string(),
                    "cmd".to_string(),
                ],
                description: "Execute shell command",
            },
        );

        map.insert(
            "str_replace".to_string(),
            ToolNameMapping {
                canonical: "str_replace".to_string(),
                aliases: vec![
                    "replace".to_string(),
                    "sed".to_string(),
                    "replace_text".to_string(),
                    "substitute".to_string(),
                ],
                description: "Replace text in file",
            },
        );

        map.insert(
            "web_fetch".to_string(),
            ToolNameMapping {
                canonical: "web_fetch".to_string(),
                aliases: vec![
                    "fetch".to_string(),
                    "http".to_string(),
                    "curl".to_string(),
                    "webget".to_string(),
                ],
                description: "Fetch web content",
            },
        );

        map.insert(
            "web_search".to_string(),
            ToolNameMapping {
                canonical: "web_search".to_string(),
                aliases: vec![
                    "web_search_query".to_string(),
                    "internet_search".to_string(),
                    "web_lookup".to_string(),
                ],
                description: "Search the web",
            },
        );

        map.insert(
            "write_file".to_string(),
            ToolNameMapping {
                canonical: "write_file".to_string(),
                aliases: vec![
                    "write".to_string(),
                    "create_file".to_string(),
                    "save".to_string(),
                    "edit".to_string(),
                ],
                description: "Write content to file",
            },
        );

        map
    }

    pub fn resolve_name(name: &str) -> Option<String> {
        let mappings = Self::get_all_mappings();

        // Direct match
        if mappings.contains_key(name) {
            return Some(name.to_string());
        }

        // Case-insensitive match
        let name_lower = name.to_lowercase();
        for (canonical, mapping) in &mappings {
            if canonical.to_lowercase() == name_lower {
                return Some(canonical.clone());
            }
            if mapping
                .aliases
                .iter()
                .any(|a| a.to_lowercase() == name_lower)
            {
                return Some(canonical.clone());
            }
        }

        None
    }

    pub fn get_canonical_names() -> Vec<String> {
        Self::get_all_mappings().into_keys().collect()
    }

    pub fn get_aliases_for(canonical: &str) -> Vec<String> {
        Self::get_all_mappings()
            .get(canonical)
            .map(|m| m.aliases.clone())
            .unwrap_or_default()
    }

    pub fn is_duplicate_alias(alias: &str, mappings: &HashMap<String, ToolNameMapping>) -> bool {
        let mut count = 0;
        for mapping in mappings.values() {
            if mapping.canonical == alias {
                count += 1;
            }
            if mapping.aliases.iter().any(|a| a == alias) {
                count += 1;
            }
        }
        count > 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_name_direct() {
        assert_eq!(ToolNames::resolve_name("glob"), Some("glob".to_string()));
    }

    #[test]
    fn test_resolve_name_alias() {
        assert_eq!(ToolNames::resolve_name("find"), Some("glob".to_string()));
    }

    #[test]
    fn test_resolve_name_case_insensitive() {
        assert_eq!(ToolNames::resolve_name("GLOB"), Some("glob".to_string()));
        assert_eq!(ToolNames::resolve_name("Find"), Some("glob".to_string()));
    }

    #[test]
    fn test_resolve_name_unknown() {
        assert_eq!(ToolNames::resolve_name("nonexistent_tool_xyz"), None);
    }

    #[test]
    fn test_get_all_canonical_names() {
        let names = ToolNames::get_canonical_names();
        assert_eq!(names.len(), 17);
        assert!(names.contains(&"glob".to_string()));
        assert!(names.contains(&"shell".to_string()));
    }

    #[test]
    fn test_get_aliases_for() {
        let aliases = ToolNames::get_aliases_for("glob");
        assert!(aliases.contains(&"find".to_string()));
        assert!(aliases.contains(&"glob_files".to_string()));
    }

    #[test]
    fn test_no_duplicate_aliases() {
        let mappings = ToolNames::get_all_mappings();
        let all_aliases: Vec<String> = mappings
            .values()
            .flat_map(|m| m.aliases.iter().cloned())
            .collect();

        for alias in &all_aliases {
            let count = all_aliases.iter().filter(|a| *a == alias).count();
            assert_eq!(count, 1, "Duplicate alias found: {}", alias);
        }
    }

    #[test]
    fn test_canonical_name_not_alias_of_another() {
        let mappings = ToolNames::get_all_mappings();
        for (canonical, mapping) in &mappings {
            for alias in &mapping.aliases {
                for (other_canonical, other_mapping) in &mappings {
                    if canonical != other_canonical {
                        assert!(
                            !other_mapping.aliases.contains(alias),
                            "Alias '{}' of '{}' is canonical name of '{}'",
                            alias,
                            canonical,
                            other_canonical
                        );
                    }
                }
            }
        }
    }
}
