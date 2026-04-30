# Transcript and Session Format

## Transcript Store

chatbot-cli stores session transcripts as JSONL files in the session directory.

### File Structure

```
~/.chatbot/sessions/
  ├── index.json          # Session index with metadata
  └── transcripts/
      ├── session-id-1.jsonl   # Individual session transcript
      ├── session-id-2.jsonl
      └── ...
```

### Transcript Index Entry

Each session is indexed with the following metadata:

```json
{
  "session_id": "abc123",
  "project": "my-project",
  "title": "Fix authentication bug",
  "timestamp": "2026-05-01T10:30:00Z",
  "model": "claude-sonnet-4",
  "message_count": 42,
  "tool_call_count": 15,
  "status": "active"
}
```

### Transcript Event Types

Transcripts are stored as JSONL with one event per line:

#### Message Event

```json
{
  "type": "message",
  "timestamp": "2026-05-01T10:30:00Z",
  "role": "user|assistant|system|tool",
  "content": "Hello, world!",
  "metadata": {}
}
```

#### Tool Use Event

```json
{
  "type": "tool_use",
  "timestamp": "2026-05-01T10:30:05Z",
  "tool": "ReadFile",
  "input": {"path": "src/main.rs"},
  "output": "file contents here",
  "duration_ms": 45
}
```

#### Checkpoint Event

```json
{
  "type": "checkpoint",
  "timestamp": "2026-05-01T10:30:10Z",
  "checkpoint_id": "ckpt-001",
  "description": "Before refactoring auth module",
  "files": [
    {
      "path": "src/auth.rs",
      "hash": "sha256:abc123...",
      "status": "modified"
    }
  ]
}
```

#### Approval Event

```json
{
  "type": "approval",
  "timestamp": "2026-05-01T10:30:15Z",
  "tool": "WriteFile",
  "args": {"path": "src/new.rs"},
  "decision": "approved|denied",
  "session_id": "abc123"
}
```

#### Usage Event

```json
{
  "type": "usage",
  "timestamp": "2026-05-01T10:31:00Z",
  "input_tokens": 1500,
  "output_tokens": 3200,
  "model": "claude-sonnet-4",
  "provider": "anthropic"
}
```

## Checkpoint Format

Checkpoints preserve file state for session restore.

### Checkpoint Entry

```json
{
  "checkpoint_id": "ckpt-001",
  "session_id": "abc123",
  "timestamp": "2026-05-01T10:30:10Z",
  "description": "Before refactoring auth module",
  "files": [
    {
      "path": "src/auth.rs",
      "original_path": "src/auth.rs",
      "hash": "sha256:abc123...",
      "content": "base64-encoded content...",
      "status": "modified"
    }
  ],
  "status": "active"
}
```

### File Status Types

| Status | Description |
|--------|-------------|
| `modified` | File existed and was changed |
| `deleted` | File existed but was deleted |
| `new` | File is new since checkpoint |
| `unchanged` | File exists but not changed |

## Session Index Fields

| Field | Type | Description |
|-------|------|-------------|
| session_id | string | Unique session identifier |
| project | string | Optional project name |
| title | string | Session title |
| timestamp | datetime | Session creation time |
| model | string | Model used |
| message_count | int | Number of messages |
| tool_call_count | int | Number of tool calls |
| status | string | active/completed/archived |

## Export Formats

chatbot-cli supports exporting sessions in multiple formats:

### JSONL Format

Raw transcript entries as JSON lines:

```jsonl
{"type":"message","role":"user","content":"Hello"}
{"type":"tool_use","tool":"ReadFile","input":{"path":"main.rs"}}
```

### Markdown Format

Human-readable transcript with numbered entries:

```markdown
# Session Transcript

- Entry 1: User said "Hello"
- Entry 2: Assistant used ReadFile tool
```

### Redacted Audit Bundle

Full export with secrets redacted for sharing:

```json
{
  "session_id": "abc123",
  "redacted": true,
  "entries": [
    {"type":"message","content":"API key is sk-[REDACTED]"}
  ]
}
```

### Machine-Readable Format

Compact JSON for tooling:

```json
{"session_id":"abc123","entries":[],"metadata":{}}
```

## Secret Redaction

All export formats (except JSONL when `redact=false`) automatically redact:

| Pattern | Replacement |
|---------|-------------|
| `sk-[a-zA-Z0-9]{20,}` | `sk-[REDACTED]` |
| `api_key=[^\s]+` | `api_key=[REDACTED]` |
| `Bearer [a-zA-Z0-9\-_.]+` | `Bearer [REDACTED]` |

## Corruption Recovery

chatbot-cli automatically recovers from corrupt transcript files:

- Corrupt lines are skipped during read operations
- Valid JSON events are recovered even when followed by invalid data
- Recovery buffer has a 100KB limit to prevent memory issues
- Corrupt sessions do not affect other valid sessions

## Storage Stats

chatbot-cli tracks storage usage across all data directories:

```rust
StorageStats {
    sessions_size: 1000,
    transcripts_size: 2000,
    checkpoints_size: 3000,
    tasks_size: 4000,
    logs_size: 5000,
}
```

Total storage: `stats.total()` returns sum of all sizes

## Credential Metadata

Credentials are stored as metadata references, never raw secrets:

```rust
CredentialMetadata {
    provider: "openai",
    reference_type: CredentialRefType::EnvironmentVariable,
    // or
    reference_type: CredentialRefType::Keychain,
}
```

## Cleanup and Pruning

CleanupManager handles old session and log pruning:

```rust
let manager = CleanupManager::new(base_dir);
let removed = manager.cleanup_old_sessions(30, dry_run=true);
let stats = manager.get_storage_stats();
```
