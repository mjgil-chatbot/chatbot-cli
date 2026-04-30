# Skills

Skills extend chatbot-cli with specialized capabilities for specific tasks.

## Headless runs

`chatbot run` looks for skills in `.agents/skills`, `.chatbot/skills` and `skills`
in the project. It then checks any `--skill-root` directories and the shared
`~/.agents/skills` and `~/.chatbot/skills` directories. Select a skill with
`--skill NAME` or include `$NAME` in the prompt. The run includes project
instructions and the selected skill bodies in the system message. On resume,
the last selection reuses its saved skill directories and extra search roots
when the new prompt selects none. The run rereads the instructions from disk.

A skill directory can contain a `SKILL.md` with YAML frontmatter. The keys
`name` and `description` identify the skill. Optional `triggers` match phrases
in the user's prompt, and `requires` loads named companion skills. Existing
`skill.toml` directories are also supported.

For a project-owned workflow, place its manifest at
`.chatbot/workflows/NAME.toml` next to the project instructions. Use
`requires_workflow: true` in the skill to require this manifest. The workflow
replaces the general tool list with `WorkflowInspect` and `WorkflowAction`.
To run the executable, use `--allow-workflow NAME` with the `full-access`
permission profile. Authorization applies to the current run, so pass the
flag again on resume.

```bash
CHATBOT_PERMISSION_PROFILE=full-access chatbot run --skill NAME --allow-workflow NAME "Continue the workflow"
```

Its manifest defines the workspace executable, allowed action names, and
instructions. The executable receives one JSON argument and returns an object
with a boolean `ok` field. A successful inspection returns `available_actions`
as an array of action names. The runner invokes inspection again before each
action and checks the requested action against the current list. By default,
the model must call `WorkflowInspect` first. Set `inspect_before_action = true`
to allow the runner to perform the inspection when the model first calls
`WorkflowAction`. A terminal blocker, three unchanged inspections, or the
tool-round limit pauses the workflow and leaves the session available to
resume. The CLI exits with code `2` and reports `workflow_blocked` with the
reason in its JSON output.

## Built-in Skills

### Code Review

Analyzes code changes for bugs, security issues, and quality concerns.

```bash
chatbot skills enable code-review
chatbot run "Review the changes in this PR" --skill code-review
```

### Test Diagnosis

Diagnoses failing tests and suggests fixes.

```bash
chatbot skills enable test-diagnosis
chatbot run "Fix the failing tests" --skill test-diagnosis
```

### Migration Planning

Plans large refactoring and migration efforts.

```bash
chatbot skills enable migration-planner
chatbot run "Plan migration to new auth system" --skill migration-planner
```

### Security Audit

Scans for security vulnerabilities.

```bash
chatbot skills enable security-audit
chatbot run "Audit this code for security issues" --skill security-audit
```

### Documentation Writing

Generates and updates documentation.

```bash
chatbot skills enable docs-writer
chatbot run "Update the README with new features" --skill docs-writer
```

### Release Notes

Generates changelogs from git history.

```bash
chatbot skills enable release-notes
chatbot run "Generate release notes for v1.2.0" --skill release-notes
```

## Custom Skills

### Skill Structure

```
my-skill/
├── skill.yaml       # Skill metadata
├── instructions.md   # System prompt additions
├── tools/           # Custom tool definitions (optional)
└── scripts/         # Helper scripts (optional)
```

### skill.yaml

```yaml
name: my-custom-skill
version: "1.0"
description: A custom skill for specific tasks
author: your-name

triggers:
  - "custom task"
  - "specific workflow"

tools:
  allowed: ["ReadFile", "Grep"]
  denied: ["Shell"]

instructions: |
  You are a specialized assistant for...

  When asked about X, always check Y first.
```

### Installation

```bash
chatbot skills install ./my-skill --scope workspace
chatbot skills install https://github.com/user/chatbot-skill --scope global
```

### Listing Skills

```bash
chatbot skills list
```

### Managing Skills

```bash
# Disable a skill
chatbot skills disable my-custom-skill

# Enable a disabled skill
chatbot skills enable my-custom-skill

# Remove a skill
chatbot skills remove my-custom-skill
```

## Skill Triggers

Skills can automatically activate based on:
- Explicit mention: `--skill code-review`
- File patterns: `.md` files trigger docs-writer
- Command patterns: `review`, `audit` trigger code-review

## Skill Priority

When multiple skills match, priority order:
1. Explicit `--skill` flag
2. Directory/file context
3. Command pattern match
4. Default skill
