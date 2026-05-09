use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Fixture for context ranking tests
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankingFixture {
    pub files: Vec<PathBuf>,
    pub mentions: Vec<String>,
    pub expected_order: Vec<String>,
}

/// Fixture for repo map tests
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoMapFixture {
    pub root: PathBuf,
    pub expected_languages: Vec<String>,
    pub expected_important_files: Vec<String>,
}

/// Fixture for symbol extraction tests
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolFixture {
    pub file: PathBuf,
    pub expected_symbols: usize,
    pub symbol_kinds: Vec<String>,
}

/// Fixture for ignore rules tests
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IgnoreFixture {
    pub patterns: Vec<String>,
    pub test_cases: Vec<IgnoreTestCase>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IgnoreTestCase {
    pub path: String,
    pub should_ignore: bool,
}

/// Fixture for instruction loading tests
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstructionFixture {
    pub files: Vec<InstructionFixtureFile>,
    pub expected_precedence_order: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstructionFixtureFile {
    pub name: String,
    pub content: String,
}

/// Test fixture utilities
pub struct Fixtures;

impl Fixtures {
    /// Create a test repo with multiple languages (internal helper for integration tests)
    pub fn create_multi_language_repo(root: &Path) -> PathBuf {
        // Rust project
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"test\"\nversion = \"0.1\"",
        )
        .unwrap();
        fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();

        // TypeScript
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("package.json"),
            "{\"name\": \"test\", \"dependencies\": {}}",
        )
        .unwrap();
        fs::write(root.join("src/index.ts"), "export const x = 1;\n").unwrap();

        // Python
        fs::write(root.join("requirements.txt"), "pytest>=7.0\n").unwrap();
        fs::write(root.join("main.py"), "def main():\n    pass\n").unwrap();

        // Go
        fs::write(root.join("go.mod"), "module test\ngo 1.21\n").unwrap();
        fs::write(root.join("main.go"), "package main\nfunc main() {}\n").unwrap();

        root.to_path_buf()
    }

    /// Create instruction files for precedence testing
    pub fn create_instruction_test_files(root: &Path) -> PathBuf {
        fs::write(
            root.join("AGENTS.md"),
            "# AGENTS Instructions\nDo AGENTS thing",
        )
        .unwrap();
        fs::create_dir_all(root.join(".chatbot")).unwrap();
        fs::write(
            root.join(".chatbot/instructions.md"),
            "# Chatbot Instructions\nDo chatbot thing",
        )
        .unwrap();
        fs::create_dir_all(root.join(".gemini")).unwrap();
        fs::write(
            root.join(".gemini/GEMINI.md"),
            "# Gemini Instructions\nDo gemini thing",
        )
        .unwrap();
        fs::write(
            root.join("CLAUDE.md"),
            "# CLAUDE Instructions\nDo claude thing",
        )
        .unwrap();
        fs::create_dir_all(root.join(".qwen")).unwrap();
        fs::write(
            root.join(".qwen/GEMINI.md"),
            "# Qwen Instructions\nDo qwen thing",
        )
        .unwrap();

        root.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ranking_fixture_serialization() {
        let fixture = RankingFixture {
            files: vec![PathBuf::from("src/main.rs")],
            mentions: vec!["main".to_string()],
            expected_order: vec!["src/main.rs".to_string()],
        };
        let json = serde_json::to_string(&fixture).unwrap();
        assert!(json.contains("main.rs"));
    }

    #[test]
    fn test_ignore_test_case_serialization() {
        let test_case = IgnoreTestCase {
            path: "*.log".to_string(),
            should_ignore: true,
        };
        let json = serde_json::to_string(&test_case).unwrap();
        assert!(json.contains("should_ignore"));
    }

    #[test]
    fn test_instruction_fixture_file_serialization() {
        let file = InstructionFixtureFile {
            name: "CLAUDE.md".to_string(),
            content: "# Instructions".to_string(),
        };
        let json = serde_json::to_string(&file).unwrap();
        assert!(json.contains("CLAUDE.md"));
    }

    #[test]
    fn test_repo_map_fixture_serialization() {
        let fixture = RepoMapFixture {
            root: PathBuf::from("/test"),
            expected_languages: vec!["Rust".to_string()],
            expected_important_files: vec!["Cargo.toml".to_string()],
        };
        let json = serde_json::to_string(&fixture).unwrap();
        assert!(json.contains("Rust"));
    }

    #[test]
    fn test_symbol_fixture_serialization() {
        let fixture = SymbolFixture {
            file: PathBuf::from("src/main.rs"),
            expected_symbols: 5,
            symbol_kinds: vec!["Function".to_string()],
        };
        let json = serde_json::to_string(&fixture).unwrap();
        assert!(json.contains("expected_symbols"));
    }
}
