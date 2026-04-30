# Built-in Tools Reference

This document describes the built-in tools available in chatbot-cli.

## ListDir

Lists directory contents with workspace boundary enforcement and ignore rules.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `path` | `String` | (required) | Directory path to list |
| `max_depth` | `Option<usize>` | `Some(10)` | Maximum recursion depth |
| `include_metadata` | `bool` | `false` | Include file size and modification time |
| `max_entries` | `Option<usize>` | `Some(10000)` | Maximum entries to return |
| `follow_symlinks` | `bool` | `false` | Whether to follow symbolic links |

### Return Value

Returns a vector of `FileEntry` objects:

```rust
pub struct FileEntry {
    pub path: String,           // Full path as string
    pub is_dir: bool,            // Is a directory
    pub is_symlink: bool,        // Is a symbolic link
    pub size: u64,               // File size in bytes
    pub modified: Option<u64>,    // Modification time as Unix timestamp
}
```

### SymlinkPolicy

Controls how symbolic links are handled:

| Variant | Behavior |
|---------|----------|
| `Deny` | Skip symbolic links entirely |
| `Allow` | Include symlink entries but don't follow |
| `Follow` | Include symlink entries and follow target metadata |

### Configuration

The tool can be configured with a `WorkspaceInfo` to enforce workspace boundaries:

```rust
use chatbot_tools::{ListDirTool, ListDirOptions, SymlinkPolicy, WorkspaceInfo};

let workspace_info = WorkspaceInfo::new(PathBuf::from("/project"));
let tool = ListDirTool::new()
    .with_workspace(&workspace_info)
    .with_max_depth(10)
    .with_max_entries(10000)
    .with_symlink_policy(SymlinkPolicy::Deny);
```

### Behavior

- Hidden files (starting with `.`) are always skipped
- Files matching `.gitignore` or `.chatbotignore` patterns are excluded
- Binary files detected by extension are excluded
- Directory entries decrement the remaining count
- Recursion stops when `max_depth` is reached or `max_entries` is exhausted

### Errors

| Error | Description |
|-------|-------------|
| `Error::PathNotFound` | The specified path does not exist |
| `Error::NotADirectory` | The specified path is not a directory |
| `Error::OutsideWorkspace` | The path is outside the configured workspace |
| `Error::IoError` | Failed to read directory contents |

---

## ReadFile

Reads file contents with support for line ranges, encoding handling, and binary denial.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `path` | `String` | (required) | File path to read |
| `line_range` | `Option<String>` | `None` | Range like "10-20" or "10" |
| `offset` | `Option<usize>` | `None` | Byte offset to start reading |

### Binary Handling

Binary files (detected by extension or content) are rejected by default. The tool returns `Error::BinaryFile` for binary files.

### Large File Policy

Files exceeding the configured maximum size return `Error::FileTooLarge`.

---

## Glob

Matches files using glob patterns with workspace enforcement.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `pattern` | `String` | (required) | Glob pattern (e.g., `**/*.rs`) |
| `path` | `String` | (required) | Root directory for search |
| `max_results` | `Option<usize>` | `Some(1000)` | Maximum results to return |

### Behavior

- Patterns are matched using gitignore-style glob semantics
- Double wildcards (`**`) match across directory boundaries
- Results respect workspace boundaries and ignore rules
- Deterministic ordering (alphabetical by path)

---

## Grep

Searches file contents using regex or literal patterns.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `pattern` | `String` | (required) | Regex or literal pattern |
| `path` | `String` | (required) | Directory to search |
| `literal` | `bool` | `false` | Treat pattern as literal string |
| `case_insensitive` | `bool` | `false` | Case-insensitive matching |
| `context` | `Option<usize>` | `None` | Lines of context before/after |
| `path_filter` | `Option<String>` | `None` | Only match files matching glob |

### Binary Exclusion

Binary files are automatically excluded from grep results.

---

## WriteFile

Creates or overwrites files with checkpoint support.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `path` | `String` | (required) | File path to write |
| `content` | `String` | (required) | File content |
| `create_dirs` | `bool` | `true` | Create parent directories when missing |
| `atomic` | `bool` | `true` | Write through a temp file and rename into place |
| `normalize_newlines` | `bool` | `true` | Normalize incoming line endings before writing |

### Behavior

- Creates parent directories if they don't exist
- Writes atomically using temp file + rename
- Normalizes line endings to platform default
- Creates checkpoint before mutation (can be disabled)

### Errors

| Error | Description |
|-------|-------------|
| `Error::OutsideWorkspace` | Path is outside workspace boundaries |
| `Error::PermissionDenied` | No write permission |

---

## StrReplace

Performs string replacement with exact match validation.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `path` | `String` | (required) | File path |
| `old_text` | `String` | (required) | Text to find |
| `new_text` | `String` | (required) | Replacement text |
| `strict` | `bool` | `true` | Require unique match |
| `exact_occurrence` | `Option<usize>` | `None` | Replace only the specified 1-based occurrence |

### Behavior

- Validates that `old_text` exists exactly in file
- With `strict=true`, fails if multiple matches exist
- Handles line ending normalization
- Accepts legacy provider payloads that still send `old_string` / `new_string`

---

## Shell

Executes shell commands with sandbox and timeout support.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `command` | `String` | (required) | Command to execute |
| `cwd` | `Option<String>` | `None` | Working directory |
| `timeout_secs` | `Option<u64>` | `None` | Execution timeout |
| `environment` | `Option<HashMap>` | `None` | Environment variables |

### Safety

- Commands are filtered against risky patterns
- Destructive commands may require approval
- Environment is filtered to remove sensitive variables
- Output streaming with cancellation support

---

## GitStatus

Returns Git repository status information.

### Return Value

```rust
pub struct GitStatusResult {
    pub branch: String,           // Current branch name
    pub head: String,             // HEAD commit hash
    pub staged: Vec<GitFileStatus>,
    pub unstaged: Vec<GitFileStatus>,
    pub untracked: Vec<GitFileStatus>,
    pub ahead: usize,             // Commits ahead of upstream
    pub behind: usize,            // Commits behind upstream
    pub clean: bool,              // No changes
}
```

### GitFileStatus

```rust
pub struct GitFileStatus {
    pub path: String,
    pub status: String,  // "modified", "added", "deleted", "renamed", "copied", "untracked"
}
```

---

## GitDiff

Returns diff output for files or commit ranges.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `path` | `Option<String>` | `None` | Specific file path |
| `staged` | `bool` | `false` | Show staged changes |
| `base_ref` | `Option<String>` | `None` | Base commit reference |
| `commit_range` | `Option<String>` | `None` | Range like "abc..def" |

### Return Value

```rust
pub struct GitDiffResult {
    pub files: Vec<GitDiffFile>,
}

pub struct GitDiffFile {
    pub path: String,
    pub hunks: Vec<GitDiffHunk>,
    pub binary: bool,
    pub renamed: Option<String>,
}

pub struct GitDiffHunk {
    pub header: String,
    pub lines: Vec<GitDiffLine>,
}

pub struct GitDiffLine {
    pub line_type: String,  // "context", "add", "delete"
    pub content: String,
    pub old_line_no: Option<usize>,
    pub new_line_no: Option<usize>,
}
```

---

## RunTests

Detects and runs tests based on project ecosystem.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `path` | `Option<String>` | `None` | Specific test path |
| `ecosystem` | `Option<String>` | `None` | Override auto-detection |
| `extra_args` | `Option<Vec<String>>` | `None` | Additional test args |

### Supported Ecosystems

| Ecosystem | Test Command |
|-----------|--------------|
| `rust` | `cargo test` |
| `node` | `npm test` or `pnpm test` |
| `python` | `pytest` |
| `go` | `go test` |
| `custom` | User-specified command |

### Return Value

```rust
pub struct RunTestsResult {
    pub passed: bool,
    pub total_tests: usize,
    pub passed_tests: usize,
    pub failed_tests: usize,
    pub output: String,
    pub duration_secs: f64,
}
```

---

## WebSearch

Returns web links and snippets. The default uses Bing's public RSS feed and
works without an API key.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `query` | `String` | (required) | Search query |
| `num_results` | `Option<u32>` | `Some(10)` | Maximum links to return, capped at 50 |
| `engine` | `Option<String>` | `bing` | `bing`, `duckduckgo` for instant answers, or `google` |

Google requires an existing Custom Search JSON API account, with
`CHATBOT_GOOGLE_SEARCH_API_KEY` and `CHATBOT_GOOGLE_SEARCH_ENGINE_ID` set.

### Network Policy

Web search is gated by network policy. If network access is denied, returns `Error::PermissionDenied`.

---

## WebFetch

Fetches content from URLs with domain policy enforcement.
The result includes the HTTP status. Only a 2xx response can set
`success: true`. Error responses can still include a body for diagnosis.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `url` | `String` | (required) | URL to fetch |
| `max_bytes` | `Option<usize>` | `Some(1024*1024)` | Max content size |

### Content Types

- HTML: Parsed and text extracted
- JSON: Returned as raw string
- Text: Returned as-is

### Domain Policy

Only allowed domains can be fetched. Localhost is allowed for preview features.

---

## ApplyPatch

Applies unified diffs to files with conflict detection and rollback support.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `patch` | `String` | (required) | Unified diff content |
| `base_path` | `Option<String>` | `None` | Base directory for paths |
| `dry_run` | `bool` | `false` | Validate without applying |

### Behavior

- Parses unified diff format
- Validates paths are within workspace
- Detects conflicts before applying
- Creates checkpoint before mutation
- Rollback on partial failure

### Return Value

```rust
pub struct ApplyPatchResult {
    pub applied: bool,
    pub files_changed: Vec<String>,
    pub conflicts: Vec<String>,
    pub dry_run: bool,
}
```

### Errors

| Error | Description |
|-------|-------------|
| `Error::Parse` | Invalid patch format |
| `Error::Conflict` | Patch cannot be applied cleanly |
| `Error::OutsideWorkspace` | Path outside workspace |

---

## GitApplyPatch

Applies patches using `git apply` with options for index and whitespace handling.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `patch` | `String` | (required) | Patch content |
| `index` | `bool` | `false` | Apply to index |
| `check` | `bool` | `false` | Check without applying |
| `whitespace` | `Option<String>` | `None` | Whitespace action |

### Behavior

- Pipes patch to `git apply`
- Respects workspace boundaries
- Records changed files

### Errors

| Error | Description |
|-------|-------------|
| `Error::OutsideWorkspace` | Patch would write outside workspace |
| `Error::IoError` | git apply failed |

---

## AskUserQuestion

Presents interactive questions to the user with configurable options.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `question` | `String` | `""` | Question text |
| `header` | `Option<String>` | `None` | Short header shown above the question |
| `options` | `Vec<QuestionOption>` | `[]` | Answer choices |
| `multi_select` | `bool` | `false` | Allow more than one option to be selected |
| `timeout_secs` | `Option<u64>` | `None` | Timeout for answer |

### QuestionOption

```rust
pub struct QuestionOption {
    pub label: String,         // Display label
    pub value: String,         // Value returned when chosen (defaults to the label)
    pub description: Option<String>,  // Help text
}
```

Each option is an object with a `label` and an optional `value` and
`description`:

```json
{"label": "Commit and push", "value": "commit", "description": "Commit the change and push it"}
```

A bare string is accepted as shorthand for `{"label": "<string>", "value": "<string>"}`,
so a payload written against the older string-only schema still deserializes.
The advertised JSON schema and the deserializer accept the same shapes, so a
schema-conforming call no longer fails before the tool runs.

### Behavior

- Requires a non-empty `question` and between 1 and 4 `options`; otherwise the
  call fails with a message naming the problem
- Returns the question with the selected values; presenting the options and
  collecting the answer is the front end's job
- In headless (non-interactive) mode, reports that questions cannot be asked

---

## ImageInput

Validates and prepares images for provider submission.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `path` | `String` | (required) | Image file path |
| `max_size` | `Option<usize>` | `Some(10*1024*1024)` | Max file size |

### Supported Formats

- PNG
- JPEG
- GIF
- WebP

### Errors

| Error | Description |
|-------|-------------|
| `Error::PathNotFound` | File doesn't exist |
| `Error::FileTooLarge` | Exceeds size limit |
| `Error::InvalidInput` | Unsupported format |

---

## OpenBrowserPreview

Opens URLs in the default browser for preview features.

### Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `url` | `String` | (required) | URL to open |
| `background` | `bool` | `false` | Open in background |

### Safety

Only these URL schemes are allowed:
- `http://localhost` and `http://127.0.0.1`
- `https://` for web URLs

### Errors

| Error | Description |
|-------|-------------|
| `Error::InvalidInput` | Invalid or disallowed URL scheme |
