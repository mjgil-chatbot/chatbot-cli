# Command Reference

## Interactive Commands

### `chatbot` - Start Interactive Session (same as `chatbot chat`)

Starts the terminal UI for interactive coding assistance.
This is the default command when no subcommand is provided.

```bash
chatbot [options]
```

**Options:**
- `--profile <name>` - Use a specific configuration profile
- `--model <provider:model>` - Override the default model
- `--log-level <level>` - Set log level (trace, debug, info, warn, error)

### `chatbot chat` - Start Interactive Session

Explicitly start the terminal UI for interactive coding assistance.

```bash
chatbot chat [options]
```

**Options:**
- Same as `chatbot [options]`

### `chatbot init` - Initialize Project

Scans the repository and creates configuration suggestions.

```bash
chatbot init [options]
```

**Options:**
- `--force` - Overwrite existing configuration
- `--no-input` - Use defaults without prompting

## Headless Commands

### `chatbot run` - Run Headless Task

Execute a task without the interactive UI. `chatbot exec` is an alias for
`chatbot run`.

```bash
chatbot run [options] <text>
```

**Options:**
- `--output <format>` - Output format (stream-json, json, markdown)
- `--session-id <id>` - Use an explicit session ID
- `--resume` - Replay the stored transcript for `--session-id` and append the new turn
- `--last` - Resume the newest compatible session, preferring the current workspace
- `--skill <name>` - Activate a [skill](../skills/_index.md#headless-runs)
- `--skill-root <directory>` - Add a directory containing skill folders
- `--allow-workflow <name>` - Authorize the named project executable for this run under the `full-access` permission profile
- `--ci-policy <policy>` - CI approval policy (deny-by-default, allow-read-only, allow-workspace-write, fail-on-approval-needed)

**Exit Codes:**
- `0` - Success
- `1` - Model failure
- `2` - Tool failure or blocked workflow
- `3` - Approval needed (in CI mode)
- `4` - Policy denied
- `5` - Invalid configuration
- `6` - Timeout
- `7` - Session not found
- `8` - MCP error
- `9` - Doctor check failed

### `chatbot plan` - Generate Plan

Create an implementation plan without modifying code.

```bash
chatbot plan <prompt>
```

### `chatbot review` - Review Code

Review code changes with structured findings.

```bash
chatbot review [options]
```

**Options:**
- `--uncommitted` - Review unstaged changes
- `--base <branch>` - Review against a base branch
- `--commit <sha>` - Review a specific commit
- `--format <type>` - Output format (github-comment, sarif, json, markdown)

## Session Commands

### `chatbot resume` - Resume Session

Resume a previous session.

```bash
chatbot resume [options]
```

**Options:**
- `--last` - Resume the last session
- `<session-id>` - Resume a specific session by ID

### `chatbot checkpoint` - Manage Checkpoints

```bash
chatbot checkpoint list
chatbot checkpoint restore <id>
```

## Management Commands

### `chatbot doctor` - Run Diagnostics

Check system health and configuration.

```bash
chatbot doctor
```

**Checks:**
- Rust version
- Build metadata (binary path, build time)
- Config validity
- Provider credentials
- Provider connectivity (OpenAI, Anthropic, Gemini)
- Sandbox availability
- Git availability
- MCP server health
- State permissions and directory structure
- Docs version drift detection

### `chatbot version` - Show Version

```bash
chatbot version [--json]
```

### `chatbot skills` - Manage Skills

```bash
chatbot skills install <path> [--scope workspace|global]
chatbot skills list
chatbot skills disable <name>
chatbot skills enable <name>
chatbot skills remove <name>
```

### `chatbot agents` - Manage Subagents

```bash
chatbot agents list
chatbot agents run <name> <task>
```

### `chatbot mcp` - Manage MCP Servers

```bash
chatbot mcp add <name> [--transport stdio|sse] [-- command <args>]
chatbot mcp list
chatbot mcp remove <name>
chatbot mcp auth <name>
```

### `chatbot license` - Check License Policy

Check dependency license compliance.

```bash
chatbot license [--crate <name>] [--json]
chatbot license --crate tokio
```

**Options:**
- `--crate <name>` - Check a specific crate against policy
- `--json` - Output as JSON

**Exit Codes:**
- `0` - Allowed/Policy displayed
- `1` - Crate denied

### `chatbot version` - Show Version

```bash
chatbot version [--json]
```

Shows version, commit SHA, target triple, and features.

## Release

Binary releases are produced for the following platforms:

| Platform | Architecture | Extension |
|----------|--------------|-----------|
| Linux | x86_64 | .tar.gz |
| macOS | x86_64, ARM64 | .tar.gz |
| Windows | x86_64 | .zip |

Each release artifact is accompanied by a SHA256 checksum file.

### `chatbot permissions` - Manage Permissions

```bash
chatbot permissions show
chatbot permissions switch <profile>
```

## Web Commands

### `chatbot web` - Start Web UI

Launch the browser-based interface.

```bash
chatbot web [--port <port>] [--host <address>]
```

### `chatbot acp` - ACP Server Mode

Start ACP protocol server for external integrations.

### `chatbot wire` - Wire JSON-RPC Mode

Start Wire JSON-RPC protocol server.
