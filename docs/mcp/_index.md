# MCP (Model Context Protocol) Integration

MCP enables chatbot-cli to integrate with external tools and services via the standard Model Context Protocol.

## Headless and ACP Tool Discovery

Set `CHATBOT_MCP_CONFIG` to the path of a JSON file with a top-level
`mcpServers` object. The CLI loads these stdio servers for `chatbot run`
and `chatbot acp` turns.

```json
{
  "mcpServers": {
    "local-tools": {
      "type": "stdio",
      "command": "/path/to/mcp-server",
      "args": [],
      "env": {}
    }
  }
}
```

The CLI starts the servers in the current workspace and discovers their tools
before sending the model request. A tool named `lookup` from `local-tools`
is advertised as `mcp__local-tools__lookup`. Its calls and results use the
same stream events as built-in tools. Server discovery failures are reported
on stderr, and each turn uses the available servers. Restricted workflows
use their manifest's tools. The MiniMax desktop bridge sets
`CHATBOT_MCP_CONFIG` to the config synced by rust-chatbot.

## MCP Server Configuration

Add MCP servers in `config.toml`:

```toml
[mcp.servers]
filesystem = { transport = "stdio", command = "npx", args = ["-y", "@modelcontextprotocol/server-filesystem", "/workspace"] }
git = { transport = "stdio", command = "uvx", args = ["mcp-server-git"] }

[mcp.servers.custom]
transport = "sse"
url = "https://mcp.example.com/sse"
```

## MCP Server Management

### Add a Server

```bash
chatbot mcp add my-server --transport stdio -- npx -y @modelcontextprotocol/server-filesystem /workspace
```

### List Servers

```bash
chatbot mcp list
```

### Remove a Server

```bash
chatbot mcp remove my-server
```

### Authenticate

```bash
chatbot mcp auth my-server
```

## Available MCP Servers

### Filesystem

Read and write local files through MCP.

```bash
chatbot mcp add filesystem -- npx -y @modelcontextprotocol/server-filesystem .
```

### Git

Git operations through MCP.

```bash
chatbot mcp add git -- uvx mcp-server-git
```

### Custom Servers

Connect to any MCP-compatible server:

```toml
[mcp.servers.example]
transport = "sse"
url = "https://api.example.com/mcp"
```

## MCP Policy Controls

Restrict MCP server usage via policies:

```toml
[locked_settings.mcp_allowlist]
enabled = true
allowed_servers = [
  { name = "filesystem", transport = "stdio" }
]
allowed_transports = ["stdio", "sse"]
denied_commands = ["rm", "dd", "mkfs"]
```

## Tool Mapping

The headless runtime uses provider-compatible qualified names:

```
Available tools:
- mcp__filesystem__read_file
- mcp__filesystem__write_file
- mcp__filesystem__list_directory
- mcp__git__status
- mcp__git__diff
```

## Transport Types

| Transport | Description | Use Case |
|-----------|-------------|----------|
| `stdio` | Standard input/output | Local servers |
| `sse` | Server-Sent Events | Remote servers |
| `http` | HTTP requests | Webhook-based |

## Troubleshooting

### Server Not Starting

Check server availability:
```bash
chatbot doctor
```

### Tool Not Found

Verify server is running:
```bash
chatbot mcp list
```