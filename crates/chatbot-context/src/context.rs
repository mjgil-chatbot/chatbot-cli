use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::budget::{TokenAllocationRequest, TokenBudget, TokenBudgetAllocator, Tokenizer};
use crate::instructions::ProjectInstructions;
use crate::ranking::RankedContext;

/// Assembled context bundle ready for model input
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextBundle {
    pub system_prompt: String,
    pub project_instructions: String,
    pub ranked_files: Vec<FileContext>,
    pub tool_schemas: Vec<ToolSchema>,
    pub history_summary: String,
    pub skills_content: String,
    pub mcp_resources: String,
    pub total_tokens: usize,
    pub budget: TokenBudget,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileContext {
    pub path: PathBuf,
    pub content: String,
    pub tokens: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    pub input_schema: String,
}

/// Configuration for context bundle assembly
#[derive(Debug, Clone)]
pub struct ContextAssemblerConfig {
    pub max_tokens: usize,
    pub preserve_system_prompt_tokens: usize,
    pub preserve_tool_schema_tokens: usize,
    pub preserve_history_tokens: usize,
}

impl Default for ContextAssemblerConfig {
    fn default() -> Self {
        Self {
            max_tokens: 100_000,
            preserve_system_prompt_tokens: 2000,
            preserve_tool_schema_tokens: 1500,
            preserve_history_tokens: 3000,
        }
    }
}

pub struct ContextBundleAssembler {
    config: ContextAssemblerConfig,
    tokenizer: Box<dyn Tokenizer>,
    allocator: TokenBudgetAllocator,
}

impl ContextBundleAssembler {
    pub fn new(config: ContextAssemblerConfig) -> Self {
        Self {
            config,
            tokenizer: Box::new(crate::budget::SimpleTokenizer),
            allocator: TokenBudgetAllocator::new(),
        }
    }

    pub fn with_tokenizer<T: Tokenizer + 'static>(
        config: ContextAssemblerConfig,
        tokenizer: T,
    ) -> Self {
        Self {
            config,
            tokenizer: Box::new(tokenizer),
            allocator: TokenBudgetAllocator::new(),
        }
    }

    /// Assemble all context into a final bundle, respecting token budgets
    pub fn assemble(&self, request: &ContextAssemblyRequest) -> ContextBundle {
        let mut budget = self.allocator.allocate(&TokenAllocationRequest {
            system_prompt_len: self.tokenizer.token_count(&request.system_prompt),
            project_instructions_len: self
                .tokenizer
                .token_count(&request.project_instructions.combined_content),
            files_content: &request
                .files
                .iter()
                .map(|f| f.content.clone())
                .collect::<Vec<_>>(),
            search_results: &[],
            tool_results: &[],
        });

        let mut remaining = budget.remaining_tokens;

        // Build system prompt (preserve minimum)
        let system_tokens = remaining.min(self.config.preserve_system_prompt_tokens);
        let system_prompt = if self.tokenizer.token_count(&request.system_prompt) > system_tokens {
            self.truncate_text(&request.system_prompt, system_tokens)
        } else {
            request.system_prompt.clone()
        };
        remaining = remaining.saturating_sub(self.tokenizer.token_count(&system_prompt));

        // Build project instructions
        let instructions_tokens = remaining.min(
            budget.total_budget / 10, // Max 10% for instructions
        );
        let project_instructions = if self
            .tokenizer
            .token_count(&request.project_instructions.combined_content)
            > instructions_tokens
        {
            self.truncate_text(
                &request.project_instructions.combined_content,
                instructions_tokens,
            )
        } else {
            request.project_instructions.combined_content.clone()
        };
        remaining = remaining.saturating_sub(self.tokenizer.token_count(&project_instructions));

        // Build ranked files within remaining budget
        let (ranked_files, files_tokens) = self.assemble_files(&request.files, remaining);
        remaining = remaining.saturating_sub(files_tokens);

        // Build tool schemas (preserve minimum)
        let tool_schemas = if let Some(schemas) = &request.tool_schemas {
            let schema_tokens = self.config.preserve_tool_schema_tokens;
            self.assemble_tool_schemas(schemas, schema_tokens)
        } else {
            Vec::new()
        };
        let tool_tokens = tool_schemas
            .iter()
            .map(|s| self.tokenizer.token_count(&s.input_schema))
            .sum::<usize>();
        remaining = remaining.saturating_sub(tool_tokens);

        // Build history summary
        let history_summary = if let Some(history) = &request.history {
            self.summarize_history(history, self.config.preserve_history_tokens)
        } else {
            String::new()
        };
        let history_tokens = self.tokenizer.token_count(&history_summary);
        remaining = remaining.saturating_sub(history_tokens);

        // Build skills content
        let skills_content = if let Some(skills) = &request.skills {
            skills.join("\n\n")
        } else {
            String::new()
        };

        // MCP resources
        let mcp_resources = if let Some(mcp) = &request.mcp_resources {
            mcp.join("\n")
        } else {
            String::new()
        };

        let total_tokens = self.tokenizer.token_count(&system_prompt)
            + self.tokenizer.token_count(&project_instructions)
            + files_tokens
            + tool_tokens
            + history_tokens
            + self.tokenizer.token_count(&skills_content)
            + self.tokenizer.token_count(&mcp_resources);

        budget.files_tokens = files_tokens;
        budget.remaining_tokens = remaining;

        ContextBundle {
            system_prompt,
            project_instructions,
            ranked_files,
            tool_schemas,
            history_summary,
            skills_content,
            mcp_resources,
            total_tokens,
            budget,
        }
    }

    fn assemble_files(&self, files: &[FileInput], max_tokens: usize) -> (Vec<FileContext>, usize) {
        let mut result = Vec::new();
        let mut used_tokens = 0;

        for file in files {
            let file_tokens = self.tokenizer.token_count(&file.content);
            if used_tokens + file_tokens > max_tokens {
                // Try to add partial content
                let remaining = max_tokens.saturating_sub(used_tokens);
                if remaining > 100 {
                    // Only add if we have enough for meaningful content
                    let partial = self.truncate_text(&file.content, remaining);
                    let actual_tokens = self.tokenizer.token_count(&partial);
                    result.push(FileContext {
                        path: file.path.clone(),
                        content: partial,
                        tokens: actual_tokens,
                    });
                    used_tokens += actual_tokens;
                }
                break;
            }

            result.push(FileContext {
                path: file.path.clone(),
                content: file.content.clone(),
                tokens: file_tokens,
            });
            used_tokens += file_tokens;
        }

        (result, used_tokens)
    }

    fn assemble_tool_schemas(&self, schemas: &[ToolInput], max_tokens: usize) -> Vec<ToolSchema> {
        let mut result = Vec::new();
        let mut used_tokens = 0;

        for schema in schemas {
            let schema_tokens = self.tokenizer.token_count(&schema.input_schema)
                + self.tokenizer.token_count(&schema.description);
            if used_tokens + schema_tokens > max_tokens {
                break;
            }
            result.push(ToolSchema {
                name: schema.name.clone(),
                description: schema.description.clone(),
                input_schema: schema.input_schema.clone(),
            });
            used_tokens += schema_tokens;
        }

        result
    }

    fn summarize_history(&self, history: &[String], max_tokens: usize) -> String {
        let combined = history.join("\n");
        if self.tokenizer.token_count(&combined) <= max_tokens {
            combined
        } else {
            // Take most recent entries
            let mut result = Vec::new();
            let mut tokens = 0;

            for entry in history.iter().rev() {
                let entry_tokens = self.tokenizer.token_count(entry);
                if tokens + entry_tokens > max_tokens {
                    break;
                }
                result.push(entry.clone());
                tokens += entry_tokens;
            }

            result.reverse();
            result.join("\n")
        }
    }

    fn truncate_text(&self, text: &str, max_tokens: usize) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut token_count = 0;
        let mut last_space = 0;

        for (i, c) in chars.iter().enumerate() {
            if c.is_whitespace() {
                last_space = i;
            }

            // Rough token estimation: increment every ~3-4 chars
            token_count += 1;

            if token_count >= max_tokens {
                if last_space > 0 {
                    return chars[..last_space].iter().collect();
                }
                return chars[..i].iter().collect();
            }
        }

        text.to_string()
    }
}

/// Input for file context
#[derive(Debug, Clone)]
pub struct FileInput {
    pub path: PathBuf,
    pub content: String,
}

/// Input for tool schema
#[derive(Debug, Clone)]
pub struct ToolInput {
    pub name: String,
    pub description: String,
    pub input_schema: String,
}

/// Request for context assembly
#[derive(Debug, Clone)]
pub struct ContextAssemblyRequest<'a> {
    pub system_prompt: String,
    pub project_instructions: &'a ProjectInstructions,
    pub files: Vec<FileInput>,
    pub ranked_context: Option<&'a RankedContext>,
    pub tool_schemas: Option<Vec<ToolInput>>,
    pub history: Option<Vec<String>>,
    pub skills: Option<Vec<String>>,
    pub mcp_resources: Option<Vec<String>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_assembler_new() {
        let assembler = ContextBundleAssembler::new(ContextAssemblerConfig::default());
        assert!(assembler.config.max_tokens > 0);
    }

    #[test]
    fn test_assemble_empty() {
        let assembler = ContextBundleAssembler::new(ContextAssemblerConfig::default());
        let _temp = TempDir::new().unwrap();

        let request = ContextAssemblyRequest {
            system_prompt: "You are a helpful assistant".to_string(),
            project_instructions: &ProjectInstructions {
                files: vec![],
                combined_content: String::new(),
            },
            files: vec![],
            ranked_context: None,
            tool_schemas: None,
            history: None,
            skills: None,
            mcp_resources: None,
        };

        let bundle = assembler.assemble(&request);
        assert!(!bundle.system_prompt.is_empty());
        assert!(bundle.total_tokens > 0);
    }

    #[test]
    fn test_assemble_with_files() {
        let assembler = ContextBundleAssembler::new(ContextAssemblerConfig::default());

        let request = ContextAssemblyRequest {
            system_prompt: "You are a helpful assistant".to_string(),
            project_instructions: &ProjectInstructions {
                files: vec![],
                combined_content: "Project instructions".to_string(),
            },
            files: vec![FileInput {
                path: PathBuf::from("src/main.rs"),
                content: "fn main() { println!(\"hello\"); }".to_string(),
            }],
            ranked_context: None,
            tool_schemas: None,
            history: None,
            skills: None,
            mcp_resources: None,
        };

        let bundle = assembler.assemble(&request);
        assert_eq!(bundle.ranked_files.len(), 1);
        assert!(bundle.ranked_files[0].content.contains("main"));
    }

    #[test]
    fn test_truncate_text() {
        let assembler = ContextBundleAssembler::new(ContextAssemblerConfig::default());
        let long_text = "a".repeat(1000);
        let truncated = assembler.truncate_text(&long_text, 100);
        assert!(truncated.len() < long_text.len());
    }

    #[test]
    fn test_context_bundle_serialization() {
        let bundle = ContextBundle {
            system_prompt: "You are a helpful assistant".to_string(),
            project_instructions: "Project instructions".to_string(),
            ranked_files: vec![FileContext {
                path: PathBuf::from("test.rs"),
                content: "fn main() {}".to_string(),
                tokens: 10,
            }],
            tool_schemas: vec![],
            history_summary: "Previous conversation".to_string(),
            skills_content: "Skills here".to_string(),
            mcp_resources: "MCP resources".to_string(),
            total_tokens: 100,
            budget: TokenBudget::new(100_000),
        };

        let json = serde_json::to_string(&bundle).unwrap();
        assert!(json.contains("system_prompt"));
        assert!(json.contains("ranked_files"));
    }

    #[test]
    fn test_tokenizer_in_assembler() {
        use crate::budget::CodeTokenizer;

        let assembler = ContextBundleAssembler::with_tokenizer(
            ContextAssemblerConfig::default(),
            CodeTokenizer::new(),
        );

        let request = ContextAssemblyRequest {
            system_prompt: "You are a helpful assistant".to_string(),
            project_instructions: &ProjectInstructions {
                files: vec![],
                combined_content: String::new(),
            },
            files: vec![FileInput {
                path: PathBuf::from("src/main.rs"),
                content: "fn main() { println!(\"hello\"); }".to_string(),
            }],
            ranked_context: None,
            tool_schemas: None,
            history: None,
            skills: None,
            mcp_resources: None,
        };

        let bundle = assembler.assemble(&request);
        assert_eq!(bundle.ranked_files.len(), 1);
    }
}
