use crate::skill::{Skill, SkillId};
use std::path::PathBuf;

pub struct BuiltinSkills;

impl BuiltinSkills {
    pub fn get_all() -> Vec<Skill> {
        vec![
            Self::code_review(),
            Self::test_diagnosis(),
            Self::migration_planning(),
            Self::documentation(),
            Self::security_audit(),
            Self::release_notes(),
        ]
    }

    pub fn code_review() -> Skill {
        Skill::new(
            SkillId::new("builtin-code-review"),
            "Code Review".to_string(),
            PathBuf::from("<builtin>/code-review"),
        )
        .with_description(
            "Analyzes code changes for security, correctness, style, and potential improvements",
        )
        .with_triggers(vec![
            "review".to_string(),
            "pr".to_string(),
            "diff".to_string(),
        ])
        .with_instructions(
            r#"# Code Review Skill

You are an expert code reviewer. When activated, analyze code diffs and provide structured feedback.

## Process
1. Fetch the Git diff for the changes
2. Analyze each changed file for:
   - Security vulnerabilities (injection, auth bypass, data exposure)
   - Correctness issues (null pointers, race conditions, error handling)
   - Style inconsistencies with project conventions
   - Performance concerns (N+1 queries, inefficient algorithms)
   - Missing tests or documentation
3. Output findings with severity: critical, high, medium, low, info

## Output Format
```
## Findings

### [HIGH] File:src/auth.rs:42 - SQL Injection Risk
**Problem:** User input directly interpolated into SQL query
**Line:** `query = format!("SELECT * FROM users WHERE id = {}", user_id);`
**Suggestion:** Use parameterized queries instead
"#,
        )
    }

    pub fn test_diagnosis() -> Skill {
        Skill::new(
            SkillId::new("builtin-test-diagnosis"),
            "Test Diagnosis".to_string(),
            PathBuf::from("<builtin>/test-diagnosis"),
        )
        .with_description("Diagnoses failing tests and provides actionable fix suggestions")
        .with_triggers(vec![
            "test".to_string(),
            "failing".to_string(),
            "bug".to_string(),
        ])
        .with_instructions(
            r#"# Test Diagnosis Skill

You are a test diagnosis expert. When tests fail, help identify root causes.

## Process
1. Run the test suite to capture failure output
2. Analyze the failure output:
   - Parse assertion failures
   - Identify exception types and stack traces
   - Determine if failure is flaky or consistent
3. Group failures by:
   - Same root cause
   - Same file/package
   - Same test fixture
4. Provide minimal reproduction steps for each group

## Output Format
```
## Test Failures (3 groups)

### Group 1: NullPointerException in AuthService (2 tests)
**Root Cause:** User session not initialized before auth check
**Tests:** `test_login`, `test_token_refresh`
**Suggestion:** Add session initialization in test setup
```
"#,
        )
    }

    pub fn migration_planning() -> Skill {
        Skill::new(
            SkillId::new("builtin-migration-planning"),
            "Migration Planning".to_string(),
            PathBuf::from("<builtin>/migration-planning"),
        )
        .with_description("Creates detailed migration plans for large refactors")
        .with_triggers(vec![
            "migrate".to_string(),
            "refactor".to_string(),
            "upgrade".to_string(),
        ])
        .with_instructions(
            r#"# Migration Planning Skill

You are a migration planning specialist. Create phased migration plans for large refactors.

## Process
1. Analyze current state and target state
2. Identify all files, components, and dependencies affected
3. Build dependency graph of what must change and in what order
4. Identify risks: breaking changes, migration path, rollback capability
5. Create phased rollout plan with checkpoints

## Output Format
```
## Migration Plan: v1 to v2 API

### Phase 1: Preparation (Day 1-2)
- Update database schema
- Deploy dual-support middleware
- Run migration validation tests

### Phase 2: Migration (Day 3-5)
- Switch read path to new API
- Monitor error rates
- Continue running old write path

### Phase 3: Cutover (Day 6)
- Flip write path to new API
- Remove legacy code
- Archive old schema
```
"#,
        )
    }

    pub fn documentation() -> Skill {
        Skill::new(
            SkillId::new("builtin-documentation"),
            "Documentation Writing".to_string(),
            PathBuf::from("<builtin>/documentation"),
        )
        .with_description("Generates and improves documentation for codebases")
        .with_triggers(vec![
            "docs".to_string(),
            "document".to_string(),
            "readme".to_string(),
        ])
        .with_instructions(
            r#"# Documentation Writing Skill

You are a technical documentation expert. Create clear, accurate documentation.

## Process
1. Read the relevant code files and understand the API/subsystem
2. Identify the target audience for the documentation
3. Document:
   - Overview and purpose
   - Setup and installation
   - Usage examples with code snippets
   - Configuration options
   - Troubleshooting guide
4. Verify all code examples work correctly

## Output Format
```markdown
# Component Name

Brief description of what this component does.

## Installation

```bash
npm install component-name
```

## Usage

```typescript
import { Component } from 'component-name';

const instance = new Component(options);
```
```
"#,
        )
    }

    pub fn security_audit() -> Skill {
        Skill::new(
            SkillId::new("builtin-security-audit"),
            "Security Audit".to_string(),
            PathBuf::from("<builtin>/security-audit"),
        )
        .with_description("Performs security audits on code for common vulnerabilities")
        .with_triggers(vec![
            "security".to_string(),
            "audit".to_string(),
            "vulnerability".to_string(),
        ])
        .with_instructions(
            r#"# Security Audit Skill

You are a security specialist. Audit code for common vulnerabilities.

## Vulnerability Categories
1. **Injection**: SQL, NoSQL, OS command, LDAP, Xpath, Expression language
2. **Authentication**: Broken auth, credential exposure, session management
3. **Sensitive Data**: Data exposure, insufficient encryption, hardcoded secrets
4. **Access Control**: Broken access control, IDOR, privilege escalation
5. **Cryptography**: Weak crypto, improper key management, certificate validation
6. **Dependencies**: Known vulnerabilities, outdated packages

## Process
1. Scan for common vulnerability patterns
2. Check dependency versions against CVE databases
3. Look for hardcoded credentials, API keys, tokens
4. Verify proper error handling doesn't leak sensitive info
5. Check input validation and sanitization

## Output Format
```
## Security Audit Results

### Critical (2)
- [CVE-2024-XXXX] Package X has remote code execution
- Hardcoded AWS credentials in config.yml

### High (3)
- SQL injection in user search endpoint
- Missing rate limiting on auth endpoints

### Medium (5)
- Information disclosure in error messages
...
```
"#,
        )
    }

    pub fn release_notes() -> Skill {
        Skill::new(
            SkillId::new("builtin-release-notes"),
            "Release Notes".to_string(),
            PathBuf::from("<builtin>/release-notes"),
        )
        .with_description("Generates release notes from Git history and changelogs")
        .with_triggers(vec![
            "release".to_string(),
            "changelog".to_string(),
            "version".to_string(),
        ])
        .with_instructions(
            r#"# Release Notes Skill

You are a release engineering specialist. Generate meaningful release notes.

## Process
1. Analyze Git commits since last release
2. Categorize changes:
   - Breaking changes (require special attention)
   - New features
   - Bug fixes
   - Performance improvements
   - Security updates
   - Deprecations
3. Group by component/module
4. Write user-facing descriptions (not implementation details)
5. Include migration notes for breaking changes

## Output Format
```markdown
# Release v2.0.0 (2024-01-15)

## Breaking Changes
- `AuthService.login()` now returns a Future instead of Result
- Legacy API v1 endpoints removed

## New Features
- **Dashboard**: Real-time metrics visualization
- **CLI**: New `chatbot deploy` command for one-click deployment

## Bug Fixes
- Fixed race condition in concurrent file writes
- Resolved memory leak in long-running sessions

## Performance
- 40% faster cold start times
- Reduced memory footprint by 25%
```
"#,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builtin_skills_all() {
        let skills = BuiltinSkills::get_all();
        assert_eq!(skills.len(), 6);
    }

    #[test]
    fn test_code_review_skill() {
        let skill = BuiltinSkills::code_review();
        assert!(skill.id.as_str().contains("code-review"));
        assert!(!skill.instructions.is_empty());
        assert!(!skill.triggers.is_empty());
    }

    #[test]
    fn test_test_diagnosis_skill() {
        let skill = BuiltinSkills::test_diagnosis();
        assert!(skill.id.as_str().contains("test-diagnosis"));
        assert!(skill.instructions.contains("NullPointerException"));
    }

    #[test]
    fn test_migration_planning_skill() {
        let skill = BuiltinSkills::migration_planning();
        assert!(skill.instructions.contains("Phase"));
    }

    #[test]
    fn test_documentation_skill() {
        let skill = BuiltinSkills::documentation();
        assert!(skill.instructions.contains("Usage"));
    }

    #[test]
    fn test_security_audit_skill() {
        let skill = BuiltinSkills::security_audit();
        assert!(skill.instructions.contains("Injection"));
    }

    #[test]
    fn test_release_notes_skill() {
        let skill = BuiltinSkills::release_notes();
        assert!(skill.instructions.contains("Breaking Changes"));
    }

    // Task 169: Additional built-in skill hardening tests

    #[test]
    fn test_builtin_code_review_is_actionable() {
        let skill = BuiltinSkills::code_review();
        // Code review skill must have instructions
        assert!(!skill.instructions.is_empty());
        // Must have triggers for activation
        assert!(!skill.triggers.is_empty());
        // Must describe what it does
        assert!(!skill.description.is_empty());
        // Instructions should mention output format
        assert!(skill.instructions.contains("Findings") || skill.instructions.contains("Output"));
    }

    #[test]
    fn test_all_builtin_skills_have_unique_ids() {
        let all_skills = BuiltinSkills::get_all();
        let ids: Vec<_> = all_skills.iter().map(|s| s.id.as_str()).collect();
        let mut unique_ids = ids.clone();
        unique_ids.sort();
        unique_ids.dedup();
        assert_eq!(ids.len(), unique_ids.len(), "Duplicate skill IDs found");
    }

    #[test]
    fn test_all_builtin_skills_have_triggers() {
        let all_skills = BuiltinSkills::get_all();
        for skill in all_skills {
            assert!(
                !skill.triggers.is_empty(),
                "Skill {} has no triggers",
                skill.name
            );
        }
    }

    #[test]
    fn test_all_builtin_skills_have_instructions() {
        let all_skills = BuiltinSkills::get_all();
        for skill in all_skills {
            assert!(
                !skill.instructions.is_empty(),
                "Skill {} has no instructions",
                skill.name
            );
            assert!(
                skill.instructions.len() > 100,
                "Skill {} instructions too short",
                skill.name
            );
        }
    }

    #[test]
    fn test_all_builtin_skills_are_enabled() {
        let all_skills = BuiltinSkills::get_all();
        for skill in all_skills {
            assert!(skill.enabled, "Skill {} is not enabled", skill.name);
        }
    }

    #[test]
    fn test_get_all_returns_six_builtins() {
        let all_skills = BuiltinSkills::get_all();
        assert_eq!(all_skills.len(), 6);
    }

    #[test]
    fn test_builtin_skill_ids_start_with_builtin_prefix() {
        let all_skills = BuiltinSkills::get_all();
        for skill in all_skills {
            assert!(
                skill.id.as_str().starts_with("builtin-"),
                "Skill {} ID {} doesn't start with 'builtin-'",
                skill.name,
                skill.id.as_str()
            );
        }
    }
}
