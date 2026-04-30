# Getting Started with chatbot-cli

A vendor-neutral, Rust-first terminal coding agent.

## Installation

### From Source

```bash
git clone https://github.com/mjgil-chatbot/chatbot-cli.git
cd chatbot-cli
cargo install --path crates/chatbot-cli --locked
```

### From a Local Archive

Keep the supplied `SHA256SUMS` alongside the archive. On macOS or Linux, run
`./scripts/install.sh PATH_TO_ARCHIVE` with Python 3.11 or later. The installer
verifies the archive and places both `chatbot` and `chatbot-cli` in
`~/.local/bin`. Set `INSTALL_DIR` to choose another destination.

## Quick Start

```bash
chatbot --help
chatbot --version
chatbot completions --shell bash
chatbot run --output stream-json "summarize this repository"
```

## Configuration

Create `.chatbot/config.toml` in the project. The user-level configuration can
also be placed in `$XDG_CONFIG_HOME/chatbot-cli/config.toml` when that environment
variable is set.

```toml
[model]
default = "openai:gpt-5.5"

[providers.openai]
type = "openai"
env_key = "OPENAI_API_KEY"
```

Or use environment variables:
```bash
export OPENAI_API_KEY=sk-...
export ANTHROPIC_API_KEY=sk-ant-...
```

## Next Steps

- [Configuration Reference](../config/_index.md)
- [Command Reference](../commands/_index.md)
- [Provider Setup](../providers/_index.md)
- [Safety and Permissions](../safety/_index.md)
