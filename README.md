# chatbot-cli

A vendor-neutral, Rust-first terminal coding agent with headless runs, provider routing, ACP, skills, and scriptable JSONL output.

## Features

- **Multi-provider routing**: OpenAI, Gemini, Anthropic, Qwen, Kimi/Moonshot, OpenRouter, Fireworks, and local models
- **Safety-first design**: Permission profiles, checkpointing, approvals, and sandboxing
- **Interfaces**: Headless runs, ACP over standard input and output, and an experimental terminal UI
- **Built-in tools**: File operations, shell execution, Git, MCP client, web search/fetch
- **Skills and subagents**: Reusable skills and specialized subagents for code review, testing, migration planning
- **Checkpoint/restore**: Automatic checkpoints before file mutations with full state restore

## Architecture

```
chatbot-cli/
  crates/
    chatbot-cli/          # argument parsing, subcommands
    chatbot-tui/         # terminal UI
    chatbot-core/        # agent loop, planner, executor
    chatbot-models/      # provider adapters + routing
    chatbot-tools/       # file, shell, web, git, patch, MCP tools
    chatbot-safety/      # sandbox, approvals, policies, secret redaction
    chatbot-context/     # repo map, ignore rules, token budgeting
    chatbot-state/       # sessions, transcripts, checkpoints
    chatbot-protocol/    # ACP, Wire JSON-RPC, SDK event schemas
    chatbot-web/         # web server bridge
```

## Installation

```bash
cargo install --path crates/chatbot-cli --locked
```

For an approved local release package, keep its `SHA256SUMS` beside the
archive and run `./scripts/install.sh PATH_TO_ARCHIVE`. It installs `chatbot`
and the `chatbot-cli` compatibility name. Set `INSTALL_DIR` to choose an
isolated destination.

Generate shell completions with `chatbot completions --shell bash` or use the
corresponding shell name. The [public configuration reference](docs/config/_index.md)
describes provider credentials and workspace options.

## Usage

```bash
# Interactive mode
chatbot chat

# One-shot command
chatbot "explain this repository"

# Headless/CI mode
chatbot run --output stream-json "review this diff"

# Plan workflow
chatbot plan "add OAuth login"

# Diagnostics
chatbot doctor
```

## Permission Profiles

| Profile          | Description                                              |
|------------------|----------------------------------------------------------|
| `read-only`      | Read-only file access, no shell or mutations             |
| `plan`           | Read-only plus plan file writes                          |
| `workspace-write`| Edit workspace files, approvals for risky actions       |
| `auto`           | Trusted actions inside sandbox, approvals for risky      |
| `full-access`    | Explicit dangerous mode, requires per-session opt-in      |

## License

[BSD Zero Clause License (0BSD)](LICENSE).

## Design & Architecture

- [Documentation index](docs/_index.md)
- [Feature support matrix](docs/feature-support.md)
- [Protocol reference](docs/reference/protocol.md)
