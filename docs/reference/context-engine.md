# Context Engine Reference

This document provides developer documentation for the chatbot-context crate's context engine components.

## Modules Overview

The context engine consists of the following modules:

- [Workspace Discovery](#workspace-discovery) - Detects project roots and types
- [Ignore Rules](#ignore-rules) - File filtering with gitignore semantics
- [File Mentions](#file-mentions) - Parsing `@file`, `@dir`, `@glob`, `@symbol` references
- [Context Ranking](#context-ranking) - Deterministic file prioritization
- [Token Budget](#token-budget) - Token-aware budgeting and allocation
- [Symbols](#symbols) - Language-aware symbol extraction
- [Memory](#memory) - Approved fact storage
- [Cache](#cache) - Search result caching with invalidation
- [Context Bundle](#context-bundle) - Final model input assembly

---

## Workspace Discovery

Discovers workspace roots and detects project types.

```rust
use chatbot_context::{WorkspaceDiscovery, WorkspaceInfo, WorkspaceKind};

let info = WorkspaceDiscovery::discover(std::path::Path::new("/project"));
if let Some(root) = info.primary_root() {
    println!("Workspace: {:?}", root.path);
}
```

### Supported Workspace Kinds

| Kind | Detection |
|------|-----------|
| `Chatbot` | `.chatbot` directory present |
| `Monorepo` | `package.json` with workspaces or `Cargo.toml` with members |
| `GitRoot` | `.git` directory present |
| `SingleProject` | `Cargo.toml`, `package.json`, or `go.mod` without workspace markers |
| `NoProject` | No project markers found |

### Multi-Root Support

```rust
let mut info = WorkspaceInfo::new(PathBuf::from("/primary"));
info.add_root(PathBuf::from("/secondary"));
assert!(info.is_path_in_workspace(Path::new("/primary/src")));
assert!(info.is_path_in_workspace(Path::new("/secondary/src")));
```

---

## Ignore Rules

File filtering with real gitignore semantics.

```rust
use chatbot_context::IgnoreRules;

let mut rules = IgnoreRules::new();
rules.add_pattern("*.log");
rules.add_pattern("target/");
rules.add_pattern("!important.log"); // Negation

assert!(rules.is_ignored(Path::new("debug.log")));
assert!(!rules.is_ignored(Path::new("important.log")));
```

### Pattern Types

- `Simple("foo")` - Matches `foo` in any path component
- `Anchored("/root.txt")` - Matches only at root
- `Directory("dir/")` - Matches directories
- `DoubleWildcard("**/*.log")` - Recursive wildcard matching
- `Negation(Box::new(pattern))` - Un-ignores a previously ignored pattern

### Binary Detection

```rust
let rules = IgnoreRules::new();
assert!(rules.is_binary(Path::new("image.png")));
assert!(!rules.is_binary(Path::new("code.rs")));
```

---

## File Mentions

Parses `@file`, `@dir`, `@glob`, and `@symbol` references.

```rust
use chatbot_context::{MentionParser, FileMention};

let mentions = MentionParser::parse_mentions("Check @file:src/main.rs and @dir:tests");
assert_eq!(mentions.len(), 2);
assert_eq!(mentions[0].kind, MentionKind::File);
```

### Supported Formats

| Format | Example |
|--------|---------|
| `@file:path` | `@file:src/main.rs` |
| `@dir:path` | `@dir:tests` |
| `@glob:pattern` | `@glob:**/*.rs` |
| `@symbol:path#name` | `@symbol:src/main.rs#main` |
| Quoted paths | `@file:"path with spaces/file.rs"` |
| Line ranges | `src/main.rs:10-20` |

### Validation

```rust
let mention = FileMention {
    raw: "@file:src/main.rs".to_string(),
    kind: MentionKind::File,
    path: PathBuf::from("src/main.rs"),
    line_range: None,
    symbol: None,
    ambiguity_candidates: Vec::new(),
};

let result = MentionParser::validate_mention(&mention, &workspace_root, None);
assert!(result.is_ok());
```

---

## Context Ranking

Deterministic file prioritization based on multiple factors.

```rust
use chatbot_context::{SemanticRanker, RankReason};

let ranker = SemanticRanker::new().with_seed(42);
let files = vec![PathBuf::from("src/main.rs"), PathBuf::from("README.md")];
let mentions = vec!["main.rs".to_string()];

let result = ranker.rank_simple(files, &mentions, &[], &[]);
assert_eq!(result.items[0].reason, RankReason::ExplicitMention);
```

### Ranking Weights

| Reason | Weight |
|--------|--------|
| `ExplicitMention` | 10.0 |
| `UserSelectedRoot` | 5.0 |
| `RecentModification` | 3.0 |
| `ImportRelation` | 2.5 |
| `GitChange` | 2.0 |
| `DirectoryProximity` | 1.5 |
| `TypeMatch` | 1.0 |
| `ConfigFile` | 0.8 |
| `TestFile` | 0.6 |
| `Documentation` | 0.5 |

---

## Token Budget

Token-aware budgeting with provider-specific tokenizers.

```rust
use chatbot_context::{TokenBudget, TokenBudgetAllocator, ProviderModel};

let allocator = TokenBudgetAllocator::new()
    .with_default_budget(100_000);

let budget = allocator.allocate(&TokenAllocationRequest {
    system_prompt_len: 2000,
    project_instructions_len: 1000,
    files_content: &["fn main() {}".to_string()],
    search_results: &[],
    tool_results: &[],
});

assert!(!budget.is_exceeded());
```

### Provider Models

```rust
assert_eq!(ProviderModel::AnthropicClaude.tokens_per_1k(), 8.0);
assert_eq!(ProviderModel::AnthropicClaude.max_tokens(), 200_000);
```

### Tokenizers

```rust
use chatbot_context::{SimpleTokenizer, CodeTokenizer, TiktokenTokenizer};

let simple = SimpleTokenizer;
assert_eq!(simple.token_count("hello world"), 2);

let code = CodeTokenizer::new();
assert!(code.token_count("fn main() {}") > simple.token_count("fn main() {}"));
```

---

## Symbols

Language-aware symbol extraction.

```rust
use chatbot_context::{SymbolExtractor, SymbolKind};

let symbols = SymbolExtractor::extract_from_file(Path::new("src/main.rs"));
for symbol in symbols {
    println!("{:?} {}", symbol.kind, symbol.name);
}
```

### Supported Languages

- **Rust**: `fn`, `struct`, `enum`, `impl`, `trait`, `mod`, `use`
- **TypeScript/JavaScript**: `function`, `class`, `interface`, `const` with arrow
- **Python**: `def`, `class`, `import`, `from`
- **Go**: `func`, `type`, `import`
- **Java**: `class`, `interface`, `method`

---

## Memory

Approved fact storage with secret detection.

```rust
use chatbot_context::{MemoryStore, MemoryError};

let mut store = MemoryStore::new();
store.insert("project".to_string(), "my-app".to_string(), true);

// Save to disk
store.save_to_path(&PathBuf::from("/tmp/memory.json")).unwrap();

// Load from disk
let loaded = MemoryStore::load_from_path(&PathBuf::from("/tmp/memory.json")).unwrap();

// Export only approved entries
let json = loaded.export();
```

### Error Types

```rust
match store.try_insert("key".to_string(), "api_key=secret".to_string()) {
    Err(MemoryError::SecretRejected(_)) => println!("Secret detected!"),
    Err(MemoryError::RequiresApproval(_)) => println!("Needs approval"),
    _ => println!("Success"),
}
```

---

## Cache

Search result caching with smart invalidation.

```rust
use chatbot_context::{SearchCache, SearchCacheValue};

let mut cache = SearchCache::new(PathBuf::from("/tmp/cache"));
cache.insert("query".to_string(), value, 0);
cache.save().unwrap();
```

### Invalidation Triggers

- File mtime changes
- Git HEAD hash changes
- Ignore config file hash changes
- Budget config changes
- Corrupt cache recovery

---

## Context Bundle

Final model input assembly.

```rust
use chatbot_context::{ContextBundleAssembler, ContextAssemblyRequest};

let assembler = ContextBundleAssembler::new(ContextAssemblerConfig {
    max_tokens: 100_000,
    preserve_system_prompt_tokens: 2000,
    preserve_tool_schema_tokens: 1500,
    preserve_history_tokens: 3000,
});

let bundle = assembler.assemble(&request);
println!("Total tokens: {}", bundle.total_tokens);
```

---

## Dependency Graph

Import/dependency extraction for context ranking.

```rust
use chatbot_context::{DependencyGraph, DependencyExtractor};

let edges = DependencyExtractor::extract_from_file(
    &PathBuf::from("src/main.rs"),
    "use std::collections::HashMap;"
);
```

---

## ListDir Tool

File system directory listing with workspace boundary enforcement and ignore rules.

```rust
use chatbot_tools::{ListDirTool, ListDirOptions, SymlinkPolicy, WorkspaceInfo};

let workspace_info = WorkspaceInfo::new(PathBuf::from("/project"));
let tool = ListDirTool::new()
    .with_workspace(&workspace_info)
    .with_max_depth(10)
    .with_max_entries(10000)
    .with_symlink_policy(SymlinkPolicy::Deny);

let result = tool.list_dir(&ListDirOptions {
    path: "/project/src".to_string(),
    max_depth: Some(5),
    include_metadata: true,
    max_entries: Some(1000),
    follow_symlinks: false,
}).unwrap();
```

### Options

| Option | Type | Description |
|--------|------|-------------|
| `path` | `String` | Directory path to list |
| `max_depth` | `Option<usize>` | Maximum recursion depth |
| `include_metadata` | `bool` | Include file size and modification time |
| `max_entries` | `Option<usize>` | Maximum number of entries to return |
| `follow_symlinks` | `bool` | Whether to follow symbolic links |

### SymlinkPolicy

| Variant | Behavior |
|---------|----------|
| `Deny` | Skip symbolic links entirely |
| `Allow` | Include symlink entries but don't follow |
| `Follow` | Include symlink entries and follow target metadata |

### FileEntry

```rust
pub struct FileEntry {
    pub path: String,      // Full path as string
    pub is_dir: bool,      // Is a directory
    pub is_symlink: bool,  // Is a symbolic link
    pub size: u64,         // File size in bytes
    pub modified: Option<u64>, // Modification time as Unix timestamp
}
```

### Workspace Boundary Enforcement

When configured with a `WorkspaceInfo`, the tool validates that all listed paths fall within workspace roots. Attempts to list paths outside the workspace return `Error::OutsideWorkspace`.

### Ignore Rules

The tool respects `.gitignore` and `.chatbotignore` files loaded via the workspace configuration. Files matching ignore patterns are excluded from results.

---

---

## API Reference

See the [chatbot-context docs](https://docs.rs/chatbot-context) for full API documentation.
