# Safety and Permissions

## Permission Model

chatbot-cli uses a layered permission system that controls what operations the AI can perform based on permission profiles.

## Permission Profiles

chatbot-cli defines five permission profiles that control what operations are allowed:

### ReadOnly

Lowest permissions - suitable for read-only analysis of the codebase.

| Permission | Allowed |
|------------|---------|
| Read tools | Yes |
| Write tools | No |
| Shell execution | No |
| Network access | No |
| Git mutations | No |

### Plan

Read-only with the ability to run tests in read-only mode.

| Permission | Allowed |
|------------|---------|
| Read tools | Yes |
| Write tools | No |
| Shell execution | No (test execution blocked) |
| Network access | No |
| Git mutations | No |

### WorkspaceWrite

Allows modifications within the workspace but no system access.

| Permission | Allowed |
|------------|---------|
| Read tools | Yes |
| Write tools | Yes |
| Shell execution | Yes |
| Network access | Yes |
| Git mutations | Yes |

### Auto

Default profile for interactive use. Allows all operations.

| Permission | Allowed |
|------------|---------|
| Read tools | Yes |
| Write tools | Yes |
| Shell execution | Yes |
| Network access | Yes |
| Git mutations | Yes |

### FullAccess

Trusting environment - use with caution. Same as Auto but with additional safety warnings.

| Permission | Allowed |
|------------|---------|
| Read tools | Yes |
| Write tools | Yes |
| Shell execution | Yes |
| Network access | Yes |
| Git mutations | Yes |

**Warning:** FullAccess should only be used in trusted environments.

## Approval Workflow

### Manual Approval

When a restricted action is requested, chatbot pauses and displays:

```
┌─────────────────────────────────────────┐
│  Tool: WriteFile                        │
│  Path: src/main.rs                      │
│  Size: 2.4KB                            │
├─────────────────────────────────────────┤
│  [A]pprove  [D]eny  [A]ll for session   │
└─────────────────────────────────────────┘
```

### CI Policies

For headless execution, use `--ci-policy`:

| Policy | Description |
|--------|-------------|
| `deny-by-default` | Deny all write operations unless explicitly allowed |
| `allow-read-only` | Allow read-only tools, deny writes |
| `allow-workspace-write` | Allow writes within workspace only |
| `fail-on-approval-needed` | Exit with code 3 if approval would be needed |

## Protected Paths

The following paths are protected by default and cannot be modified:

- `/etc` - System configuration
- `/var` - System state
- `/root` - Root home directory
- Paths defined in `denied_directories`

## Secret Handling

chatbot-cli automatically redacts secrets from:
- Log files
- Audit logs
- Telemetry
- Output

**Redacted patterns include:**
- API keys: `sk-xxx...`
- GitHub tokens: `ghp_xxx...`
- Bearer tokens: `Bearer xxx...`
- Passwords: `password=xxx...`

## Sandboxing

Tools execute with restricted permissions:
- File operations scoped to workspace
- Shell commands limited to safe binaries
- Network access controlled by provider configuration

## Audit Trail

All operations are logged to `~/.chatbot/logs/audit.jsonl`:

```json
{
  "timestamp": "2026-04-30T12:00:00Z",
  "event_type": "file_write",
  "session_id": "abc123",
  "actor": "agent",
  "action": "WriteFile",
  "resource": "/workspace/src/main.rs",
  "outcome": "success",
  "redacted": false
}
```

## Managed Policies (Enterprise)

Organizations can enforce policy files that lock settings:

```toml
# organization-policy.toml
[locked_settings.provider_allowlist]
enabled = true
providers = [
  { provider_type = "anthropic", provider_name = "claude-sonnet-4", allowed = true }
]

[locked_settings.permission_defaults]
default_profile = "minimal"
auto_approve_unsafe = false
```