# Configuration Reference

## Configuration File Locations

Configuration is loaded from (in order of precedence):
1. `./.chatbot/config.toml` (project-level)
2. `~/.chatbot/config.toml` (user-level)
3. Environment variables

When `XDG_CONFIG_HOME` is set, the user-level file is read from
`$XDG_CONFIG_HOME/chatbot-cli/config.toml` on every platform (used by isolated
provider bridge homes).

## Global Configuration

```toml
# ~/.chatbot/config.toml

[app]
# Application settings
log_level = "info"           # trace, debug, info, warn, error
log_file = "~/.chatbot/logs"  # Log directory

[profiles]
default = "default"           # Default profile name

[workspace]
# Workspace discovery
ignored_files = [".git", "node_modules", "__pycache__"]
max_file_size = "1MB"
```

## Provider Configuration

```toml
[providers]
default = "openai"             # Default provider

[providers.openai]
model = "gpt-5"
api_key_env = "OPENAI_API_KEY"
base_url = "https://api.openai.com/v1"
timeout = "60s"

[providers.anthropic]
model = "claude-sonnet-4-20250514"
api_key_env = "ANTHROPIC_API_KEY"
timeout = "60s"

[providers.gemini]
model = "gemini-2.5-pro"
api_key_env = "GEMINI_API_KEY"
timeout = "60s"
```

## Model Routing

```toml
[models]
# Model aliases
fast = "openai:gpt-5-turbo"
deep = "openai:gpt-5"
coding = "anthropic:claude-sonnet-4"
large_context = "openai:gpt-5-32k"

# Task-based routing
[routing]
small_edit = "fast"
repo_analysis = "deep"
review = "coding"
planning = "deep"

# Fallback chain
[routing.fallback]
primary = "openai:gpt-5"
secondary = "anthropic:claude-sonnet-4"
tertiary = "openai:gpt-5-turbo"
```

## Permission Profiles

```toml
[permissions.minimal]
allowed_tools = ["ReadFile", "Glob", "Grep"]
require_approval_for = ["WriteFile", "Shell"]

[permissions.standard]
allowed_tools = ["ReadFile", "Glob", "Grep", "ListDir"]
require_approval_for = ["WriteFile", "Shell", "ApplyPatch"]

[permissions.relaxed]
allowed_tools = []  # All tools allowed
require_approval_for = ["Shell"]

[permissions.ci]
default_profile = "minimal"
auto_approve_unsafe = false
```

## Profile Configuration

Profiles are stored in `~/.chatbot/profiles/` or `.chatbot/profiles/`:

```toml
# ~/.chatbot/profiles/work.toml
[providers.default]
model = "anthropic:claude-sonnet-4"

[permissions]
default_profile = "standard"
```

## Environment Variables

| Variable | Description |
|----------|-------------|
| `OPENAI_API_KEY` | OpenAI API key |
| `ANTHROPIC_API_KEY` | Anthropic API key |
| `GEMINI_API_KEY` | Google Gemini API key |
| `CHATBOT_CONFIG` | Path to config file |
| `CHATBOT_PROFILE` | Default profile name |
| `CHATBOT_LOG_LEVEL` | Log level override |

## Full Example

```toml
[app]
log_level = "debug"
log_file = "~/.chatbot/logs/chatbot.log"

[profiles]
default = "work"

[providers]
default = "anthropic"

[providers.openai]
model = "gpt-5"
api_key_env = "OPENAI_API_KEY"

[providers.anthropic]
model = "claude-sonnet-4"
api_key_env = "ANTHROPIC_API_KEY"

[models]
fast = "openai:gpt-5-turbo"
deep = "anthropic:claude-sonnet-4"

[routing]
small_edit = "fast"
planning = "deep"

[permissions]
default_profile = "standard"
```