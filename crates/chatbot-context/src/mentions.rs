use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMention {
    pub raw: String,
    pub kind: MentionKind,
    pub path: PathBuf,
    pub line_range: Option<(usize, usize)>,
    pub symbol: Option<String>,
    pub ambiguity_candidates: Vec<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum MentionKind {
    File,
    Dir,
    Symbol,
    Glob,
}

pub struct MentionParser;

impl MentionParser {
    pub fn parse_mentions(input: &str) -> Vec<FileMention> {
        let mut mentions = Vec::new();
        let mut current_quote: Option<char> = None;
        let mut current_token = String::new();
        let chars = input.chars().peekable();

        for c in chars {
            match (c, &current_quote) {
                ('"', Some(_)) | ('\'', Some(_)) => {
                    current_quote = None;
                }
                ('"', None) | ('\'', None) => {
                    current_quote = Some(c);
                }
                (' ' | '\t' | '\n', None) if !current_token.is_empty() => {
                    if let Some(mention) = Self::parse_token(&current_token) {
                        mentions.push(mention);
                    }
                    current_token.clear();
                }
                _ => {
                    current_token.push(c);
                }
            }
        }

        if !current_token.is_empty() {
            if let Some(mention) = Self::parse_token(&current_token) {
                mentions.push(mention);
            }
        }

        mentions
    }

    pub fn parse_mentions_with_quote_support(input: &str) -> Vec<FileMention> {
        Self::parse_mentions(input)
    }

    fn parse_token(token: &str) -> Option<FileMention> {
        if token.starts_with("@file:") {
            let path = token.trim_start_matches("@file:");
            return Some(FileMention {
                raw: token.to_string(),
                kind: MentionKind::File,
                path: Self::parse_quoted_path(path),
                line_range: None,
                symbol: None,
                ambiguity_candidates: Vec::new(),
            });
        }

        if token.starts_with("@dir:") {
            let path = token.trim_start_matches("@dir:");
            return Some(FileMention {
                raw: token.to_string(),
                kind: MentionKind::Dir,
                path: Self::parse_quoted_path(path),
                line_range: None,
                symbol: None,
                ambiguity_candidates: Vec::new(),
            });
        }

        if token.starts_with("@symbol:") {
            let rest = token.trim_start_matches("@symbol:");
            let (path_str, symbol) = if let Some((p, s)) = rest.split_once('#') {
                (p, Some(s.to_string()))
            } else {
                (rest, None)
            };
            return Some(FileMention {
                raw: token.to_string(),
                kind: MentionKind::Symbol,
                path: Self::parse_quoted_path(path_str),
                line_range: None,
                symbol,
                ambiguity_candidates: Vec::new(),
            });
        }

        if token.starts_with("@glob:") {
            let pattern = token.trim_start_matches("@glob:");
            return Some(FileMention {
                raw: token.to_string(),
                kind: MentionKind::Glob,
                path: Self::parse_quoted_path(pattern),
                line_range: None,
                symbol: None,
                ambiguity_candidates: Vec::new(),
            });
        }

        if let Some((path_str, range_str)) = token.split_once(':') {
            if range_str.contains('-') && range_str.split('-').count() == 2 {
                let path = Self::parse_quoted_path(path_str);
                if Self::looks_like_file_path(&path) {
                    if let Some((start, end)) = Self::parse_line_range(range_str) {
                        return Some(FileMention {
                            raw: token.to_string(),
                            kind: MentionKind::File,
                            path,
                            line_range: Some((start, end)),
                            symbol: None,
                            ambiguity_candidates: Vec::new(),
                        });
                    }
                }
            }
        }

        None
    }

    fn parse_quoted_path(path: &str) -> PathBuf {
        let trimmed = path.trim_matches('"').trim_matches('\'');
        PathBuf::from(trimmed)
    }

    fn looks_like_file_path(path: &Path) -> bool {
        let s = path.to_string_lossy();
        s.ends_with(".rs")
            || s.ends_with(".ts")
            || s.ends_with(".js")
            || s.ends_with(".tsx")
            || s.ends_with(".jsx")
            || s.ends_with(".py")
            || s.ends_with(".go")
            || s.ends_with(".java")
            || s.ends_with(".md")
            || s.ends_with(".txt")
            || s.contains('/')
            || s.contains('\\')
    }

    fn parse_line_range(range: &str) -> Option<(usize, usize)> {
        let parts: Vec<&str> = range.split('-').collect();
        if parts.len() == 2 {
            let start = parts[0].parse().ok()?;
            let end = parts[1].parse().ok()?;
            if start <= end {
                return Some((start, end));
            }
        }
        None
    }

    pub fn resolve_path(mention: &FileMention, workspace_root: &Path) -> Option<PathBuf> {
        let path = &mention.path;

        if path.is_absolute() {
            if path.starts_with(workspace_root) {
                return Some(path.clone());
            }
            return None;
        }

        let resolved = workspace_root.join(path);
        if resolved.exists() {
            return Some(resolved);
        }

        let resolved_from_cwd = PathBuf::from(path);
        if resolved_from_cwd.exists() {
            return Some(resolved_from_cwd);
        }

        None
    }

    pub fn resolve_with_ambiguity(
        mention: &FileMention,
        workspace_root: &Path,
        ignore_rules: Option<&crate::ignore::IgnoreRules>,
    ) -> Vec<PathBuf> {
        let mut candidates = Vec::new();
        let path = &mention.path;

        if path.is_absolute() && path.starts_with(workspace_root) {
            if Self::path_passes_ignore(path, ignore_rules) {
                candidates.push(path.clone());
            }
            return candidates;
        }

        if let Some(parent) = path.parent() {
            let pattern = if parent.as_os_str().is_empty() {
                format!("**/{}", path.file_name().unwrap().to_string_lossy())
            } else {
                format!(
                    "{}/**/{}",
                    parent.to_string_lossy(),
                    path.file_name().unwrap().to_string_lossy()
                )
            };

            if let Ok(entries) =
                glob::glob(&format!("{}/{}", workspace_root.to_string_lossy(), pattern))
            {
                for entry in entries.flatten() {
                    if entry.is_file() && Self::path_passes_ignore(&entry, ignore_rules) {
                        candidates.push(entry);
                    }
                }
            }
        }

        candidates
    }

    fn path_passes_ignore(path: &Path, ignore_rules: Option<&crate::ignore::IgnoreRules>) -> bool {
        if let Some(rules) = ignore_rules {
            rules.is_ignored(path)
        } else {
            true
        }
    }

    pub fn validate_mention(
        mention: &FileMention,
        workspace_root: &Path,
        ignore_rules: Option<&crate::ignore::IgnoreRules>,
    ) -> Result<(), MentionValidationError> {
        if mention.path.to_string_lossy().contains("..") {
            return Err(MentionValidationError::PathTraversalAttempt);
        }

        if let Some(resolved) = Self::resolve_path(mention, workspace_root) {
            if !Self::path_passes_ignore(&resolved, ignore_rules) {
                return Err(MentionValidationError::PathIgnored(resolved));
            }
        } else {
            return Err(MentionValidationError::PathNotFound);
        }

        Ok(())
    }
}

#[derive(Debug, Clone)]
pub enum MentionValidationError {
    PathNotFound,
    PathIgnored(PathBuf),
    PathTraversalAttempt,
    AmbiguousMatch(Vec<PathBuf>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_file_mention() {
        let mentions = MentionParser::parse_mentions("Check @file:src/main.rs");
        assert_eq!(mentions.len(), 1);
        assert_eq!(mentions[0].kind, MentionKind::File);
        assert_eq!(mentions[0].path, PathBuf::from("src/main.rs"));
    }

    #[test]
    fn test_parse_dir_mention() {
        let mentions = MentionParser::parse_mentions("Look in @dir:src");
        assert_eq!(mentions.len(), 1);
        assert_eq!(mentions[0].kind, MentionKind::Dir);
    }

    #[test]
    fn test_parse_symbol_mention() {
        let mentions = MentionParser::parse_mentions("Find @symbol:main.rs#function");
        assert_eq!(mentions.len(), 1);
        assert_eq!(mentions[0].kind, MentionKind::Symbol);
        assert_eq!(mentions[0].symbol, Some("function".to_string()));
    }

    #[test]
    fn test_parse_glob_mention() {
        let mentions = MentionParser::parse_mentions("@glob:**/*.rs");
        assert_eq!(mentions.len(), 1);
        assert_eq!(mentions[0].kind, MentionKind::Glob);
    }

    #[test]
    fn test_parse_line_range() {
        let mentions = MentionParser::parse_mentions("src/main.rs:10-20");
        assert_eq!(mentions.len(), 1);
        assert_eq!(mentions[0].line_range, Some((10, 20)));
    }

    #[test]
    fn test_parse_multiple_mentions() {
        let input = "@file:src/main.rs and @dir:tests and @glob:**/*.rs";
        let mentions = MentionParser::parse_mentions(input);
        assert_eq!(mentions.len(), 3);
    }

    #[test]
    fn test_parse_no_mentions() {
        let mentions = MentionParser::parse_mentions("Just some regular text");
        assert!(mentions.is_empty());
    }

    #[test]
    fn test_resolve_absolute_path() {
        let mention = FileMention {
            raw: "@file:/tmp/test.rs".to_string(),
            kind: MentionKind::File,
            path: PathBuf::from("/tmp/test.rs"),
            line_range: None,
            symbol: None,
            ambiguity_candidates: Vec::new(),
        };
        let workspace = PathBuf::from("/home/user/project");
        let resolved = MentionParser::resolve_path(&mention, &workspace);
        assert!(resolved.is_none());
    }

    #[test]
    fn test_resolve_relative_path() {
        let temp = tempfile::TempDir::new().unwrap();
        let file_path = temp.path().join("src/main.rs");
        std::fs::create_dir_all(file_path.parent().unwrap()).unwrap();
        std::fs::write(&file_path, "test").unwrap();

        let mention = FileMention {
            raw: "@file:src/main.rs".to_string(),
            kind: MentionKind::File,
            path: PathBuf::from("src/main.rs"),
            line_range: None,
            symbol: None,
            ambiguity_candidates: Vec::new(),
        };
        let workspace = temp.path().to_path_buf();
        let resolved = MentionParser::resolve_path(&mention, &workspace);
        assert_eq!(resolved, Some(file_path));
    }

    #[test]
    fn test_parse_quoted_path_with_spaces() {
        let mentions = MentionParser::parse_mentions(r#"@file:"path with spaces/file.rs"#);
        assert_eq!(mentions.len(), 1);
        assert_eq!(mentions[0].path, PathBuf::from("path with spaces/file.rs"));
    }

    #[test]
    fn test_parse_single_quoted_path() {
        let mentions = MentionParser::parse_mentions("@file:'src/main.rs'");
        assert_eq!(mentions.len(), 1);
        assert_eq!(mentions[0].path, PathBuf::from("src/main.rs"));
    }

    #[test]
    fn test_validate_path_traversal_attempt() {
        let mention = FileMention {
            raw: "@file:../etc/passwd".to_string(),
            kind: MentionKind::File,
            path: PathBuf::from("../etc/passwd"),
            line_range: None,
            symbol: None,
            ambiguity_candidates: Vec::new(),
        };
        let result = MentionParser::validate_mention(&mention, &PathBuf::from("/workspace"), None);
        assert!(matches!(
            result,
            Err(MentionValidationError::PathTraversalAttempt)
        ));
    }

    #[test]
    fn test_parse_token_with_spaces_in_quotes() {
        let input = r#"@file:"src/main file.rs""#;
        let mentions = MentionParser::parse_mentions(input);
        assert_eq!(mentions.len(), 1);
        assert_eq!(mentions[0].path, PathBuf::from("src/main file.rs"));
    }

    #[test]
    fn test_dir_with_quoted_path() {
        let mentions = MentionParser::parse_mentions(r##"@dir:"path with spaces""##);
        assert_eq!(mentions.len(), 1);
        assert_eq!(mentions[0].path, PathBuf::from("path with spaces"));
    }

    #[test]
    fn test_looks_like_file_path() {
        let paths = vec![
            ("file.rs", true),
            ("file.ts", true),
            ("file.js", true),
            ("path/to/file.py", true),
            ("README.md", true),
            ("dir", false),
            ("Cargo", false),
        ];

        for (path_str, expected) in paths {
            let path = PathBuf::from(path_str);
            assert_eq!(
                MentionParser::looks_like_file_path(&path),
                expected,
                "Failed for: {}",
                path_str
            );
        }
    }

    #[test]
    fn test_file_mention_has_ambiguity_candidates_field() {
        let mention = FileMention {
            raw: "@file:src/main.rs".to_string(),
            kind: MentionKind::File,
            path: PathBuf::from("src/main.rs"),
            line_range: None,
            symbol: None,
            ambiguity_candidates: vec![
                PathBuf::from("src/main.rs"),
                PathBuf::from("tests/main.rs"),
            ],
        };
        assert_eq!(mention.ambiguity_candidates.len(), 2);
    }
}
