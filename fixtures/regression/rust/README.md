# Rust Regression Fixture

This is a regression test fixture for evaluating chatbot-cli on Rust projects.

## Structure

- `src/` - Rust source files
- `tests/` - Rust test files

## Common Issues to Test

1. Borrow checker violations
2. Lifetime issues
3. Async trait implementation
4. Macro expansion errors

## Setup

```bash
cargo build
cargo test
cargo clippy
```