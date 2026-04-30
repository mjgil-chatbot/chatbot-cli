# Protocol Reference

Technical reference for chatbot-cli protocols: ACP, Wire JSON-RPC, MCP, and SDK.

## ACP (Agent Communication Protocol)

ACP is used for session create, prompt send, stream events, approvals, diffs, cancel, and resume.

### Session Create

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "session/create",
  "params": {
    "model": "claude-sonnet-4",
    "provider": "anthropic",
    "systemPrompt": "You are a helpful assistant.",
    "tools": ["read_file", "write_file", "shell"]
  }
}
```

### Response

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {
    "sessionId": "acp-session-123",
    "createdAt": 1234567890,
    "resumeHandle": "acp:acp-session-123",
    "state": "created"
  }
}
```

### Prompt Send

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "prompt/send",
  "params": {
    "prompt": "Hello, world!",
    "context": {"session": "acp-session-123"}
  }
}
```

`prompt/send` should carry the session selected by `session/create` or
`session/resume`, either as a top-level `sessionId` / `resumeHandle` or inside
`context`. That keeps the run attached to the intended durable ACP session
instead of silently creating a fresh one.

### Session Resume

ACP resume accepts either a durable `resumeHandle` returned by `session/create` or a raw `sessionId`. Provider-native continuity is represented by the optional `providerSession` field when the provider has a saved resume handle.

```json
{
  "jsonrpc": "2.0",
  "id": 3,
  "method": "session/resume",
  "params": {
    "resumeHandle": "acp:acp-session-123",
    "provider": "anthropic"
  }
}
```

If a requested session cannot be resumed, the server returns a JSON-RPC error
for that request but remains alive for subsequent `session/create`,
`prompt/send`, or `session/end` requests on the same ACP connection.

### Run Events

`prompt/send` acknowledges immediately with a `runId`, and the server remains alive for subsequent turns. Progress is delivered as JSON-RPC notifications:

```json
{"jsonrpc":"2.0","method":"run_started","params":{"sessionId":"acp-session-123","runId":"run-1","turn":1}}
{"jsonrpc":"2.0","method":"reasoning_delta","params":{"text":"model reasoning","sessionId":"acp-session-123","runId":"run-1"}}
{"jsonrpc":"2.0","method":"text_delta","params":{"text":"visible answer","sessionId":"acp-session-123","runId":"run-1"}}
{"jsonrpc":"2.0","method":"completion","params":{"finishReason":"stop","done":true,"summary":"visible answer","sessionId":"acp-session-123","runId":"run-1"}}
```

Reasoning text emitted inside `<think>...</think>` is never included in `text_delta`; it is emitted only as `reasoning_delta`.

### Approval Lifecycle

Tool permission prompts are surfaced as protocol notifications. Clients answer with `approval/response`.

```json
{"jsonrpc":"2.0","method":"approval_requested","params":{"approvalId":"approval-shell-1","toolName":"shell","riskClass":"high","status":"pending"}}
{"jsonrpc":"2.0","id":4,"method":"approval/response","params":{"approvalId":"approval-shell-1","decision":"deny","reason":"unsafe"}}
{"jsonrpc":"2.0","method":"approval_denied","params":{"approvalId":"approval-shell-1","approved":false,"reason":"unsafe"}}
```

### Cancellation

Active runs can be interrupted with `run/cancel`, `session/cancel`, or `cancel`.

```json
{
  "jsonrpc": "2.0",
  "id": 5,
  "method": "run/cancel",
  "params": {"runId": "run-1", "reason": "user_requested"}
}
```

## Wire JSON-RPC

Wire protocol uses stdin/stdout JSON-RPC for sessions, prompts, tool events, approvals, cancel, resume, and shutdown.

### Session Create

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "session/create",
  "params": {
    "model": "claude-sonnet-4",
    "provider": "anthropic"
  }
}
```

### Session Resume

```json
{
  "jsonrpc": "2.0",
  "id": 3,
  "method": "session/resume",
  "params": {
    "sessionId": "wire-session-456",
    "checkpointId": "ckpt-001"
  }
}
```

### Session Shutdown

```json
{
  "jsonrpc": "2.0",
  "id": 4,
  "method": "session/shutdown",
  "params": {
    "sessionId": "wire-session-456",
    "reason": "user_requested"
  }
}
```

### Approval Cancel

```json
{
  "jsonrpc": "2.0",
  "id": 5,
  "method": "approval/cancel",
  "params": {
    "approvalId": "apr-123"
  }
}
```

## MCP (Model Context Protocol)

MCP is used for external tool/resource/prompt exposure via stdio or HTTP.

### Server Configuration

```json
{
  "servers": [
    {
      "name": "filesystem",
      "transport": "stdio",
      "command": ["npx", "mcp-server-filesystem"],
      "approvalMode": "manual",
      "toolsInclude": ["read_file", "write_file"],
      "toolsExclude": ["delete_file"]
    }
  ]
}
```

### Transport Types

- `stdio`: Standard input/output pipe
- `http`: HTTP endpoint with URL
- `sse`: Server-Sent Events endpoint

### Approval Modes

- `auto`: Automatically approve/reject based on policy
- `manual`: Always prompt for approval
- `deny_list`: Deny listed tools, allow others

## SDK Types

The Rust SDK provides helpers for Wire protocol communication.

### SdkConfig

```rust
pub struct SdkConfig {
    pub session_id: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
}
```

### WireSession

```rust
impl WireSession {
    pub fn create(config: &SdkConfig) -> Result<SessionCreateRequest>;
    pub fn parse_create_response(response: &JsonRpcResponse) -> Result<WireSession>;
}
```

### Request Builders

- `PromptBuilder::new(prompt).with_context(key, value).build()`
- `ApprovalBuilder::new(tool_name, reason).with_paths(paths).build()`
- `ToolCallBuilder::new(tool_name).with_arg(key, value).with_approval(true).build()`
- `WireRequestBuilder::new(method).build(id)`

### Helper Functions

- `create_session_request(model, provider)` -> `JsonRpcRequest`
- `create_prompt_request(session_id, prompt, id)` -> `JsonRpcRequest`
- `create_resume_request(session_id, checkpoint_id, id)` -> `JsonRpcRequest`
- `create_shutdown_request(session_id, reason, id)` -> `JsonRpcRequest`
- `create_approval_cancel_request(approval_id, id)` -> `JsonRpcRequest`
- `parse_stream_event(json)` -> `Result<StreamEvent>`
- `parse_response(json)` -> `Result<JsonRpcResponse>`

## Stream Events

```json
{
  "eventType": "message",
  "timestamp": 1234567890,
  "data": {"text": "Hello"},
  "sessionId": "session-123"
}
```

### Event Types

| Type | Description |
|------|-------------|
| `init` | Session initialization |
| `message` | Chat message |
| `tool_use` | Tool call started |
| `tool_result` | Tool call completed |
| `approval` | Approval requested |
| `error` | Error occurred |
| `result` | Final result |
| `usage` | Token usage info |

## Schema Versions

| Schema | Version |
|--------|---------|
| ACP | 1.0 |
| Wire JSON-RPC | 2.0 |
| MCP | 2024-11-05 |
| SDK | 1.0 |
