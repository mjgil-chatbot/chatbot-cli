# Feature Support Matrix

This document serves as the single source of truth for feature support across all interfaces of chatbot-cli.

## Legend
- ✅ **Supported**: Fully implemented, tested, documented, and integrated
- 🔬 **Experimental**: Partially implemented but functional; may have gaps
- ⏳ **Deferred**: Intentionally postponed; design exists but implementation not started
- 🧩 **Placeholder**: Stub or skeleton exists but not functional
- ❌ **Missing**: Little to no implementation; design only

## Feature Support by Interface

| Feature | CLI | TUI | Headless | Providers | Tools | Safety | Sessions | MCP | Web | ACP | Wire | Skills | Subagents |
|---------|-----|-----|----------|-----------|-------|--------|----------|-----|-----|-----|------|--------|-----------|
| **Core Runtime & Request Model** | | | | | | | | | | | | | |
| Canonical run request model | 🧩 | 🧩 | 🧩 | | | | | | | | | | |
| Resolved model into provider calls | ❌ | ❌ | ❌ | | | | | | | | | | |
| Runtime event fanout | 🧩 | 🧩 | 🧩 | | | | | | | | | | |
| Stabilize JSONL event schema | 🔬 | 🔬 | 🔬 | | | | | | | | | | |
| Real headless execution | | | 🔬 | | | | | | | | | | |
| Interactive chat runtime | | 🔬 | | | | | | | | | | | |
| **Provider System** | | | | | | | | | | | | | |
| Provider-neutral adapter trait | | | | ✅ | | | | | | | | | |
| OpenAI-compatible providers | | | | ✅ | | | | | | | | | |
| Claude-compatible providers | | | | ✅ | | | | | | | | | |
| Gemini/Vertex providers | | | | 🧩 | | | | | | | | | |
| Codex/Fireworks/Nvidia providers | | | | 🧩 | | | | | | | | | |
| Azure provider parity | | | | 🧩 | | | | | | | | | |
| Bedrock provider parity | | | | 🧩 | | | | | | | | | |
| Accurate provider capability discovery | | | | 🔬 | | | | | | | | | |
| Provider catalog validation | | | | 🔬 | | | | | | | | | |
| **Configuration & State** | | | | | | | | | | | | | |
| Provider auth commands | 🧩 | | | | | | | | | | | | |
| Config schema versioning | 🧩 | | | | | | | | | | | | |
| Config precedence | 🔬 | | | | | | | | | | | | |
| App directory model | 🔬 | | | | | | | | | | | | |
| Legacy import | 🔬 | | | | | | | | | | | | |
| Transcript store | | | | | | | 🔬 | | | | | | |
| Session index | | | | | | | 🔬 | | | | | | |
| Session ID consistency | | | | | | | 🔬 | | | | | | |
| Resume flow | | | | | | | 🔬 | | | | | | |
| Checkpoint lifecycle | | | | | | | 🔬 | | | | | | |
| **Tools & Safety** | | | | | | | | | | | | | |
| Workspace boundary enforcement | | | | | | 🔬 | | | | | | | |
| Harden file tools | | | | | 🔬 | | | | | | | | |
| Harden shell tool | | | | | 🔬 | | | | | | | | |
| Git tools | | | | | 🔬 | | | | | | | | |
| Web tools with policy | | | | | 🔬 | | | | | | | | |
| Image input tool | | | | | 🧩 | | | | | | | | |
| Tool registry and scheduler | | | | | | | | 🔬 | 🔬 | | | | |
| Approval engine integration | | | | | | 🔬 | | | | | | | |
| Guardian pipeline | | | | | | 🔬 | | | | | | | |
| Audit trail | | | | | | 🧩 | | | | | | | |
| Secret scanning/redaction | | | | | | 🔬 | | | | | | | |
| **Context & Compaction** | | | | | | | | | | | | | |
| Context engine | | | | | | | 🔬 | | | | | | |
| Compaction | | | | | | | ❌ | | | | | | |
| **Plan/Implement/Review Modes** | | | | | | | | | | | | | |
| Plan mode (real read-only runtime) | 🔬 | | | | | | | | | | | | |
| Implement mode | 🔬 | | | | | | | | | | | | |
| Review mode | 🔬 | | | | | | | | | | | | |
| **Evaluation Harness** | | | | | | | | | | | | | |
| Eval harness | 🧩 | | | | | | | | | | | | |
| **MCP (Model Context Protocol)** | | | | | | | | | | | | | |
| MCP config loading | | | | | | | | 🔬 | | | | | |
| MCP lifecycle | | | | | | | | 🔬 | | | | | |
| MCP tool dispatch | | | | | | | | 🔬 | | | | | |
| **Protocol Servers** | | | | | | | | | | | | | |
| ACP server | | | | | | | | | | ❌ | | | |
| Wire JSON-RPC server | | | | | | | | | | | ❌ | | |
| Web server bridge | | | | | | | | | | | | ❌ | |
| **TUI** | | | | | | | | | | | | | |
| TUI event integration | | 🔬 | | | | | | | | | | | |
| TUI session picker/resume | | 🔬 | | | | | | | | | | | |
| **Skills & Subagents** | | | | | | | | | | | | | |
| Skills archive install | | | | | | | | | | | | 🧩 | |
| Skill runtime invocation | | | | | | | | | | | | 🔬 | |
| Subagents | | | | | | | | | | | | | 🔬 |
| **System & Diagnostics** | | | | | | | | | | | | | |
| System commands | 🧩 | | | | | | | | | | | | |
| Doctor diagnostics | 🔬 | | | | | | | | | | | | |
| Telemetry controls | 🔬 | | | | | 🔬 | | | | | | | |
| **Enterprise & CI** | | | | | | | | | | | | | |
| Managed policy | | | | | | 🔬 | | | | | | | |
| CI policy and exit codes | 🧩 | | | | | | | | | | | | |
| Import/export | | | | | | | 🔬 | | | | | | |

## Feature Details

### Core Runtime & Request Model
- **Canonical run request model**: Create a single `RunRequest` carrying prompt, resolved provider, resolved model, profile, workspace, output mode, tool policy, resume target, and event sinks.
- **Resolved model into provider calls**: Remove hardcoded/default model strings from agent/runtime paths; propagate the catalog-resolved model to every provider request.
- **Runtime event fanout**: Create event sinks for terminal text, JSON, stream-JSON, transcript JSONL, TUI, WebSocket, ACP, Wire, and audit.
- **Stabilize JSONL event schema**: Add schema version, event IDs, run IDs, session IDs, timestamps, and backward-compatible decoding.
- **Real headless execution**: `chatbot run`/`chatbot exec` must construct runtime, call provider, stream events, execute tool calls, persist transcript, return final result, and emit correct exit code.
- **Interactive chat runtime**: Interactive mode must use the same runtime as headless, support multi-turn context, tool approval prompts, slash commands, interrupts, and resume.

### Provider System
- **Provider-neutral adapter trait**: Define `ProviderAdapter` with request build, streaming, tool-call parse, usage parse, auth validation, capability reporting, and resume-handle support.
- **OpenAI-compatible providers**: Implement request/stream parsing, function/tool schema shape, tool-call normalization, usage, auth, base URL overrides, OpenRouter/Qwen hooks.
- **Claude-compatible providers**: Implement Anthropic/MiniMax/GLM request shape, SSE parser integration, bearer/x-api-key auth selection, tool-use/tool-result normalization, model overrides.
- **Gemini/Vertex providers**: Implement Gemini/Vertex request translation, streaming parser, safety settings mapping, function calls, auth, project/location config.
- **Codex/Fireworks/Nvidia providers**: Implement Codex-compatible request/stream/auth/resume logic and Fireworks/Nvidia-specific hooks.
- **Azure provider parity**: Map Azure deployment IDs, API versions, endpoints, auth headers, streaming, and tool-call compatibility.
- **Bedrock provider parity**: Map AWS auth, region, model IDs, request body, streaming event formats, and error handling.
- **Accurate provider capability discovery**: Capabilities must be computed from provider, model, configured endpoint, and runtime feature flags; no optimistic defaults.
- **Provider catalog validation**: Validate aliases, default models, family mapping, auth requirements, conflicts, unknown providers, and bad endpoint URLs at startup.

### Configuration & State
- **Provider auth commands**: `chatbot auth status/login/logout` must support API-key discovery, OAuth where applicable, keychain storage, env fallback, and redacted output.
- **Config schema versioning**: Add `schema_version`, structured migrations, deprecated field warnings, and strict validation.
- **Config precedence**: Merge global, project, profile, env, and CLI overrides without losing explicit default-valued overrides.
- **App directory model**: Separate config file, config directory, state directory, MCP config, credentials, cache, logs, sessions, and checkpoints.
- **Legacy import**: `chatbot import legacy` must import old configs, sessions, provider handles, MCP settings, and credentials without manual edits.
- **Transcript store**: JSONL transcript store must append atomically, fsync as configured, recover partial writes, count/query events, and preserve schema versions.
- **Session index**: Store session ID, workspace, title, timestamps, model/provider, status, message/tool counts, tags, and provider handles.
- **Session ID consistency**: Ensure one session ID is used across transcript filename, event stream, session index, resume handles, checkpoints, and CLI output.
- **Resume flow**: Resume must reconstruct messages, context budget, provider-native handles, checkpoint context, and workspace validation.
- **Checkpoint lifecycle**: Create checkpoints before mutating tools, store affected files, metadata, diff, restore status, and audit linkage.

### Tools & Safety
- **Workspace boundary enforcement**: Canonicalize paths, reject `..` escapes, symlink escapes, absolute-path bypasses, protected roots, and hidden credential paths.
- **Harden file tools**: `ReadFile`, `WriteFile`, `StrReplace`, `ApplyPatch`, and `GitApplyPatch` must use shared path policy, size limits, encoding checks, checkpoint hooks, and audit records.
- **Harden shell tool**: Remove unsafe default allowlists, avoid `sh -c` where possible, parse command argv, enforce cwd, env redaction, timeout, output limit, and approval.
- **Git tools**: `git_status`, `git_diff`, `git_apply_patch`, review diff parsing, and branch-aware operations must share workspace and policy enforcement.
- **Web tools with policy**: `web_fetch` and `web_search` must enforce network policy, URL allow/deny lists, size/time limits, redirects, and redaction.
- **Image input tool**: Normalize image attachment metadata, MIME checks, size limits, provider capability checks, and safe transcript references.
- **Tool registry and scheduler**: Runtime must register built-in, MCP, and skill tools, expose schemas to providers, schedule dependencies/retries, and execute real tool calls.
- **Approval engine integration**: Every mutating or risky tool must pass through permission profile, managed policy, approval mode, CI policy, and human approval sink.
- **Guardian pipeline**: Rule-based and model-based guardian must review risky commands, protected paths, secret exposure, network use, and destructive actions.
- **Audit trail**: Persist approval decisions, policy denials, tool calls, file mutations, checkpoint IDs, provider/model, and user/session metadata.
- **Secret scanning/redaction**: Scan prompts, outputs, tool results, files, logs, events, config display, and provider errors; redact known token patterns.

### Context & Compaction
- **Context engine**: Workspace discovery, ignore rules, repo map, file mentions, ranking, token budgeting, memory, and symbol extraction must feed runtime requests.
- **Compaction**: Add deterministic compaction when token budget thresholds are reached; preserve user instructions, tool outputs, decisions, and important files.

### Plan/Implement/Review Modes
- **Plan mode (real read-only runtime)**: Plan mode must use context engine and read-only tools while blocking writes/shell mutations and producing structured plan output.
- **Implement mode**: Implement mode must execute a plan step-by-step through runtime, checkpoint before mutations, run tests per step, and update plan status.
- **Review mode**: Review must analyze diffs through provider/runtime, classify findings, produce Markdown/JSON/SARIF/GitHub annotations, and respect CI policy.

### Evaluation Harness
- **Eval harness**: Replace constructor-only evals with deterministic fixture repos, mock providers, expected tool calls, forbidden tools, assertions, and scoring.

### MCP (Model Context Protocol)
- **MCP config loading**: Load MCP servers from unified config, support stdio/SSE/HTTP, include/exclude tools, approval policy, env expansion, and validation.
- **MCP lifecycle**: Start, monitor, restart, stop, and clean up MCP server processes; support handshake, capability discovery, and graceful shutdown.
- **MCP tool dispatch**: Translate MCP tool schemas into runtime tools, route calls through safety/approval, execute, normalize results, and audit.

### Protocol Servers
- **ACP server**: Start real ACP server mode with session lifecycle, event streaming, tool requests, cancellation, resume, and error protocol.
- **Wire JSON-RPC server**: Start real Wire JSON-RPC transport, expose runtime methods, validate schemas, support batch requests and streaming events.
- **Web server bridge**: Start HTTP/WebSocket server, expose session API, stream runtime events, accept prompts/approvals, serve static UI or documented API.

### TUI
- **TUI event integration**: TUI must render live runtime events, messages, tool calls, diffs, approvals, errors, checkpoints, and usage.
- **TUI session picker/resume**: Session picker must list, filter, preview, resume, export, delete, and show workspace compatibility.

### Skills & Subagents
- **Skills archive install**: Validate skill archive metadata, extract safely, reject path traversal, register tools/prompts/subagents, and support uninstall/update.
- **Skill runtime invocation**: Skills must be discoverable by runtime, inject prompts/tools safely, enforce permissions, and emit audit records.
- **Subagents**: Define subagent manifests, isolated context, model/profile override, delegated task execution, result merge, and failure isolation.

### System & Diagnostics
- **System commands**: `chatbot system status/send/launch/stop/logs` must manage background runtime or worker process with consistent state.
- **Doctor diagnostics**: Doctor must check config, credentials, provider connectivity, MCP health, sandbox, state permissions, docs drift, and build metadata without false positives.
- **Telemetry controls**: Telemetry must be opt-in, redact secrets, expose local disable/enable, collect allowed metrics only, and honor managed policy.

### Enterprise & CI
- **Managed policy**: Enterprise policy must lock providers, models, tools, MCP servers, telemetry, directories, and approval settings with override rules.
- **CI policy and exit codes**: CI mode must return stable exit codes for model failure, tool failure, approval needed, policy denied, invalid config, timeout, session not found, MCP error, and doctor failure.
- **Import/export**: Export sessions, audits, checkpoints, configs, and eval results; import with validation and schema migration.

## Verification

A test exists to verify that every user-facing feature appears exactly once in this matrix: `docs_tests::test_feature_support_matrix_completeness`