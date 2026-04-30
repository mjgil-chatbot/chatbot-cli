# Pioneer Migration — Implementation Task List (T-Rev2)

Numbered task list covering every step required to fully implement
`docs/reference/pioneer-integration.md`. Each task is **Incomplete**
until both its test gate and its documentation gate pass.

## Master task list

| # | Task | Status |
|---|------|--------|
| 1 | Add Pioneer `ProviderMetadata` to chatbot-cli catalog | Complete |
| 2 | Override `api_key_env()` for Pioneer in chatbot-cli catalog | Complete |
| 3 | Register Pioneer handle key in chatbot-cli | Complete |
| 4 | Register Pioneer aliases in chatbot-cli | Complete |
| 5 | Add Pioneer discovery in chatbot-cli auth evaluator | Complete (N/A) |
| 6 | Add `mod pioneer` command builder in chatbot-adapter | Complete |
| 7 | Wire `build_command()` to dispatch Pioneer to new builder | Complete |
| 8 | Define `ProviderConfig` defaults for the new Pioneer transport | Complete |
| 9 | Create `PioneerAdapter` struct in chatbot-adapter | Complete |
| 10 | Implement `AgentAdapter` for `PioneerAdapter` | Complete |
| 11 | Implement `JsonlCommandTransport::map_value` branch for Pioneer stream-json | Complete |
| 12 | Map `TranscriptEvent::SessionStart` to `ExternalSessionRef` for resume | Complete |
| 13 | Replace `PioneerFactory` HTTP build with subprocess build | Complete |
| 14 | Register `PioneerFactory` in the builtin registry (no change) | Complete |
| 15 | Resolve the `chatbot` binary path inside the adapter | Complete |
| 16 | Remove Pioneer from worker openrouter API-key group | Complete |
| 17 | Remove Pioneer from worker openrouter base-URL group | Complete |
| 18 | Remove Pioneer from worker openrouter CLI-path group | Complete |
| 19 | Remove Pioneer from worker MCP filter Claude profile | Complete |
| 20 | Verify Pioneer's `session_ids["pioneer"]` round-trips through `ProviderSession` | Complete |
| 21 | Verify Pioneer's `pioneer_model_id` continues to drive the adapter request | Complete |
| 22 | Write integration test: spawn `chatbot` from the adapter and parse stream-json | Complete |
| 23 | Write unit tests for every `TranscriptEvent` variant mapping | Complete |
| 24 | Write unit tests for `pioneer::build()` arg shape and env handling | Complete |
| 25 | Write unit tests for worker provider-catalog changes (no regressions) | Complete |
| 26 | Run full `cargo test` across chatbot-cli, chatbot-adapter, chatbot-worker | Complete |
| 27 | Update `t5.md` task report, mark t5 `Done` in `.kandown/kandown.json` | Complete |

## Task details (implementation, test, doc gates per task)

| # | Concrete Implementation Requirements | Test Required Before Complete | Documentation Required Before Complete |
|---|--------------------------------------|-------------------------------|----------------------------------------|
| 1 | Edit `chatbot-cli/crates/chatbot-provider-catalog/src/catalog.rs`. Add a new `ProviderMetadata` block inside the `default_providers()` vec, immediately after the `openrouter` entry: `id: "pioneer"`, `name: "Pioneer"`, `family: Family::OpenAI`, `base_url: "https://api.pioneer.ai/v1"`, `default_model: "gpt-4o"`, `models: vec!["gpt-4o", "gpt-5.5", "claude-opus-4-7", "claude-sonnet-4-6"]`, `auth_method: AuthMethod::ApiKey`, `capabilities: Capabilities::openai_default()`. | New unit test `test_pioneer_in_builtin_catalog` in `chatbot-cli/crates/chatbot-provider-catalog/src/catalog.rs` that calls `ProviderCatalog::new().get("pioneer")` and asserts all four fields (id, base_url, default_model, model count = 4) match the spec. | Update `docs/reference/pioneer-integration.md` "Per-repo changes → chatbot-cli → catalog.rs" bullet with the final insertion point and field values. |
| 2 | Same file. Update `ProviderMetadata::api_key_env(&self) -> Option<&str>` to short-circuit: if `self.id == "pioneer"` return `Some("PIONEER_API_KEY")` before the family match. Do NOT change the family match for the other providers. | Add unit test `test_pioneer_api_key_env` asserting `ProviderCatalog::new().get("pioneer").unwrap().api_key_env() == Some("PIONEER_API_KEY")`. | Update `docs/reference/pioneer-integration.md` step 1 to mention the override and the exact env var string. |
| 3 | Edit `chatbot-cli/crates/chatbot-provider-catalog/src/handle_key.rs` `default_handle_keys()`. Add `keys.insert("pioneer".to_string(), format!("{}pioneer", HANDLE_KEY_PREFIX));` under the `// OpenAI family` block, immediately after the `openrouter` insert. | The existing `test_check_family_consistency` and `test_all_builtin_providers_have_handle_keys` in `validation.rs` must now pass. Add an explicit `test_pioneer_handle_key` that asserts `HandleKeyMap::new().key_for("pioneer") == Some("provider_handle.pioneer")`. | No doc change — already covered by the "Per-repo changes → handle_key.rs" bullet. |
| 4 | Edit `chatbot-cli/crates/chatbot-provider-catalog/src/alias.rs` `default_aliases()`. Add two entries under `// OpenAI family aliases` immediately after the `openrouter`/`or` pair: `("pioneer", "pioneer")` and `("pio", "pioneer")`. | The existing alias tests in `alias.rs` must continue to pass. Add `test_pioneer_aliases` asserting `AliasParser::new().resolve("pioneer").provider_id == "pioneer"` and `resolve("pio").provider_id == "pioneer"`. | No doc change — already covered by the "alias.rs" bullet. |
| 5 | Edit `chatbot-cli/crates/chatbot-config/src/auth/evaluate.rs` `standard_api_key_env_vars(provider: &str)`. Confirm the existing `_ => { ... format!("{}_API_KEY", provider.to_uppercase()) ... }` arm already yields `["PIONEER_API_KEY", "CHATBOT_PIONEER_API_KEY"]` for `provider = "pioneer"`. The fallback was verified by manual trace. **Note:** the `auth` submodule of `chatbot-config` is currently dead code (not declared in `src/lib.rs`) and has 128 pre-existing compile errors. Wiring it into `lib.rs` would require fixing those errors first and is out of scope for the Pioneer migration. The test was left in `evaluate.rs` for when the auth module is revived. | The test file at `auth/evaluate.rs:228-251` was added but is not discoverable until the `auth` module is wired into `lib.rs`. **Status: N/A — gated on auth module revival.** | No doc change. |
| 6 | Edit `chatbot-adapter/crates/agent-adapter-providers/src/command.rs`. Append a new `mod pioneer { use super::*; pub fn build(...) -> Result<CommandSpec, BuildError> { ... } }` at the bottom of the file. It must: (a) read the chatbot exe from a new function `pioneer_chatbot_exe()` (see task 15); (b) start `args` as `vec!["run".to_string(), "--output".to_string(), "stream-json".to_string(), "--provider".to_string(), "pioneer".to_string()]`; (c) if `request.model` is `Some(m)`, push `--model` then `m`; (d) if `request.resume_session_id` is `Some(_)`, push `--session-id` then the id, then push `--resume`; (e) return a `CommandSpec` with `transport_kind: TransportKind::JsonlCommand`, `stdin_mode: StdinMode::None`, `mapper_id: "pioneer"`, and `env` containing `PIONEER_API_KEY` from `request.env` if present. | Add `tests::pioneer_build_minimal_args` that builds a `ChatRequest` with no model, no resume id, and asserts `spec.exe` is non-empty and `spec.args` starts with `["run", "--output", "stream-json", "--provider", "pioneer"]`. | Add a `///` doc comment to the new module describing the contract (binary path resolution, env var, resume flag). |
| 7 | Same file. In `build_command(provider, policy, config, request)`, change the `ProviderId::Custom(ref name) => custom::build(name, ...)` arm to dispatch to `pioneer::build(...)` when `name == "pioneer"`, and fall back to `custom::build(...)` for any other custom name. | Add `tests::build_command_dispatches_pioneer_to_pioneer_module` that constructs a `ProviderId::Custom("pioneer".to_string())` and a minimal `ChatRequest` and asserts the returned `CommandSpec` matches the `pioneer::build` shape (args start with `["run", "--output", "stream-json", ...]`). | No doc change — internal dispatch. |
| 8 | Edit `chatbot-adapter/crates/agent-adapter-providers/src/factories.rs`. Replace the `PioneerFactory::default_config()` body (currently `ProviderKind::Http` with empty `exe`/`args`) with `ProviderConfig { name: "pioneer", kind: ProviderKind::JsonlCommand, exe: <chatbot exe>, args: vec!["run", "--output", "stream-json", "--provider", "pioneer"], prompt_mode: PromptMode::Arg, mapper: "pioneer", unsafe_args: vec![], safe_args: vec![], env_allowlist: vec!["PIONEER_API_KEY".into()], cwd_behavior: CwdBehavior::UseProvided, schema_version: None }`. The `<chatbot exe>` value comes from a helper added in task 15. | Add `tests::pioneer_factory_default_config` asserting the rebuilt `ProviderConfig` has `kind == ProviderKind::JsonlCommand`, `exe` is non-empty, `args[0] == "run"`, and `env_allowlist` contains `"PIONEER_API_KEY"`. | No doc change — internal config. |
| 9 | New file `chatbot-adapter/crates/agent-adapter-providers/src/pioneer_adapter.rs`. Define `pub struct PioneerAdapter { config: ProviderConfig, capabilities: AdapterCapabilities }`. Implement `pub fn new(config: ProviderConfig) -> Self` that returns `Self { config, capabilities: AdapterCapabilities { tools: true, sessions: true, streaming: true, jsonl: true, ..Default::default() } }`. Add `pub(crate) mod pioneer_adapter;` to `lib.rs` of the providers crate. | The new module must `cargo check` and `cargo test -p agent-adapter-providers` must still pass; add a placeholder test `pioneer_adapter_new_sets_capabilities` that constructs one and asserts `capabilities.jsonl == true` and `capabilities.sessions == true`. | Add module-level `//!` doc explaining the role of the adapter and its dependency on `JsonlCommandTransport`. |
| 10 | Same file. Implement `#[async_trait] impl AgentAdapter for PioneerAdapter`: `id() -> ProviderId::Custom("pioneer".to_string())`, `capabilities() -> self.capabilities.clone()`, `healthcheck() -> crate::check_binary(ProviderId::Custom("pioneer"), &self.config.exe)`, `run(request) -> run_transport(request).await`, and a no-op `cancel`. Mirror the `ForgeAdapter` shape at `forge_adapter.rs:51-72`. The `run_transport` body must call `apply_prompt_policy`, then `build_command(ProviderId::Custom("pioneer".into()), request.approval_policy, &self.config, &request)`, then `JsonlCommandTransport::new_with_env(spec.exe, spec.args, spec.env).run_stream(request).await`. | Add `pioneer_adapter_run_uses_jsonl_transport` that mocks the transport and asserts the exe/args passed through. The mock can be a `TestTransport` struct that records the `JsonlCommandTransport` invocation; refactor only if it stays under 800 lines per CLAUDE.md. | No doc change beyond the module header from task 9. |
| 11 | Edit `chatbot-adapter/crates/agent-adapter-transports/src/jsonl_command.rs`. At the top of `JsonlCommandTransport::map_value(provider, value, final_text)`, after the existing `if matches!(provider, ProviderId::Codex)` branch, add `if matches!(provider, ProviderId::Custom(name) if name == "pioneer") { return Self::map_pioneer_stream_json(value, final_text); }`. Implement `fn map_pioneer_stream_json(value, final_text) -> Vec<AdapterResult<AgentEvent>>` that dispatches on `value.get("type").and_then(|v| v.as_str())` to one of the handlers specified in task 12. | Add `tests::pioneer_message_event_yields_text_delta`, `pioneer_tool_use_event_yields_tool_started`, `pioneer_tool_result_event_yields_tool_finished`, `pioneer_usage_event_yields_log`, `pioneer_error_event_yields_error`, `pioneer_final_result_event_yields_run_finished`, `pioneer_session_start_event_yields_external_session_ref`, `pioneer_session_end_event_yields_log`, `pioneer_unknown_type_yields_raw_provider_event`. | Add a `///` doc to `map_pioneer_stream_json` describing the supported event types and their mappings; reference `docs/reference/pioneer-integration.md` "Per-repo changes → jsonl_command.rs" for the canonical table. |
| 12 | Same function, individual match arms: `message` → `AgentEvent::TextDelta { role: Assistant, text: value.get("content").and_then(str).unwrap_or_default() }`, push to `final_text`; `model_request` → `AgentEvent::Log { level: Info, message: format!("model_request model={} count={}", m, n) }`; `tool_use` → `AgentEvent::ToolStarted { name, id, arguments }`; `tool_result` → `AgentEvent::ToolFinished { id, success, output }`; `usage` → `AgentEvent::Log { level: Info, message: token counts }`; `error` → `AgentEvent::Error { kind, message, recoverable }`; `final_result` → `AgentEvent::RunFinished { summary, tool_count, usage }`; `session_start` → push to `final_text` is N/A, return `vec![Ok(AgentEvent::SessionStarted { session_id: value.get("session_id").and_then(str).unwrap_or_default() })]` (or whatever existing event variant matches `ExternalSessionRef` capture — see task 12 wiring); `session_end` → `AgentEvent::Log { reason }`; `shell_command` / `approval_required` / `approval` / `checkpoint` → `AgentEvent::Log { level: Debug }`. | Each arm gets its own unit test in `jsonl_command/tests.rs`. Use small JSON fixtures inline in the test (no filesystem fixtures). | Update the doc comment from task 11 with one bullet per arm summarizing the mapping. |
| 13 | In `JsonlCommandTransport`, find the existing `extract_external_session(line, provider)` method (around line 449). Extend it: if the parsed `value.get("type") == Some("session_start")` and `provider` matches `ProviderId::Custom("pioneer")`, return `Some(ExternalSessionRef { provider: provider.clone(), id: value.get("session_id").and_then(str).unwrap_or_default() })`. The transport's run loop should pipe this into the stream as a `RunStarted` extension or via a new `AgentEvent::ExternalSession`. Confirm the existing `AgentEvent` variant or add a new one (this may require touching `agent-adapter-core`). | Add `pioneer_session_start_extracts_external_session` that calls `extract_external_session` on a fixture line and asserts the returned `ExternalSessionRef.id` matches the fixture. | Note in the doc comment: "The session_id returned here is persisted by the worker into `session_ids[\"pioneer\"]` for the next-turn `--resume`." |
| 14 | Edit `chatbot-adapter/crates/agent-adapter-providers/src/factories.rs`. Replace the body of `impl ProviderFactory for PioneerFactory { async fn build(&self, config) -> ... }` from `Box::new(GenericHttpAdapter::new(config, ProviderId::Custom("pioneer".to_string())))` to `Box::new(pioneer_adapter::PioneerAdapter::new(config))`. Update the `use` import at the top of `factories.rs` to pull in `crate::pioneer_adapter::PioneerAdapter`. Leave the rest of the `PioneerFactory` impl (id, docs_path, capabilities, supported_transports, policy_support, detect) unchanged except `default_config` (already updated in task 8) and `supported_transports` should now return `vec![TransportKind::JsonlCommand]` (it currently returns that — confirm). | `cargo test -p agent-adapter-providers` must pass. Add `pioneer_factory_build_returns_pioneer_adapter` that calls `PioneerFactory::new().build(default_config).await.unwrap()` and asserts the boxed adapter is a `PioneerAdapter` (downcast or trait check). | No doc change. |
| 15 | Edit `chatbot-adapter/crates/agent-adapter-providers/src/lib.rs` (or a new `pioneer_paths.rs` module). Add `pub fn pioneer_chatbot_exe() -> String` that: (a) checks `std::env::var_os("RUST_CHATBOT_CHATBOT_CLI")` and returns the value if non-empty; (b) otherwise computes the sibling path: `std::path::Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().join("chatbot-cli/target/release/chatbot")` — or whichever ancestor depth lands at the `chatbot/chatbot-cli/target/release/chatbot` artifact when run from `chatbot-adapter`. Document the ancestor walk with a comment. The function returns `String`. | Add `pioneer_chatbot_exe_resolves_to_chatbot_binary` that asserts (a) the env-var path works (set + unset the env var in a test guard), and (b) the default path ends with `target/release/chatbot`. | Add a `///` doc on the function explaining the env-var override and the sibling-repo default. |
| 16 | Edit `chatbot-worker/src/provider_bridge/openrouter.rs:10-26`. In `fn resolved_openrouter_api_key(...)`, remove the `ModelProvider::Pioneer` arm from the `GeminiForge | GeminiCliForge | MiniMaxForge | Pioneer` group. Replace it with `ModelProvider::Pioneer => provider_api_key(ModelProvider::Pioneer)` as a standalone arm — the existing behavior. Confirm `provider_api_key(ModelProvider::Pioneer)` already reads `PIONEER_API_KEY` from `provider_catalog.rs:394`. | Add `openrouter_api_key_pioneer_uses_pioneer_env` in `chatbot-worker/src/provider_bridge/tests/openrouter.rs` (or wherever the existing openrouter tests live) asserting the resolver returns the `PIONEER_API_KEY` env value, NOT the `OPENROUTER_API_KEY` env value. | Update `docs/reference/pioneer-integration.md` step "openrouter.rs:21" with the new arm shape. |
| 17 | Same file, `openrouter_cli_config` at line 117-126. Remove `ModelProvider::Pioneer` from the `OmniForge | GeminiForge | GeminiCliForge | MiniMaxForge => "https://openrouter.ai/api/v1".to_string()` group. Add a standalone arm `ModelProvider::Pioneer => "https://api.pioneer.ai/v1".to_string()`. | Add `openrouter_cli_config_pioneer_uses_pioneer_base_url` asserting the resolved `base_url` is `https://api.pioneer.ai/v1` and NOT `https://openrouter.ai/api/v1`. | Update the same doc bullet. |
| 18 | Same file, `openrouter_cli_config` at line 128-134. Remove `ModelProvider::Pioneer` from the `forge_rust_chatbot_cli_path()` group. Add a standalone arm `ModelProvider::Pioneer => config::pioneer_chatbot_cli_path()` (new function — see task 15's worker counterpart). Or, since Pioneer now goes through `uses_agent_adapter` and never reaches `openrouter_cli_config` from the adapter path, document the change as defensive: the standalone arm returns `String::new()` and the worker's `executor.rs:371-380` "Pioneer requires adapter-worker" branch continues to be the runtime gate. | Add `openrouter_cli_config_pioneer_cli_is_empty` (defensive). | Update the doc bullet. |
| 19 | Edit `chatbot-worker/src/provider_bridge/mcp_filter.rs:7-13`. In the match that assigns MCP profile names to providers, remove `ModelProvider::Pioneer` from the Claude profile list. Add `ModelProvider::Pioneer => String::new()` (empty MCP profile — chatbot-cli reads MCP from its own config, not the worker's mcp.json). Confirm the existing tests in `mcp_filter.rs` still pass. | Add `mcp_filter_pioneer_returns_empty_profile` asserting the returned profile name is empty for `ModelProvider::Pioneer`. | Update the doc bullet. |
| 20 | Edit `chatbot-worker/src/provider_bridge/config_builders.rs:787-810` (`to_provider_session`). Confirm the existing `session_ids: session.session_ids.clone()` line is the only field needed for Pioneer (no `pioneer_session_id` field). Read `chatbot-worker/src/data.rs:117-119` to confirm `session_ids: HashMap<String, String>` is `#[serde(default, skip_serializing_if = "HashMap::is_empty")]`. Add a doc comment to the `to_provider_session` block clarifying that the adapter side is responsible for writing the new session id back into `session_ids["pioneer"]` after a `RunStarted`/`ExternalSessionRef` event. | Add `to_provider_session_passes_session_ids_map` in `chatbot-worker/src/provider_bridge/tests/config_builders.rs` (or co-located) that builds a `ChatSession` with `session_ids: { "pioneer".into() => "abc-123".into() }` and asserts the returned `ProviderSession.session_ids` contains that exact entry. | No doc change. |
| 21 | Edit `chatbot-worker/src/pioneer.rs` and `chatbot-worker/src/provider_catalog.rs:383-401`. Confirm the catalog entry for Pioneer is unchanged (it already has `interactive_model: "gpt-4o"`, `background_model: "gpt-4o"`). Confirm `src/pioneer.rs::selected_model_id(session)` reads `session.pioneer_model_id` and falls back to `"gpt-4o"`. Add a comment near `selected_model_id` noting that the value returned here is what the adapter puts into the `--model` argv. | Add `pioneer_selected_model_id_falls_back_to_default` in `chatbot-worker/src/pioneer.rs` tests. | No doc change. |
| 22 | New file `chatbot-adapter/crates/agent-adapter-transports/src/jsonl_command/pioneer_integration.rs` (or extend `tests.rs`). The integration test must: (a) build a tiny in-process mock script that prints two `TranscriptEvent` JSON lines (`session_start`, `message`) plus a `final_result` line, then exits 0; (b) set `PIONEER_API_KEY=test` and the resolved `pioneer_chatbot_exe()` env override to point at the mock script; (c) construct a `PioneerAdapter`, build a `ChatRequest` with `provider = ProviderId::Custom("pioneer")`, `model = "gpt-4o"`, `resume_session_id = None`; (d) drain the resulting `EventStream` and assert it contains at least one `AgentEvent::TextDelta` and one `AgentEvent::RunFinished`. | The integration test itself is the gate. | Add a `//!` doc on the new test module explaining that this is the canary for the whole migration — if this fails, the catalog/transport/worker chain is broken. |
| 23 | In `chatbot-adapter/crates/agent-adapter-transports/src/jsonl_command.rs` or a sibling `tests/pioneer_events.rs`, add one unit test per `TranscriptEvent` variant listed in `chatbot-cli/crates/chatbot-core/src/transcript.rs:7-80`: `Message`, `ModelRequest`, `ToolUse`, `ToolResult`, `Approval`, `Usage`, `Checkpoint`, `Error`, `FinalResult`, `SessionStart`, `SessionEnd`, `ShellCommand`, `ApprovalRequired`. Each test feeds a hand-written `serde_json::Value` to `map_pioneer_stream_json` and asserts the correct `AgentEvent` variant + key fields. | The 13 tests together are the gate. | Update the doc comment in `map_pioneer_stream_json` with a one-line summary per arm. |
| 24 | In `chatbot-adapter/crates/agent-adapter-providers/src/command.rs` test module, add: (a) `pioneer_build_includes_model_when_present` — request with `model: Some("gpt-5.5")` produces args containing `--model gpt-5.5`; (b) `pioneer_build_includes_resume_when_session_id_present` — request with `resume_session_id: Some("xyz")` produces args containing `--session-id xyz --resume`; (c) `pioneer_build_omits_resume_when_session_id_absent`; (d) `pioneer_build_passes_pioneer_api_key_env` — request with `env: { PIONEER_API_KEY: "k" }` produces a `CommandSpec` with `env.get("PIONEER_API_KEY") == Some("k")`. | The four tests together are the gate. | No doc change. |
| 25 | In `chatbot-worker/src/provider_bridge/tests/` (or co-located with the touched modules), add: (a) `openrouter_api_key_pioneer_uses_pioneer_env` (task 16); (b) `openrouter_cli_config_pioneer_uses_pioneer_base_url` (task 17); (c) `openrouter_cli_config_pioneer_cli_is_empty` (task 18); (d) `mcp_filter_pioneer_returns_empty_profile` (task 19); (e) `to_provider_session_passes_session_ids_map` (task 20); (f) `pioneer_selected_model_id_falls_back_to_default` (task 21). | The six tests together are the gate. | No doc change. |
| 26 | From each repo root, run `cargo test --workspace` (chatbot-cli, chatbot-adapter) and `cargo test -p chatbot-worker --lib` (chatbot-worker). For each, capture the count of "test result: ok" lines and assert it is greater than the count from the pre-change baseline (95 catalog tests in chatbot-cli is the floor; baseline for chatbot-adapter and chatbot-worker is whatever the most recent passing run shows). Document the actual final counts in this task's report. | The cargo test runs themselves are the gate — no test file is required, but a failure means a previous task missed its gate. | No doc change. |
| 27 | Edit `chatbot-worker/.kandown/tasks/t5.md` to add a "## Report" section summarizing: files changed (list each), test counts before/after (from task 26), and any deviations from `docs/reference/pioneer-integration.md`. Edit `chatbot-worker/.kandown/kandown.json` to move the `t5` column from `Todo` to `Done` and set the frontmatter `status: Done` on the task file. | N/A (no test required for a task-tracking update). | The "## Report" section in `t5.md` IS the documentation gate. |

## Crate design summary (Rust)

The migration touches three crates across three repos, with a clear
ownership boundary at each.

### chatbot-cli (existing crate: `chatbot-provider-catalog`)

No new crate. Edits in place:

```
crates/chatbot-provider-catalog/
└── src/
    ├── catalog.rs        # +1 ProviderMetadata entry, +1 method override
    ├── handle_key.rs     # +1 insert in default_handle_keys()
    └── alias.rs          # +2 inserts in default_aliases()
```

Public surface unchanged. The catalog gains a `pioneer` provider
that the rest of chatbot-cli can already consume via
`ProviderCatalog::new().get("pioneer")`.

### chatbot-adapter (existing crate: `agent-adapter-providers`)

No new crate. Edits + one new file:

```
crates/agent-adapter-providers/
├── src/
│   ├── command.rs             # +1 mod pioneer::build(), dispatch in build_command()
│   ├── factories.rs           # rewritten PioneerFactory::default_config + build()
│   ├── pioneer_adapter.rs     # NEW — PioneerAdapter struct + AgentAdapter impl
│   └── lib.rs                 # +1 pub(crate) mod pioneer_adapter
└── tests/
    └── pioneer_integration.rs # NEW — full-stream integration test
```

`agent-adapter-core` is NOT modified. `ProviderId::Custom(String)`
already covers Pioneer. `AgentEvent` may need a one-line `pub` variant
for `SessionStarted`/`ExternalSessionRef` propagation if not already
present — if so, edit `crates/agent-adapter-core/src/types.rs` in a
follow-up commit. Do not add it speculatively.

`agent-adapter-transports` is edited in place to add the
`map_pioneer_stream_json` branch in `JsonlCommandTransport::map_value`
plus its `extract_external_session` extension. No new transport type.

### chatbot-worker (existing crate: `chatbot-worker`)

No new crate. Edits in place:

```
src/
├── provider_bridge/
│   ├── openrouter.rs          # -3 arms for Pioneer, +3 standalone arms
│   ├── mcp_filter.rs          # -1 arm, +1 empty arm
│   └── config_builders.rs     # +1 doc comment
├── provider_catalog.rs        # unchanged (confirm only)
├── pioneer.rs                 # +1 doc comment
└── data.rs                    # unchanged (uses session_ids map)
```

The worker does not gain a new module. The `config::chatbot_cli_path()`
helper mentioned in the previous design doc is **not needed** — the
worker never resolves the chatbot binary itself; the adapter does
that. Removing the requirement simplifies the change and keeps the
worker free of any new "where is chatbot-cli" config code.

### Dependency direction

```
chatbot-worker  ──uses──▶  chatbot-adapter  ──spawns──▶  chatbot-cli
   (orchestrator)              (transport)               (provider)
```

Each layer is the only thing that talks to the layer below. The
worker never imports `chatbot-cli`. The adapter never imports
`chatbot-worker`. The catalog lives in `chatbot-cli` and the
adapter reads it via the subprocess contract, not via a Rust API
boundary.
