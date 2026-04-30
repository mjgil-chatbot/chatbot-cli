# Changelog

All notable changes to chatbot-cli will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased] - Pre-release

> **Note:** This project is in active development. Many features marked as
> "Added" in this changelog are implemented partially or marked as
> `Experimental` / `Deferred`. See [docs/content/\_index.md](./docs/content/_index.md)
> for the current support-tier matrix, and [docs/issues.md](./docs/issues.md)
> for known gaps and incomplete surfaces.

### Fixed

- **`AskUserQuestion` option format is consistent across the advertised schema, the
  deserializer, and the reference docs.** The advertised JSON schema described
  `options` as an array of strings while the tool required `{label, value}`
  objects plus a mandatory `multi_select`, so every schema-conforming call failed
  with `invalid type: string` before the tool ran. The schema now advertises
  option objects, a bare string is accepted as shorthand for `{label, value}`,
  `value` defaults to `label`, and the optional fields default instead of failing
  to deserialize.
- Tool execution failures are no longer reported as
  `Tool execution failed: Tool execution failed: ...`.

## [1.0.0] - 2026-05-01

### Added

#### Core Features
- Multi-provider model routing (OpenAI, Anthropic, Gemini, Qwen, Kimi/Moonshot, OpenRouter, Fireworks, local)
- Interactive TUI with terminal UI components
- Headless CI mode with structured output formats (JSON, stream-JSON, Markdown)
- Session persistence and resumption
- Plan → implement → review workflow

#### Built-in Tools
- File operations: ReadFile, WriteFile, StrReplace, ApplyPatch
- Search: Grep, Glob, ListDir
- Git: GitStatus, GitDiff, GitApplyPatch
- Execution: Shell, RunTests
- Web: WebSearch, WebFetch
- System: AskUserQuestion

#### Safety
- Permission profiles (minimal, standard, relaxed, ci)
- Approval workflow for risky operations
- Protected paths (/etc, /var, /root)
- Secret redaction in logs
- Audit trail for compliance

#### Extensions
- MCP (Model Context Protocol) integration
- Skills system for specialized tasks
- Subagents for isolated execution
- WebSocket/WebUI for browser interface

#### Enterprise
- Managed policy files
- Provider/MCP allowlists
- Audit log export (JSON, CSV, Syslog, CEF)
- Telemetry with opt-in and redaction
- Evaluation harness with regression fixtures

### Documentation
- User documentation site with getting started, commands, config, providers, safety, MCP, CI, skills, subagents
- Provider setup guides for all supported providers
- Security and compliance documentation
- Protocol reference

### Exit Codes
- 0: Success
- 1: Model failure
- 2: Tool failure
- 3: Approval needed
- 4: Policy denied
- 5: Invalid config
- 6: Timeout
- 7: Session not found
- 8: MCP error
- 9: Doctor check failed

[Unreleased]: https://github.com/chatbot-cli/chatbot-cli/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/chatbot-cli/chatbot-cli/releases/tag/v1.0.0