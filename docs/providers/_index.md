# Provider Configuration

## Supported Providers

chatbot-cli supports multiple AI providers with a unified interface.

## OpenAI

```toml
[providers.openai]
model = "gpt-5"              # or gpt-5-turbo, gpt-5-16k, gpt-4
api_key_env = "OPENAI_API_KEY"
base_url = "https://api.openai.com/v1"
timeout = "60s"

# Optional: Organization
organization = "org-xxx"
```

**Environment Variable:** `OPENAI_API_KEY`

## Anthropic

```toml
[providers.anthropic]
model = "claude-sonnet-4"      # or claude-3-opus, claude-3-haiku
api_key_env = "ANTHROPIC_API_KEY"
timeout = "60s"
```

**Environment Variable:** `ANTHROPIC_API_KEY`

When `max_tokens` is omitted on a request, `chatbot-models` defaults to `16384`
tokens for `MiniMax-*` models (so internal reasoning does not exhaust a 4096
budget before emitting visible text or tool calls) and `4096` for other
Anthropic-compatible models. For `MiniMax-*` requests, tool-result payloads are
bounded to `8192` bytes (`MINIMAX_TOOL_RESULT_BYTES`) at the wire boundary and
request status/usage counters are appended to `CHATBOT_MINIMAX_USAGE_FILE` when
set. Transient `408`, `500`, `502`, `503`, `504`, `529` and non-timeout
request errors are retried with bounded backoff. When a reply is cut off with
`max_tokens` or `length` after producing visible text, `chatbot-core`
continues up to twice within the iteration budget. An empty cutoff without
prior visible text or a tool call returns an explicit provider error.

## Google Gemini

```toml
[providers.gemini]
model = "gemini-2.5-pro"       # or gemini-2.5-flash, gemini-2.0
api_key_env = "GEMINI_API_KEY"
timeout = "60s"
```

**Environment Variable:** `GEMINI_API_KEY`

## OpenAI-Compatible Providers

### Generic OpenAI-Compatible

```toml
[providers.ollama]
model = "llama3"
api_key_env = ""              # Often not required for local
base_url = "http://localhost:11434/v1"
timeout = "120s"

[providers.custom]
model = "custom-model"
api_key_env = "CUSTOM_API_KEY"
base_url = "https://api.custom-provider.com/v1"
timeout = "60s"
```

## Qwen (DashScope)

```toml
[providers.qwen]
model = "qwen-turbo"
api_key_env = "DASHSCOPE_API_KEY"
base_url = "https://dashscope.aliyuncs.com/compatible-mode/v1"
```

**Environment Variable:** `DASHSCOPE_API_KEY`

## Kimi/Moonshot

```toml
[providers.kimi]
model = "moonshot-v1-8k"
api_key_env = "MOONSHOT_API_KEY"
base_url = "https://api.moonshot.cn/v1"
```

**Environment Variable:** `MOONSHOT_API_KEY`

## OpenRouter

```toml
[providers.openrouter]
model = "anthropic/claude-sonnet-4"
api_key_env = "OPENROUTER_API_KEY"
base_url = "https://openrouter.ai/api/v1"
timeout = "60s"

# Optional: App identification
[providers.openrouter.headers]
"HTTP-Referer" = "https://yourapp.com"
"X-Title" = "YourApp"
```

**Environment Variable:** `OPENROUTER_API_KEY`

### Free-model rate limiting

Requests to `:free` models (and `openrouter/free`) are gated client-side by
`chatbot-models/src/openrouter_rate_limit.rs`, following OpenRouter's limits docs:
20 requests/minute and 50 requests/UTC-day (1000 with >= ~$10 of purchased credits).

- Every attempt, including failed ones, is recorded in `~/.chatbot/openrouter_free_rate.json`
  (override with `CHATBOT_OPENROUTER_RATE_FILE`), because each prompt is a separate process.
- Before each free request the provider reads `GET /api/v1/key` →
  `data.free_model_daily_requests {used, limit}`, using the server count and caching `known_daily_limit`
  for temporary lookup failures (defaulting to 50/day when unknown).
- Per-minute limit hit (`20 RPM`): waits until the window clears, then dispatches.
- HTTP `429` (`free-models-per-min` or upstream congestion) and transient `5xx`/network errors:
  retried in-process with exponential backoff (or `Retry-After` / `X-RateLimit-Reset`, capped at 60s
  between attempts) with no retry limit, stopping only when `free-models-per-day` or `GET /api/v1/key`
  confirms daily quota is exhausted (or on non-retryable auth/4xx errors).
- Daily limit hit: fails immediately with the 00:00 UTC reset time (not retried by `chatbot-worker`).
- Paid models are never gated for daily quota, though transient `429`/`5xx` transport errors still retry.

## NVIDIA NIM

OpenAI-compatible requests to `https://integrate.api.nvidia.com/v1` are spaced
across CLI processes and models. Set `CHATBOT_NVIDIA_REQUESTS_PER_MINUTE` to
change the default of 40 or set it to `0` to disable spacing. The shared state
file defaults to `~/.rust-chatbot/.nvidia/rate-limit.json` and can be overridden
with `CHATBOT_NVIDIA_RATE_FILE`.

HTTP 429 responses set a shared cooldown using `Retry-After` or exponential
backoff. Set `CHATBOT_NVIDIA_MAX_RATE_LIMIT_RETRIES` to change the default of
three retries or set it to `0` to return the first 429. For a server cooldown
over two minutes, the CLI saves the cooldown and returns the 429 immediately.

## Fireworks AI

```toml
[providers.fireworks]
model = "accounts/fireworks/models/llama-v3-70b-instruct"
api_key_env = "FIREWORKS_API_KEY"
base_url = "https://api.fireworks.ai/v1"
```

**Environment Variable:** `FIREWORKS_API_KEY`

## Local Models (Ollama/llama.cpp)

```toml
[providers.local]
model = "llama3"
api_key_env = ""              # No API key needed
base_url = "http://localhost:11434/v1"
timeout = "300s"              # Local models may be slower
```

## Provider Features

| Provider | Streaming | Tool Calls | Reasoning | Large Context |
|----------|-----------|------------|-----------|---------------|
| OpenAI | ✓ | ✓ | ✓ | ✓ |
| Anthropic | ✓ | ✓ | ✓ | ✓ |
| Gemini | ✓ | ✓ | ✓ | ✓ |
| Qwen | ✓ | ✓ | - | ✓ |
| Kimi | ✓ | ✓ | - | ✓ |
| OpenRouter | ✓ | ✓ | ✓ | ✓ |
| Local | ✓ | - | - | - |

## Routing Configuration

```toml
[models]
# Convenient aliases
fast = "openai:gpt-5-turbo"
balanced = "anthropic:claude-sonnet-4"
coding = "openai:gpt-5"
large = "openai:gpt-5-32k"

[routing]
# Route tasks to appropriate models
small_edit = "fast"
repo_analysis = "balanced"
review = "coding"
planning = "balanced"
shell = "fast"

[routing.fallback]
# Chain when primary fails
primary = "openai:gpt-5"
secondary = "anthropic:claude-sonnet-4"
```
