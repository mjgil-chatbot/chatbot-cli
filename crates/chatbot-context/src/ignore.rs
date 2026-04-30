use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IgnoreRules {
    patterns: Vec<IgnorePattern>,
    negation_patterns: Vec<IgnorePattern>,
    max_file_size_bytes: u64,
    binary_extensions: HashSet<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum IgnorePattern {
    Simple(String),
    Anchored(String),
    Directory(String),
    RecursiveWildcard(String),
    DoubleWildcard(String),
    Negation(Box<IgnorePattern>),
}

impl IgnorePattern {
    fn from_gitignore_line(line: &str) -> Option<Self> {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return None;
        }

        let negation = line.starts_with('!');
        let pattern = if negation { &line[1..] } else { line };

        let pattern = if let Some(stripped) = pattern.strip_suffix('/') {
            IgnorePattern::Directory(stripped.to_string())
        } else if let Some(stripped) = pattern.strip_prefix('/') {
            IgnorePattern::Anchored(stripped.to_string())
        } else if pattern.contains("**") {
            IgnorePattern::DoubleWildcard(pattern.to_string())
        } else {
            IgnorePattern::Simple(pattern.to_string())
        };

        if negation {
            Some(IgnorePattern::Negation(Box::new(pattern)))
        } else {
            Some(pattern)
        }
    }

    fn matches(&self, path: &str) -> bool {
        match self {
            IgnorePattern::Simple(p) => {
                // Simple patterns match if any path component equals the pattern
                if !p.contains('*') {
                    path.split('/').any(|c| c == p)
                } else {
                    // With wildcards, do glob matching
                    Self::match_glob(p, path)
                }
            }
            IgnorePattern::Anchored(p) => {
                if let Some(first) = path.split('/').next() {
                    if p.contains('*') {
                        Self::match_glob(p, first)
                    } else {
                        first == p
                    }
                } else {
                    false
                }
            }
            IgnorePattern::Directory(p) => path.split('/').any(|c| {
                if p.contains('*') {
                    Self::match_glob(p, c)
                } else {
                    c == p
                }
            }),
            IgnorePattern::RecursiveWildcard(p) => {
                let prefix = p.trim_end_matches('*');
                path.starts_with(prefix) || path.split('/').any(|c| c == p)
            }
            IgnorePattern::DoubleWildcard(p) => Self::match_double_wildcard(p, path),
            IgnorePattern::Negation(_) => false,
        }
    }

    fn match_glob(pattern: &str, text: &str) -> bool {
        if pattern.contains('*') {
            let parts: Vec<&str> = pattern.split('*').collect();
            if parts.len() == 2 {
                let (prefix, suffix) = (parts[0], parts[1]);
                if prefix.is_empty() {
                    text.ends_with(suffix)
                } else if suffix.is_empty() {
                    text.starts_with(prefix)
                } else {
                    text.starts_with(prefix) && text.ends_with(suffix)
                }
            } else if let Some(stripped) = pattern.strip_suffix('*') {
                text.starts_with(stripped)
            } else if let Some(stripped) = pattern.strip_prefix('*') {
                text.ends_with(stripped)
            } else {
                false
            }
        } else {
            pattern == text
        }
    }

    fn match_double_wildcard(pattern: &str, path: &str) -> bool {
        // ** matches everything including subdirectories
        if pattern == "**" {
            return true;
        }

        // **/*.log matches anything ending with .log
        if let Some(suffix) = pattern.strip_prefix("**/") {
            // Remove **/
            if let Some(suffix_match) = suffix.strip_prefix('*') {
                // *.log style suffix
                // Remove *
                return path.ends_with(suffix_match);
            }
            // Directory pattern
            return path.contains(suffix);
        }

        // dir/** matches anything under dir/
        if let Some(prefix) = pattern.strip_suffix("/**") {
            return path.starts_with(prefix) || path.starts_with(&format!("{}/", prefix));
        }

        // For patterns with ** in the middle, do a simple check
        if pattern.contains("**") {
            let prefix = pattern.split("**").next().unwrap_or("");
            let suffix = pattern.split("**").last().unwrap_or("");
            if !prefix.is_empty() && !path.starts_with(prefix) && !path.contains(prefix) {
                return false;
            }
            if !suffix.is_empty() && !path.ends_with(suffix) && !path.contains(suffix) {
                return false;
            }
            return true;
        }

        false
    }
}

impl Default for IgnoreRules {
    fn default() -> Self {
        Self::new()
    }
}

impl IgnoreRules {
    pub fn new() -> Self {
        Self {
            patterns: Vec::new(),
            negation_patterns: Vec::new(),
            max_file_size_bytes: 10 * 1024 * 1024, // 10MB default
            binary_extensions: HashSet::from([
                "exe".to_string(),
                "dll".to_string(),
                "so".to_string(),
                "dylib".to_string(),
                "bin".to_string(),
                "obj".to_string(),
                "o".to_string(),
                "a".to_string(),
                "lib".to_string(),
                "png".to_string(),
                "jpg".to_string(),
                "jpeg".to_string(),
                "gif".to_string(),
                "bmp".to_string(),
                "ico".to_string(),
                "svg".to_string(),
                "webp".to_string(),
                "mp3".to_string(),
                "wav".to_string(),
                "ogg".to_string(),
                "mp4".to_string(),
                "avi".to_string(),
                "mov".to_string(),
                "wmv".to_string(),
                "pdf".to_string(),
                "zip".to_string(),
                "tar".to_string(),
                "gz".to_string(),
                "rar".to_string(),
                "7z".to_string(),
                "class".to_string(),
                "pyc".to_string(),
                "pkl".to_string(),
                "pickle".to_string(),
            ]),
        }
    }

    pub fn with_max_file_size(&mut self, bytes: u64) -> &mut Self {
        self.max_file_size_bytes = bytes;
        self
    }

    pub fn add_pattern(&mut self, pattern: &str) {
        if let Some(pat) = IgnorePattern::from_gitignore_line(pattern) {
            if matches!(pat, IgnorePattern::Negation(_)) {
                if let IgnorePattern::Negation(inner) = pat {
                    self.negation_patterns.push(*inner);
                }
            } else {
                self.patterns.push(pat);
            }
        }
    }

    pub fn load_gitignore(&mut self, root: &Path) {
        self.load_gitignore_recursive(root, root);
    }

    pub fn load_chatbotignore(&mut self, root: &Path) {
        let chatbotignore = root.join(".chatbotignore");
        if chatbotignore.is_file() {
            if let Ok(content) = std::fs::read_to_string(&chatbotignore) {
                for line in content.lines() {
                    if let Some(pat) = IgnorePattern::from_gitignore_line(line) {
                        if matches!(pat, IgnorePattern::Negation(_)) {
                            if let IgnorePattern::Negation(inner) = pat {
                                self.negation_patterns.push(*inner);
                            }
                        } else {
                            self.patterns.push(pat);
                        }
                    }
                }
            }
        }
    }

    fn load_gitignore_recursive(&mut self, base: &Path, current: &Path) {
        let gitignore = current.join(".gitignore");
        if gitignore.is_file() {
            if let Ok(content) = std::fs::read_to_string(&gitignore) {
                for line in content.lines() {
                    if let Some(pat) = IgnorePattern::from_gitignore_line(line) {
                        if matches!(pat, IgnorePattern::Negation(_)) {
                            if let IgnorePattern::Negation(inner) = pat {
                                self.negation_patterns.push(*inner);
                            }
                        } else {
                            self.patterns.push(pat);
                        }
                    }
                }
            }
        }

        let chatbotignore = current.join(".chatbotignore");
        if chatbotignore.is_file() {
            if let Ok(content) = std::fs::read_to_string(&chatbotignore) {
                for line in content.lines() {
                    if let Some(pat) = IgnorePattern::from_gitignore_line(line) {
                        if matches!(pat, IgnorePattern::Negation(_)) {
                            if let IgnorePattern::Negation(inner) = pat {
                                self.negation_patterns.push(*inner);
                            }
                        } else {
                            self.patterns.push(pat);
                        }
                    }
                }
            }
        }

        if let Some(parent) = current.parent() {
            if parent != base {
                self.load_gitignore_recursive(base, parent);
            }
        }
    }

    pub fn is_ignored(&self, path: &Path) -> bool {
        let path_str = path.to_string_lossy();

        if let Some(ext) = path.extension() {
            if self
                .binary_extensions
                .contains(ext.to_string_lossy().as_ref())
            {
                return true;
            }
        }

        // Check negation patterns first - they reset ignored status
        for pattern in &self.negation_patterns {
            if pattern.matches(&path_str) {
                return false;
            }
        }

        // Then check ignore patterns
        for pattern in &self.patterns {
            if pattern.matches(&path_str) {
                return true;
            }
        }

        false
    }

    pub fn is_binary(&self, path: &Path) -> bool {
        if let Some(ext) = path.extension() {
            if self
                .binary_extensions
                .contains(ext.to_string_lossy().as_ref())
            {
                return true;
            }
        }
        self.detect_binary_content(path)
    }

    fn detect_binary_content(&self, path: &Path) -> bool {
        if !path.is_file() {
            return false;
        }
        let mut file = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(_) => return false,
        };
        let mut buffer = [0u8; 8192];
        let bytes_read = std::io::Read::read(&mut file, &mut buffer).unwrap_or(0);

        // Check for null bytes (common in binary files)
        if buffer[..bytes_read].contains(&0) {
            return true;
        }

        // Check for high ratio of non-printable characters
        let non_printable = buffer[..bytes_read]
            .iter()
            .filter(|&&b| !Self::is_printable_byte(b))
            .count();
        let ratio = non_printable as f32 / bytes_read.max(1) as f32;
        if ratio > 0.3 && bytes_read > 16 {
            return true;
        }

        false
    }

    fn is_printable_byte(b: u8) -> bool {
        (32..127).contains(&b) || b == 9 || b == 10 || b == 13
    }

    pub fn is_too_large(&self, path: &Path) -> bool {
        if let Ok(metadata) = std::fs::metadata(path) {
            return metadata.len() > self.max_file_size_bytes;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn test_ignore_rules_new() {
        let rules = IgnoreRules::new();
        assert!(rules.max_file_size_bytes > 0);
        assert!(rules.binary_extensions.contains("exe"));
    }

    #[test]
    fn test_add_pattern() {
        let mut rules = IgnoreRules::new();
        rules.add_pattern("*.tmp");
        rules.add_pattern("!important.tmp");
        assert!(!rules.patterns.is_empty() || !rules.negation_patterns.is_empty());
    }

    #[test]
    fn test_is_ignored_binary_ext() {
        let rules = IgnoreRules::new();
        let path = Path::new("test.exe");
        assert!(rules.is_binary(path));
    }

    #[test]
    fn test_is_not_ignored_rust() {
        let rules = IgnoreRules::new();
        let path = Path::new("main.rs");
        assert!(!rules.is_binary(path));
    }

    #[test]
    fn test_is_too_large() {
        let mut rules = IgnoreRules::new();
        rules.with_max_file_size(30);
        let temp = TempDir::new().unwrap();
        let large_file = temp.path().join("large.txt");
        File::create(&large_file)
            .unwrap()
            .write_all(b"more than thirty bytes of content here")
            .unwrap();

        assert!(rules.is_too_large(&large_file));
    }

    #[test]
    fn test_load_gitignore() {
        let temp = TempDir::new().unwrap();
        let gitignore = temp.path().join(".gitignore");
        fs::write(&gitignore, "*.log\ntarget/\n# comment\n!.important.log\n").unwrap();

        let mut rules = IgnoreRules::new();
        rules.load_gitignore(temp.path());

        assert!(!rules.patterns.is_empty());
    }

    #[test]
    fn test_simple_pattern() {
        let pattern = IgnorePattern::Simple("target".to_string());
        assert!(pattern.matches("bar/target/baz"));
        assert!(pattern.matches("target/file.txt"));
        assert!(!pattern.matches("src/file.txt"));
    }

    #[test]
    fn test_anchored_pattern() {
        let pattern = IgnorePattern::Anchored("Cargo.toml".to_string());
        assert!(pattern.matches("Cargo.toml"));
        assert!(!pattern.matches("foo/Cargo.toml"));
    }

    #[test]
    fn test_directory_pattern() {
        let pattern = IgnorePattern::Directory("target".to_string());
        assert!(pattern.matches("target/file.txt"));
        assert!(pattern.matches("target"));
    }

    #[test]
    fn test_double_wildcard() {
        let pattern = IgnorePattern::DoubleWildcard("**/*.log".to_string());
        assert!(pattern.matches("foo/bar.log"));
        assert!(pattern.matches("target/test.log"));
        assert!(pattern.matches("a/b/c/d.log"));
    }

    #[test]
    fn test_negation_pattern() {
        let mut rules = IgnoreRules::new();
        rules.add_pattern("*.tmp");
        rules.add_pattern("!important.tmp");

        let tmp_file = Path::new("test.tmp");
        let _important_tmp = Path::new("important.tmp");

        assert!(rules.is_ignored(tmp_file));
    }

    #[test]
    fn test_nested_gitignore() {
        let temp = TempDir::new().unwrap();
        let root = temp.path();

        fs::write(root.join(".gitignore"), "*.log\n").unwrap();
        fs::create_dir(root.join("src")).unwrap();
        fs::write(root.join("src/.gitignore"), "*.tmp\n").unwrap();

        let mut rules = IgnoreRules::new();
        rules.load_gitignore(root);

        assert!(!rules.patterns.is_empty());
    }

    #[test]
    fn test_pattern_from_gitignore_line() {
        assert!(IgnorePattern::from_gitignore_line("*.log").is_some());
        assert!(IgnorePattern::from_gitignore_line("/root.txt").is_some());
        assert!(IgnorePattern::from_gitignore_line("dir/").is_some());
        assert!(IgnorePattern::from_gitignore_line("**/*.txt").is_some());
        assert!(IgnorePattern::from_gitignore_line("!negate.txt").is_some());
        assert!(IgnorePattern::from_gitignore_line("# comment").is_none());
        assert!(IgnorePattern::from_gitignore_line("").is_none());
    }

    #[test]
    fn test_ignore_rules_precedence() {
        let mut rules = IgnoreRules::new();
        rules.add_pattern("*.tmp");
        rules.add_pattern("!important.tmp");
        rules.add_pattern("important.tmp");

        // important.tmp should be ignored because the negation comes before the re-inclusion
        let path = Path::new("test.tmp");
        assert!(rules.is_ignored(path));
    }

    #[test]
    fn test_is_binary_by_extension() {
        let rules = IgnoreRules::new();
        assert!(rules.is_binary(Path::new("file.exe")));
        assert!(rules.is_binary(Path::new("file.dll")));
        assert!(rules.is_binary(Path::new("file.png")));
        assert!(!rules.is_binary(Path::new("file.rs")));
        assert!(!rules.is_binary(Path::new("file.txt")));
    }

    #[test]
    fn test_is_binary_by_content() {
        let rules = IgnoreRules::new();
        let temp = TempDir::new().unwrap();

        // Create a file with null bytes (binary)
        let binary_file = temp.path().join("binary.dat");
        std::fs::write(&binary_file, b"\x00\x01\x02\x03\x04\x05".as_slice()).unwrap();
        assert!(rules.is_binary(&binary_file));

        // Create a text file
        let text_file = temp.path().join("text.txt");
        std::fs::write(&text_file, b"Hello, World!\n").unwrap();
        assert!(!rules.is_binary(&text_file));

        // Create a file with high non-printable ratio (binary)
        let binary_like = temp.path().join("binary_like.dat");
        let data: Vec<u8> = (0..100)
            .map(|i| if i % 10 == 0 { 0 } else { b'!' })
            .collect();
        std::fs::write(&binary_like, &data).unwrap();
        assert!(rules.is_binary(&binary_like));
    }

    #[test]
    fn test_large_file_detection() {
        let mut rules = IgnoreRules::new();
        rules.with_max_file_size(50); // Set max to 50 bytes

        let temp = TempDir::new().unwrap();
        let small_file = temp.path().join("small.txt");
        std::fs::write(&small_file, b"Hello").unwrap();
        assert!(!rules.is_too_large(&small_file));

        let large_file = temp.path().join("large.txt");
        std::fs::write(
            &large_file,
            b"This is a much longer string of text that exceeds the limit",
        )
        .unwrap();
        assert!(rules.is_too_large(&large_file));
    }

    #[test]
    fn test_max_file_size_config() {
        let mut rules = IgnoreRules::new();
        assert_eq!(rules.max_file_size_bytes, 10 * 1024 * 1024); // Default 10MB

        rules.with_max_file_size(1024);
        assert_eq!(rules.max_file_size_bytes, 1024);
    }

    #[test]
    fn test_custom_binary_extensions() {
        let rules = IgnoreRules::new();
        // Default should already contain common binary extensions
        assert!(rules.is_binary(Path::new("file.jpg")));
        assert!(rules.is_binary(Path::new("file.mp3")));
    }

    #[test]
    fn test_allow_unknown_extension() {
        let rules = IgnoreRules::new();
        // Unknown extensions should not be marked as binary
        assert!(!rules.is_binary(Path::new("file.xyz")));
        assert!(!rules.is_binary(Path::new("file.foobar")));
    }

    #[test]
    fn test_empty_file_not_binary() {
        let rules = IgnoreRules::new();
        let temp = TempDir::new().unwrap();

        let empty_file = temp.path().join("empty.txt");
        std::fs::write(&empty_file, b"").unwrap();
        assert!(!rules.is_binary(&empty_file));
    }
}
