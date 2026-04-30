use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstructionFile {
    pub path: PathBuf,
    pub name: String,
    pub content: String,
    pub precedence: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectInstructions {
    pub files: Vec<InstructionFile>,
    pub combined_content: String,
}

pub struct InstructionLoader {
    search_paths: Vec<PathBuf>,
}

impl InstructionLoader {
    pub fn new(workspace_root: &Path) -> Self {
        Self {
            search_paths: vec![
                workspace_root.join(".chatbot"),
                workspace_root.join(".chatbot/instructions.md"),
                workspace_root.join("CLAUDE.md"),
                workspace_root.join(".gemini"),
                workspace_root.join(".gemini/GEMINI.md"),
                workspace_root.join(".qwen"),
                workspace_root.join("AGENTS.md"),
            ],
        }
    }

    pub fn load(&self) -> ProjectInstructions {
        let mut files = Vec::new();
        let mut contents = Vec::new();

        // Get workspace root from first search path
        let workspace_root = &self.search_paths[0].parent().unwrap_or(Path::new("."));

        // Load in precedence order (lower number = higher precedence)
        // Doc order: AGENTS.md (1), .chatbot/instructions.md (2), .gemini/GEMINI.md (3),
        // CLAUDE.md (4), .qwen (5)
        let instruction_files = [
            (1, "AGENTS.md"),
            (2, ".chatbot/instructions.md"),
            (3, ".gemini/GEMINI.md"),
            (4, "CLAUDE.md"),
            (5, ".qwen/GEMINI.md"),
        ];

        for (precedence, relative_path) in instruction_files.iter() {
            let full_path = workspace_root.join(relative_path);
            if full_path.exists() {
                if let Ok(content) = std::fs::read_to_string(&full_path) {
                    let name = full_path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| relative_path.to_string());

                    files.push(InstructionFile {
                        path: full_path,
                        name,
                        content: content.clone(),
                        precedence: *precedence,
                    });
                    contents.push(content);
                }
            }
        }

        // Sort by precedence (highest precedence first)
        files.sort_by(|a, b| a.precedence.cmp(&b.precedence));

        let combined_content = contents.join("\n\n---\n\n");

        ProjectInstructions {
            files,
            combined_content,
        }
    }

    pub fn get_precedence(&self) -> Vec<(&'static str, usize)> {
        // Order: AGENTS.md (1), .chatbot/instructions.md (2), .gemini/GEMINI.md (3),
        // CLAUDE.md (4), .qwen (5)
        vec![
            ("AGENTS.md", 1),
            (".chatbot/instructions.md", 2),
            (".gemini/GEMINI.md", 3),
            ("CLAUDE.md", 4),
            (".qwen", 5),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_instruction_loader_new() {
        let temp = TempDir::new().unwrap();
        let loader = InstructionLoader::new(temp.path());
        assert!(!loader.search_paths.is_empty());
    }

    #[test]
    fn test_load_no_files() {
        let temp = TempDir::new().unwrap();
        let loader = InstructionLoader::new(temp.path());
        let instructions = loader.load();
        assert!(instructions.files.is_empty());
    }

    #[test]
    fn test_load_claude_md() {
        let temp = TempDir::new().unwrap();
        fs::write(
            temp.path().join("CLAUDE.md"),
            "# Project Instructions\nDo thing",
        )
        .unwrap();

        let loader = InstructionLoader::new(temp.path());
        let instructions = loader.load();

        assert_eq!(instructions.files.len(), 1);
        assert_eq!(instructions.files[0].name, "CLAUDE.md");
    }

    #[test]
    fn test_combined_content() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("CLAUDE.md"), "Content A").unwrap();

        let loader = InstructionLoader::new(temp.path());
        let instructions = loader.load();

        assert!(instructions.combined_content.contains("Content A"));
    }

    #[test]
    fn test_precedence_order() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("CLAUDE.md"), "CLAUDE").unwrap();
        fs::write(temp.path().join("AGENTS.md"), "AGENTS").unwrap();

        let loader = InstructionLoader::new(temp.path());
        let instructions = loader.load();

        // Files should be sorted by precedence
        if instructions.files.len() >= 2 {
            assert!(instructions.files[0].precedence <= instructions.files[1].precedence);
        }
    }

    #[test]
    fn test_conflicting_instructions_precedence() {
        let temp = TempDir::new().unwrap();

        // Create all instruction files with conflicting content
        fs::write(temp.path().join("AGENTS.md"), "AGENTS_MD_CONTENT").unwrap();
        fs::create_dir(temp.path().join(".chatbot")).unwrap();
        fs::write(
            temp.path().join(".chatbot/instructions.md"),
            "CHATBOT_INSTRUCTIONS",
        )
        .unwrap();
        fs::create_dir(temp.path().join(".gemini")).unwrap();
        fs::write(temp.path().join(".gemini/GEMINI.md"), "GEMINI_CONTENT").unwrap();
        fs::write(temp.path().join("CLAUDE.md"), "CLAUDE_MD_CONTENT").unwrap();
        fs::create_dir(temp.path().join(".qwen")).unwrap();
        fs::write(temp.path().join(".qwen/GEMINI.md"), "QWEN_CONTENT").unwrap();

        let loader = InstructionLoader::new(temp.path());
        let instructions = loader.load();

        // AGENTS.md should be loaded first (highest precedence)
        assert!(instructions
            .combined_content
            .starts_with("AGENTS_MD_CONTENT"));
        // CLAUDE.md should be near the end (lower precedence)
        assert!(instructions.combined_content.contains("CLAUDE_MD_CONTENT"));
    }

    #[test]
    fn test_precedence_values_match() {
        let temp = TempDir::new().unwrap();
        let loader = InstructionLoader::new(temp.path());
        let precedence = loader.get_precedence();

        // Check that get_precedence returns the same order as the load function
        assert_eq!(precedence.len(), 5);
        assert_eq!(precedence[0].0, "AGENTS.md");
        assert_eq!(precedence[0].1, 1);
        assert_eq!(precedence[1].0, ".chatbot/instructions.md");
        assert_eq!(precedence[1].1, 2);
        assert_eq!(precedence[2].0, ".gemini/GEMINI.md");
        assert_eq!(precedence[2].1, 3);
        assert_eq!(precedence[3].0, "CLAUDE.md");
        assert_eq!(precedence[3].1, 4);
        assert_eq!(precedence[4].0, ".qwen");
        assert_eq!(precedence[4].1, 5);
    }

    #[test]
    fn test_instruction_file_serialization() {
        let file = InstructionFile {
            path: PathBuf::from("/test/CLAUDE.md"),
            name: "CLAUDE.md".to_string(),
            content: "test content".to_string(),
            precedence: 1,
        };
        let json = serde_json::to_string(&file).unwrap();
        assert!(json.contains("CLAUDE.md"));
    }
}
