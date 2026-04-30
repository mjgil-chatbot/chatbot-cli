# chatbot-cli Documentation

Welcome to the chatbot-cli documentation.

## Support Status

This project is in active development. Not all features are fully implemented.

| Surface | Status | Notes |
|---|---|---|
| Interactive session | Supported | Core chat works with provider API connectivity |
| Headless `run` | Experimental | Requires AI provider API connectivity |
| Session persistence | Experimental | JSONL transcript store implemented; full session resume in progress |
| TUI | Experimental | Partial implementation |
| MCP | Experimental | CLI/config scaffolding exists; full lifecycle integration in progress |
| Web, ACP, Wire | Deferred | Placeholder CLI modes only |
| Skills archive install | Deferred | Data structures exist; archive extraction not implemented |
| Subagents | Experimental | Config exists; model-backed isolated execution not yet integrated |

## Quick Links

- [Getting Started](getting-started/_index.md) - Installation and first steps
- [Commands](commands/_index.md) - Full command reference
- [Configuration](config/_index.md) - Configuration guide
- [Providers](providers/_index.md) - AI provider setup
- [Safety](safety/_index.md) - Permission and security model
- [MCP](mcp/_index.md) - Model Context Protocol integration
- [Reference](reference/_index.md) - Technical reference documentation
- [CI/CD](ci/_index.md) - Continuous integration guide
- [Skills](skills/_index.md) - Built-in and custom skills
- [Subagents](subagents/_index.md) - Specialized agent configurations

## Overview

chatbot-cli is a vendor-neutral, Rust-first terminal coding agent with:

- Multi-provider routing (OpenAI, Anthropic, Gemini, and more)
- Built-in safety with approval workflows
- MCP integration for extensibility
- Interactive TUI and headless CI mode
- Skills and subagents for specialized tasks
- Session persistence and replay

## Installation

See [Getting Started](getting-started/_index.md#installation) for platform-specific instructions.

## Basic Usage

```bash
# Interactive session
chatbot

# Headless task
chatbot run "fix the failing tests"

# Review code
chatbot review --uncommitted
```

## Configuration

Create `~/.chatbot/config.toml`:

```toml
[providers]
default = "openai"

[providers.openai]
model = "gpt-5"
api_key_env = "OPENAI_API_KEY"
```