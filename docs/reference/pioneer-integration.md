# Pioneer Provider Integration

How the **Pioneer** provider is wired across the three repos
(`chatbot-cli`, `chatbot-adapter`, `chatbot-worker`) so that the worker
can run Pioneer sessions through a single, vendor-neutral CLI.

## Goal

Move the **source of truth for the Pioneer provider configuration**
(model list, base URL, API-key env var, default model) from the worker
into `chatbot-cli`, and run Pioneer by **spawning the `chatbot`
subprocess** from the worker. The worker no longer drives the
provider's HTTP or CLI directly; it delegates to the adapter, which
delegates to `chatbot run`.

## Why this design

1. **chatbot-cli is the catalog.** The worker's provider list and
   chatbot-cli's built-in provider list should not drift. Holding the
   model catalog, base URL, and auth env var in chatbot-cli means
   every consumer (interactive TUI, headless `run`, worker, future
   tools) gets the same answer.
2. **chatbot-adapter is the standard transport.** The worker already
   uses the adapter framework for Kimi, Codex, MiniMax, Claude,
   OpenCode, Hermes, Forge, Claw. Pioneer is a normal provider in that
   sense, and going through the same pipeline keeps one path for
   session resume, MCP filtering, exit-code handling, and rate-limit
   humanization.
3. **The worker is the orchestrator, not the executor.** The worker
   already had two execution paths (legacy direct-spawn in
   `worker_ext/background/executor.rs` and the modern adapter path in
   `chatbot_worker.rs`). Pioneer is being moved fully onto the
   adapter path so it benefits from the same plumbing the other
   providers do.

## Three-layer architecture

```
+----------------------------+
|        chat-session        |
|  (desktop UI, Rust egui)   |
+-------------+--------------+
              |
              v
+----------------------------+
|        worker              |
|  - select ModelProvider    |
|  - resolve session_ids map |
|  - call agent-adapter-cli  |
|  - never spawns CLI itself |
+-------------+--------------+
              |
              v   "agent-adapter-cli run --provider pioneer --api-key <k> ..."
+----------------------------+
|      chatbot-adapter       |
|  - PioneerFactory          |
|  - JsonlCommandTransport   |
|  - map_value() parses      |
|    chatbot stream-json     |
|  - spawns `chatbot` exe    |
+-------------+--------------+
              |
              v   "chatbot run --output stream-json --model pioneer:<id> ..."
+----------------------------+
|        chatbot-cli         |
|  - provider catalog holds  |
|    Pioneer entry           |
|  - own runtime root for    |
|    session data            |
|  - HTTP transport to       |
|    https://api.pioneer.ai  |
+----------------------------+
```

## Per-repo changes

### 1. chatbot-cli

`chatbot-cli` becomes the canonical home for the Pioneer config.

- **`crates/chatbot-provider-catalog/src/catalog.rs`** — add a
  `ProviderMetadata` entry for `id = "pioneer"`, family `OpenAI`,
  `base_url = "https://api.pioneer.ai/v1"`, four models
  (`gpt-4o`, `gpt-5.5`, `claude-opus-4-7`, `claude-sonnet-4-6`),
  `default_model = "gpt-4o"`, `AuthMethod::ApiKey`,
  `Capabilities::openai_default()`. Override `api_key_env()` so it
  returns `PIONEER_API_KEY` (the family-default `OPENAI_API_KEY`
  would be wrong).
- **`crates/chatbot-provider-catalog/src/handle_key.rs`** — register
  `provider_handle.pioneer` so the validator's family-consistency
  check passes.
- **`crates/chatbot-provider-catalog/src/alias.rs`** — register
  `pioneer` and `pio` as aliases.
- **`crates/chatbot-config/src/auth/evaluate.rs`** — the
  `_ => { ... format!("{}_API_KEY", provider.to_uppercase()) ... }`
  fallback already produces `PIONEER_API_KEY` for `provider = "pioneer"`,
  so no explicit case is required there.

Result: `chatbot run --model pioneer:gpt-4o "hello"` works
end-to-end from the CLI alone.

### 2. chatbot-adapter

`chatbot-adapter` learns how to spawn `chatbot` and translate its
`stream-json` output into canonical `AgentEvent`s.

- **`crates/agent-adapter-core/src/types.rs`** — `ProviderId::Custom("pioneer".to_string())`
  is already supported; no new enum variant needed.
- **`crates/agent-adapter-transports/src/jsonl_command.rs`** — add a
  new branch in `map_value()` for
  `ProviderId::Custom(name) if name == "pioneer"` that decodes
  chatbot-cli's `TranscriptEvent` JSON shape:
  - `type: "message"` → `AgentEvent::TextDelta` (assistant text)
    from `content` field.
  - `type: "model_request"` → `AgentEvent::Log` with model + counts.
  - `type: "tool_use"` → `AgentEvent::ToolStarted` from
    `tool_name` / `tool_call_id` / `arguments`.
  - `type: "tool_result"` → `AgentEvent::ToolFinished` from
    `tool_call_id` / `success` / `output`.
  - `type: "usage"` → `AgentEvent::Log` with token counts.
  - `type: "error"` → `AgentEvent::Error` from `error_type` and
    `message`. Set `recoverable` from the `recoverable` field.
  - `type: "final_result"` → `AgentEvent::RunFinished` with
    `summary`, `tool_count`, and `total_usage`.
  - `type: "session_start"` → capture `session_id` into
    `ExternalSessionRef` and emit it via the existing
    `extract_external_session` hook (so the worker can persist it
    into `session_ids["pioneer"]` for next-resume).
  - `type: "session_end"` → `AgentEvent::Log` with `reason`.
  - `type: "shell_command"` / `"approval_required"` /
    `"approval"` / `"checkpoint"` → `AgentEvent::Log` (debug-level
    for now; future work can promote them to dedicated events).
- **`crates/agent-adapter-providers/src/command.rs`** — add a
  `mod pioneer { pub fn build(...) }` that produces a `CommandSpec`:
  - `exe` = `chatbot` binary path (resolved from env var
    `RUST_CHATBOT_CHATBOT_CLI` or sibling-repo default
    `../chatbot-cli/target/release/chatbot`).
  - `args` = `["run", "--output", "stream-json"]` plus
    `--model pioneer:<id>` (provider id is prefixed onto the model id so
    chatbot-cli's `<provider>:<model>` resolver picks the right provider)
    and `--session-id` plus the
    `--resume` flag when `request.resume_session_id` is present.
  - `transport_kind` = `TransportKind::JsonlCommand`.
  - `mapper_id` = `"pioneer"` (reserved for future per-mapper
    routing; the current `with_mapper()` is a no-op so this is
    documentation only for now).
- **`crates/agent-adapter-providers/src/factories.rs`** — rewrite
  `PioneerFactory::default_config()` to use
  `ProviderKind::JsonlCommand` with the chatbot exe and args, and
  rewrite `PioneerFactory::build()` to return a new
  `PioneerAdapter` that uses `JsonlCommandTransport::new_with_env`
  (parallels `claude_adapter.rs:53`). Drop the
  `GenericHttpAdapter` for Pioneer.
- **`crates/agent-adapter-providers/src/pioneer_adapter.rs`** — new
  file, mirrors `claude_adapter.rs`/`kimi_adapter.rs` shape: holds
  a `ProviderConfig`, implements `AgentAdapter` with
  `ProviderId::Custom("pioneer".to_string())` and calls
  `JsonlCommandTransport::new_with_env(spec.exe, spec.args, spec.env)`.
- **`crates/agent-adapter-providers/src/registry.rs`** — the
  existing `Arc::new(PioneerFactory::new())` line is reused
  unchanged; it now points at the new factory implementation.

### 3. chatbot-worker

The worker stops using the Forge openrouter path for Pioneer and
delegates fully to the adapter.

- **`src/provider_bridge/openrouter.rs:21`** — remove
  `ModelProvider::Pioneer` from the API-key group. Pioneer resolves
  `PIONEER_API_KEY` itself via the unified path.
- **`src/provider_bridge/openrouter.rs:117-126`** — remove Pioneer
  from the `https://openrouter.ai/api/v1` base-URL hardcode group.
  Pioneer uses `https://api.pioneer.ai/v1` from its catalog entry.
- **`src/provider_bridge/openrouter.rs:128-134`** — remove the
  `forge_rust_chatbot_cli_path()` arm for Pioneer. Pioneer's CLI
  path is supplied by the adapter's `ProviderConfig.exe`, not by
  the worker's `OpenRouterCliConfig.cli`.
- **`src/provider_bridge/mcp_filter.rs:7-13`** — Pioneer no longer
  shares the Claude MCP profile. chatbot-cli reads MCP from its own
  config; the worker filters with an empty set for Pioneer.
- **`src/config/constants.rs`** — leave the
  `forge_rust_chatbot_cli_path()` family alone. The
  `chatbot` binary path is owned by the adapter (the worker's
  `uses_agent_adapter` path doesn't need to know the absolute path).
- **`src/data.rs`** — keep `pioneer_model_id: Option<String>`. Do
  NOT add a new `pioneer_session_id` field. Use the unified
  `session_ids: HashMap<String, String>` map with the key
  `"pioneer"`. The adapter reads it via `ProviderSession::session_ids`,
  which is already wired through `provider_bridge/config_builders.rs:801`.

## Runtime root

Pioneer session data lives in **chatbot-cli's own runtime root**,
not the worker's `.rust-chatbot/`. The worker never touches this
directory; chatbot-cli owns its own session store and config dir.
This is the same convention used by the other providers the worker
talks to (Kimi, Codex, etc.) — each provider CLI owns its own state.

## What stays in the worker

The worker still owns:

- The `pioneer_model_id` field on `ChatSession` (which model the
  user picked for this session, drawn from the four in
  `src/pioneer.rs:16-33`).
- The display name, shm code, and provider-catalog metadata for
  `ModelProvider::Pioneer` (`src/provider_catalog.rs:383-401`).
- The `uses_agent_adapter` match arm for Pioneer in
  `src/provider_bridge/command.rs:60-66` (no change needed — it
  already routes Pioneer through the adapter).
- The `ProviderSession.session_ids["pioneer"]` entry that is set
  after the adapter returns its `ExternalSessionRef` and is read
  on the next turn to enable `--resume`.

## What does NOT change

- The desktop UI's provider selector — it already has a Pioneer
  option.
- The worker's `ModelProvider::Pioneer` enum variant, its
  `provider_catalog.rs` entry, or its `src/pioneer.rs` model list.
- The kimi rate-limit humanization work (commit `f0f3683`) — that
  is in the adapter transport's stderr/log aggregation, independent
  of which provider is being driven.
- `forge_rust_chatbot_cli_path()` and the four Forge openrouter
  providers (GeminiForge, GeminiCliForge, MiniMaxForge, OmniForge)
  — they are tracked separately in tasks t1-t4.

## Open items

- Decide whether to actually delete the unused `ProviderKind::Http`
  variant and `GenericHttpAdapter` once no provider references
  them. The HTTP adapter itself stays because it is used for
  test/dev scenarios.
- Decide whether the worker should expose the
  `PIONEER_API_KEY` env var name to the user in error messages.
  Right now the error path at
  `worker_ext/background/executor.rs:421-427` is hardcoded for
  OpenRouter-style env names and Pioneer never reaches that
  branch, so this is a follow-up.
