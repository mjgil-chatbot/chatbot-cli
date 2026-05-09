//! Built-in tools crate for chatbot.
//!
//! Owns: built-in tools (file, shell, git, web), tool registry, argument schemas, permission checks.
//! Must NOT own: provider-specific tool execution.

pub mod apply_patch;
pub mod ask_user_question;
pub mod audit;
pub mod error;
pub mod git_apply_patch;
pub mod git_diff;
pub mod git_status;
pub mod glob;
pub mod grep;
pub mod image_input;
pub mod list_dir;
pub mod names;
pub mod open_browser_preview;
pub mod permissions;
pub mod read_file;
pub mod run_tests;
pub mod schemas;
pub mod shell;
pub mod str_replace;
pub mod web_fetch;
pub mod web_search;
pub mod write_file;

pub use apply_patch::{ApplyPatchOptions, ApplyPatchResult, ApplyPatchTool};
pub use ask_user_question::{
    AskUserQuestionOptions, AskUserQuestionResult, AskUserQuestionTool, QuestionOption,
};
pub use audit::{redact_sensitive_args, AuditEvent, AuditEventType, AuditLogger};
pub use error::{Error, Result};
pub use git_apply_patch::{GitApplyPatchOptions, GitApplyPatchResult, GitApplyPatchTool};
pub use git_diff::{
    GitDiffFile, GitDiffHunk, GitDiffLine, GitDiffOptions, GitDiffResult, GitDiffTool,
};
pub use git_status::{GitFileStatus, GitStatusOptions, GitStatusResult, GitStatusTool};
pub use glob::{GlobOptions, GlobResult, GlobTool};
pub use grep::{GrepMatch, GrepOptions, GrepResult, GrepTool};
pub use image_input::{ImageInputOptions, ImageInputResult, ImageInputTool};
pub use list_dir::{FileEntry, ListDirOptions, ListDirTool, SymlinkPolicy};
pub use names::{ToolNameMapping, ToolNames};
pub use open_browser_preview::{
    OpenBrowserPreviewOptions, OpenBrowserPreviewResult, OpenBrowserPreviewTool,
};
pub use permissions::{
    PathCheckResult, PermissionProfile, PermissionsChecker, ProtectedPaths, ShellSafetyHeuristics,
    ShellSafetyResult, WritableRootResolver,
};
pub use read_file::{ReadFileOptions, ReadFileResult, ReadFileTool};
pub use run_tests::{RunTestsOptions, RunTestsResult, RunTestsTool};
pub use schemas::{Schema, SchemaField, SchemaGenerator, ToolSchema};
pub use shell::{ShellOptions, ShellResult, ShellTool};
pub use str_replace::{StrReplaceOptions, StrReplaceResult, StrReplaceTool};
pub use web_fetch::{WebFetchOptions, WebFetchResult, WebFetchTool};
pub use web_search::{SearchResult, WebSearchOptions, WebSearchResult, WebSearchTool};
pub use write_file::{WriteFileOptions, WriteFileResult, WriteFileTool};

/// Built-in tool registry.
/// Provides stable IDs, schemas, and policy metadata for runtime and MCP exposure.
pub mod tool_registry {

    use serde::{Deserialize, Serialize};

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ToolMetadata {
        pub name: &'static str,
        pub description: &'static str,
        pub stable_id: &'static str,
        pub category: ToolCategory,
        pub policy_flags: PolicyFlags,
    }

    #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
    pub enum ToolCategory {
        FileRead,
        FileWrite,
        Search,
        Shell,
        Git,
        Network,
        System,
    }

    #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
    pub struct PolicyFlags {
        pub allows_write: bool,
        pub allows_network: bool,
        pub allows_shell: bool,
        pub requires_approval: bool,
    }

    /// Get metadata for all built-in tools.
    pub fn all_tool_metadata() -> Vec<ToolMetadata> {
        vec![
            ToolMetadata {
                name: "read_file",
                description: "Read file contents with line range and byte limit support",
                stable_id: "builtin.read_file",
                category: ToolCategory::FileRead,
                policy_flags: PolicyFlags {
                    allows_write: false,
                    allows_network: false,
                    allows_shell: false,
                    requires_approval: false,
                },
            },
            ToolMetadata {
                name: "write_file",
                description: "Write content to files with atomic write support",
                stable_id: "builtin.write_file",
                category: ToolCategory::FileWrite,
                policy_flags: PolicyFlags {
                    allows_write: true,
                    allows_network: false,
                    allows_shell: false,
                    requires_approval: true,
                },
            },
            ToolMetadata {
                name: "str_replace",
                description: "Edit file contents by replacing specific text occurrences",
                stable_id: "builtin.str_replace",
                category: ToolCategory::FileWrite,
                policy_flags: PolicyFlags {
                    allows_write: true,
                    allows_network: false,
                    allows_shell: false,
                    requires_approval: true,
                },
            },
            ToolMetadata {
                name: "shell",
                description: "Execute shell commands with timeout and cwd control",
                stable_id: "builtin.shell",
                category: ToolCategory::Shell,
                policy_flags: PolicyFlags {
                    allows_write: true,
                    allows_network: true,
                    allows_shell: true,
                    requires_approval: true,
                },
            },
            ToolMetadata {
                name: "grep",
                description: "Search for patterns in files with regex support",
                stable_id: "builtin.grep",
                category: ToolCategory::Search,
                policy_flags: PolicyFlags {
                    allows_write: false,
                    allows_network: false,
                    allows_shell: false,
                    requires_approval: false,
                },
            },
            ToolMetadata {
                name: "glob",
                description: "Find files matching glob patterns",
                stable_id: "builtin.glob",
                category: ToolCategory::Search,
                policy_flags: PolicyFlags {
                    allows_write: false,
                    allows_network: false,
                    allows_shell: false,
                    requires_approval: false,
                },
            },
            ToolMetadata {
                name: "list_dir",
                description: "List directory contents with filtering options",
                stable_id: "builtin.list_dir",
                category: ToolCategory::FileRead,
                policy_flags: PolicyFlags {
                    allows_write: false,
                    allows_network: false,
                    allows_shell: false,
                    requires_approval: false,
                },
            },
            ToolMetadata {
                name: "git_status",
                description: "Show git repository status",
                stable_id: "builtin.git_status",
                category: ToolCategory::Git,
                policy_flags: PolicyFlags {
                    allows_write: false,
                    allows_network: false,
                    allows_shell: false,
                    requires_approval: false,
                },
            },
            ToolMetadata {
                name: "git_diff",
                description: "Show changes between commits or working tree",
                stable_id: "builtin.git_diff",
                category: ToolCategory::Git,
                policy_flags: PolicyFlags {
                    allows_write: false,
                    allows_network: false,
                    allows_shell: false,
                    requires_approval: false,
                },
            },
            ToolMetadata {
                name: "apply_patch",
                description: "Apply patches to files with backup support",
                stable_id: "builtin.apply_patch",
                category: ToolCategory::FileWrite,
                policy_flags: PolicyFlags {
                    allows_write: true,
                    allows_network: false,
                    allows_shell: false,
                    requires_approval: true,
                },
            },
            ToolMetadata {
                name: "git_apply_patch",
                description: "Apply git-format patches",
                stable_id: "builtin.git_apply_patch",
                category: ToolCategory::Git,
                policy_flags: PolicyFlags {
                    allows_write: true,
                    allows_network: false,
                    allows_shell: false,
                    requires_approval: true,
                },
            },
            ToolMetadata {
                name: "web_search",
                description: "Search the web for information",
                stable_id: "builtin.web_search",
                category: ToolCategory::Network,
                policy_flags: PolicyFlags {
                    allows_write: false,
                    allows_network: true,
                    allows_shell: false,
                    requires_approval: true,
                },
            },
            ToolMetadata {
                name: "web_fetch",
                description: "Fetch content from URLs",
                stable_id: "builtin.web_fetch",
                category: ToolCategory::Network,
                policy_flags: PolicyFlags {
                    allows_write: false,
                    allows_network: true,
                    allows_shell: false,
                    requires_approval: true,
                },
            },
            ToolMetadata {
                name: "run_tests",
                description: "Run test suites for projects",
                stable_id: "builtin.run_tests",
                category: ToolCategory::Shell,
                policy_flags: PolicyFlags {
                    allows_write: false,
                    allows_network: false,
                    allows_shell: true,
                    requires_approval: false,
                },
            },
        ]
    }

    /// Get metadata for a specific tool by name.
    pub fn get_tool_metadata(name: &str) -> Option<ToolMetadata> {
        all_tool_metadata().into_iter().find(|t| t.name == name)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn test_all_tool_metadata_contains_all_builtins() {
            let metadata = all_tool_metadata();
            let names: Vec<_> = metadata.iter().map(|t| t.name).collect();
            assert!(names.contains(&"read_file"));
            assert!(names.contains(&"write_file"));
            assert!(names.contains(&"shell"));
            assert!(names.contains(&"grep"));
            assert!(names.contains(&"glob"));
        }

        #[test]
        fn test_get_tool_metadata_found() {
            let meta = get_tool_metadata("shell");
            assert!(meta.is_some());
            assert_eq!(meta.unwrap().name, "shell");
        }

        #[test]
        fn test_get_tool_metadata_not_found() {
            let meta = get_tool_metadata("nonexistent_tool");
            assert!(meta.is_none());
        }

        #[test]
        fn test_tool_categories() {
            let meta = get_tool_metadata("write_file").unwrap();
            assert_eq!(meta.category, ToolCategory::FileWrite);
            assert!(meta.policy_flags.allows_write);
        }

        #[test]
        fn test_shell_tool_requires_approval() {
            let meta = get_tool_metadata("shell").unwrap();
            assert!(meta.policy_flags.requires_approval);
        }
    }
}
