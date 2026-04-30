# CI Integration

Use chatbot-cli in automated environments with confidence.

## GitHub Actions

### Setup Action

```yaml
- uses: chatbot-cli/chatbot-cli@v1
  with:
    version: latest  # or specific version

- name: Run Chatbot Review
  run: |
    chatbot review --uncommitted --format github-comment
```

### Full Workflow Example

```yaml
name: Code Review

on: [pull_request]

jobs:
  review:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0

      - uses: chatbot-cli/chatbot-cli@v1

      - name: Run Security Review
        run: |
          chatbot review --uncommitted --format sarif > review.sarif
        env:
          OPENAI_API_KEY: ${{ secrets.OPENAI_API_KEY }}

      - name: Upload SARIF
        uses: github/codeql-action/upload-sarif@v2
        with:
          sarif_file: review.sarif
```

## GitLab CI

```yaml
review:
  image: chatbot-cli:latest
  script:
    - chatbot run "Review changes" --ci-policy fail-on-approval-needed
  variables:
    OPENAI_API_KEY: $OPENAI_API_KEY
```

## CircleCI

```yaml
review:
  docker:
    - image: chatbot-cli/chatbot:latest
  steps:
    - checkout
    - run:
        name: Review PR
        command: chatbot review --pr-number $CI_PR_NUMBER --format json
```

## Jenkins

```groovy
pipeline {
    agent any
    stages {
        stage('Review') {
            steps {
                sh 'chatbot review --uncommitted --format markdown'
            }
        }
    }
}
```

## Headless Mode

Use `chatbot run` for CI tasks:

```bash
chatbot run \
  --ci-policy deny-by-default \
  --output stream-json \
  "Fix failing tests in src/test/"
```

## CI Policies

| Policy | Behavior |
|--------|----------|
| `deny-by-default` | Only read-only operations allowed |
| `allow-read-only` | Read operations allowed, writes require approval |
| `allow-workspace-write` | Writes within workspace allowed |
| `fail-on-approval-needed` | Exit code 3 if approval would be needed |

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | Model failure |
| 2 | Tool failure |
| 3 | Approval needed (in CI mode) |
| 4 | Policy denied |
| 5 | Invalid configuration |
| 6 | Timeout |
| 9 | Doctor check failed |

## Quality Gates

All releases must pass the following **release-blocking quality gates**:

1. **Formatting**: `cargo fmt -- --check` – code must be formatted.
2. **Compilation**: `cargo check --workspace` – entire workspace must compile.
3. **Tests**: `cargo test --workspace --all-targets` – all tests must pass.
4. **Lints**: `cargo clippy --workspace --all-targets -- -D warnings` – no warnings allowed.
5. **Documentation**: `cargo doc --workspace --no-deps` – docs must build.
6. **No Ignored Tests**: No test may be marked `#[ignore]` in release builds.

These gates are enforced in CI pipelines. Locally, you can run the provided smoke test script:

```bash
./scripts/ci_smoke_test.sh
```

The script exits with non-zero status on any failure and prints the offending `#[ignore]` locations if found. Ensure all tests are enabled for release; `#[ignore]` attributes must be removed or conditionally compiled out for release builds.

### Failure Policy

If any gate fails, the release is blocked. Fix the underlying issue and re-run the gates. For ignored tests, either implement the test, remove it, or guard the `#[ignore]` with a cfg attribute that excludes it in release CI.

## Automation Scripts

Use the read-only release checks to validate the public source with locked
dependencies. Keep hosted publication credentials and publishing jobs in the
separately approved product release workflow. Test integrations with local
provider fixtures before enabling provider-specific CI.

## Environment Variables

Set provider keys in CI:

```yaml
env:
  OPENAI_API_KEY: ${{ secrets.OPENAI_API_KEY }}
  ANTHROPIC_API_KEY: ${{ secrets.ANTHROPIC_API_KEY }}
```