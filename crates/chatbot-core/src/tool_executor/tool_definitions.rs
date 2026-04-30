use chatbot_provider_api::ToolDefinition;

/// Built-in tool definitions advertised to providers.
///
/// The advertised schemas must match the payload shapes the tool executor
/// deserializes, otherwise a schema-conforming call fails before the tool runs.
pub(crate) fn default_tool_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "ReadFile".to_string(),
            description: "Read the contents of a file from the filesystem".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "The path to the file to read"
                    },
                    "line_range": {
                        "type": "array",
                        "items": {"type": "integer", "minimum": 1},
                        "minItems": 2,
                        "maxItems": 2,
                        "description": "Optional inclusive, 1-based line range [start, end]"
                    }
                },
                "required": ["path"]
            }),
        },
        ToolDefinition {
            name: "WriteFile".to_string(),
            description: "Write content to a file, creating the file and any necessary directories"
                .to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Path to the file within the workspace. Prefer a workspace-relative path."
                    },
                    "content": {
                        "type": "string",
                        "description": "The content to write to the file"
                    },
                    "create_dirs": {
                        "type": "boolean",
                        "description": "Whether to create parent directories when missing",
                        "default": true
                    },
                    "atomic": {
                        "type": "boolean",
                        "description": "Whether to use temp-file plus rename for atomic writes",
                        "default": true
                    },
                    "normalize_newlines": {
                        "type": "boolean",
                        "description": "Whether to normalize line endings before writing",
                        "default": true
                    }
                },
                "required": ["path", "content"]
            }),
        },
        ToolDefinition {
            name: "StrReplace".to_string(),
            description: "Replace a specific string in a file".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "The path to the file to modify"
                    },
                    "old_text": {
                        "type": "string",
                        "description": "The exact string to replace"
                    },
                    "new_text": {
                        "type": "string",
                        "description": "The replacement string"
                    },
                    "strict": {
                        "type": "boolean",
                        "description": "When true, require a unique match before replacing",
                        "default": true
                    },
                    "exact_occurrence": {
                        "type": "integer",
                        "description": "Optional 1-based occurrence number to replace"
                    }
                },
                "required": ["path", "old_text", "new_text"]
            }),
        },
        ToolDefinition {
            name: "ListDir".to_string(),
            description: "List contents of a directory".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "The directory path to list"
                    },
                    "max_depth": {
                        "type": "integer",
                        "description": "Optional maximum traversal depth"
                    },
                    "include_metadata": {
                        "type": "boolean",
                        "description": "Whether to include file metadata"
                    },
                    "max_entries": {
                        "type": "integer",
                        "description": "Optional maximum number of entries"
                    },
                    "follow_symlinks": {
                        "type": "boolean",
                        "description": "Whether to follow symbolic links"
                    }
                },
                "required": ["path"]
            }),
        },
        ToolDefinition {
            name: "Glob".to_string(),
            description: "Find files matching a glob pattern".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "pattern": {
                        "type": "string",
                        "description": "The glob pattern to match"
                    }
                },
                "required": ["pattern"]
            }),
        },
        ToolDefinition {
            name: "Grep".to_string(),
            description: "Search for text in files".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "pattern": {
                        "type": "string",
                        "description": "The regex pattern to search for"
                    },
                    "path": {
                        "type": "string",
                        "description": "The path to search in"
                    }
                },
                "required": ["pattern", "path"]
            }),
        },
        ToolDefinition {
            name: "Shell".to_string(),
            description: "Execute a shell command. When verifying a test or build, preserve its exit status if you pipe the output.".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "command": {
                        "type": "string",
                        "description": "The shell command to execute"
                    },
                    "cwd": {
                        "type": "string",
                        "description": "Optional working directory"
                    },
                    "timeout_secs": {
                        "type": "integer",
                        "description": "Optional timeout in seconds"
                    }
                },
                "required": ["command"]
            }),
        },
        ToolDefinition {
            name: "GitStatus".to_string(),
            description: "Get the current Git status".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Optional repository path"
                    },
                    "include_stash": {
                        "type": "boolean",
                        "description": "Whether to include stash count"
                    }
                }
            }),
        },
        ToolDefinition {
            name: "GitDiff".to_string(),
            description: "Get the current Git diff".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Optional path to get diff for"
                    }
                }
            }),
        },
        ToolDefinition {
            name: "RunTests".to_string(),
            description: "Run tests in the project".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "command": {
                        "type": "string",
                        "description": "Optional test command to run"
                    }
                }
            }),
        },
        ToolDefinition {
            name: "WebSearch".to_string(),
            description: "Search the web for links and snippets. Open original sources to verify claims.".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "The search query"
                    },
                    "num_results": {
                        "type": "integer",
                        "minimum": 0,
                        "maximum": 50,
                        "description": "Maximum number of links to return. Defaults to 10."
                    }
                },
                "required": ["query"]
            }),
        },
        ToolDefinition {
            name: "WebFetch".to_string(),
            description: "Fetch content from a URL. Use the status code and success flag to distinguish HTTP errors from source content.".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "url": {
                        "type": "string",
                        "description": "The URL to fetch"
                    }
                },
                "required": ["url"]
            }),
        },
        ToolDefinition {
            name: "AskUserQuestion".to_string(),
            description: "Ask the user a question with multiple choice options".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "question": {
                        "type": "string",
                        "description": "The question to ask"
                    },
                    "header": {
                        "type": "string",
                        "description": "Optional short header shown above the question"
                    },
                    "options": {
                        "type": "array",
                        "description": "Answer choices. Each option is an object with a label, an optional value (defaults to the label) and an optional description. A bare string is accepted as shorthand for {label, value}.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "label": {
                                    "type": "string",
                                    "description": "Text shown to the user"
                                },
                                "value": {
                                    "type": "string",
                                    "description": "Value returned when the option is chosen (defaults to the label)"
                                },
                                "description": {
                                    "type": "string",
                                    "description": "Optional help text for the option"
                                }
                            },
                            "required": ["label"]
                        }
                    },
                    "multi_select": {
                        "type": "boolean",
                        "description": "Allow more than one option to be selected (defaults to false)"
                    },
                    "timeout_secs": {
                        "type": "integer",
                        "description": "Optional timeout in seconds for the answer"
                    }
                },
                "required": ["question"]
            }),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use chatbot_tools::AskUserQuestionOptions;

    /// The advertised `AskUserQuestion` properties must be exactly the ones the
    /// options struct accepts, and a payload built from the advertised schema
    /// must deserialize.
    #[test]
    fn test_ask_user_question_schema_properties_match_option_struct() {
        let definition = default_tool_definitions()
            .into_iter()
            .find(|definition| definition.name == "AskUserQuestion")
            .expect("AskUserQuestion definition must be advertised");

        let properties = definition.parameters["properties"]
            .as_object()
            .expect("properties must be an object")
            .clone();

        let mut advertised: Vec<&String> = properties.keys().collect();
        advertised.sort();
        assert_eq!(
            advertised,
            vec![
                "header",
                "multi_select",
                "options",
                "question",
                "timeout_secs"
            ]
        );

        let parsed: AskUserQuestionOptions = serde_json::from_value(serde_json::json!({
            "question": "Pick one",
            "header": "Action",
            "options": [{"label": "A", "value": "a", "description": "First"}],
            "multi_select": false,
            "timeout_secs": 60
        }))
        .expect("a payload built from the advertised schema must deserialize");
        assert_eq!(parsed.options.len(), 1);
        assert_eq!(parsed.options[0].value, "a");
    }
}
