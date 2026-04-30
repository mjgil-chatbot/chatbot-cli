# Subagents

Subagents are specialized AI agents that can be invoked for specific tasks.

## Built-in Subagents

### code-investigator

Read-only repository analysis.

```bash
chatbot agents run code-investigator "Analyze the architecture of this codebase"
```

**Capabilities:**
- Symbol extraction
- Dependency mapping
- Repo map generation
- Architecture summaries

### reviewer

Code review with structured findings.

```bash
chatbot agents run reviewer "Review PR #123"
```

**Output:**
```json
{
  "findings": [
    {
      "severity": "high",
      "title": "SQL Injection Risk",
      "file": "src/db.rs",
      "line": 42,
      "description": "User input concatenated directly into SQL query"
    }
  ],
  "diff_stats": {
    "files_changed": 5,
    "insertions": 120,
    "deletions": 45
  }
}
```

### test-runner

Test failure diagnosis.

```bash
chatbot agents run test-runner "Diagnose why tests are failing"
```

### docs-researcher

Web/MCP research without file edits.

```bash
chatbot agents run docs-researcher "Research best practices for auth"
```

### migration-planner

Large refactor planning.

```bash
chatbot agents run migration-planner "Plan migration to microservices"
```

### release-engineer

Release preparation.

```bash
chatbot agents run release-engineer "Prepare v1.0 release"
```

## Custom Subagents

### Subagent Configuration

```yaml
# .chatbot/agents/my-agent.yaml
name: my-agent
description: Custom analysis agent

model: "anthropic:claude-sonnet-4"

context:
  max_tokens: 8000
  include_tools: true

tools:
  allowed: ["ReadFile", "Glob", "Grep", "ListDir"]
  denied: ["WriteFile", "Shell"]

isolation:
  separate_session: true
  no_cross_contamination: true
```

### Creating a Subagent

```bash
chatbot agents create my-agent --model anthropic:claude-sonnet-4
```

### Listing Subagents

```bash
chatbot agents list
```

### Running Subagents

```bash
chatbot agents run my-agent "Perform specific task"
```

## Subagent vs Main Agent

| Feature | Main Agent | Subagent |
|---------|-----------|----------|
| File writes | ✓ | ✗ (can be restricted) |
| Shell commands | ✓ | ✗ (can be restricted) |
| Session context | Full | Isolated |
| Tool access | All | Restricted |
| Use case | General coding | Specialized tasks |