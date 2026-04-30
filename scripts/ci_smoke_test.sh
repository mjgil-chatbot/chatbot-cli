#!/usr/bin/env bash
# CI smoke test script — runs all release-blocking quality gates locally.
# Fails if any gate fails or if ignored tests are present.

set -euo pipefail

echo "=== chatbot-cli quality gates ==="
echo ""

# 1. Format check
echo "→ cargo fmt -- --check"
cargo fmt -- --check
echo ""

# 2. Compile check
echo "→ cargo check --locked --release --workspace"
cargo check --locked --release --workspace
echo ""

# 3. Test suite
echo "→ cargo test --locked --release --workspace --all-targets"
cargo test --locked --release --workspace --all-targets
echo ""

# 4. Clippy lints (deny warnings)
echo "→ cargo clippy --locked --release --workspace --all-targets -- -D warnings"
cargo clippy --locked --release --workspace --all-targets -- -D warnings
echo ""

# 5. Documentation build
echo "→ cargo doc --locked --release --workspace --no-deps"
cargo doc --locked --release --workspace --no-deps
echo ""

# 6. Ensure no ignored tests (release-critical)
echo "→ Checking for #[ignore] attributes in test code..."
if git rev-parse --is-inside-work-tree > /dev/null 2>&1; then
  IGNORED=$(git grep -nE "#\[ignore\]" -- '*.rs' src/ tests/ crates/ || true)
else
  IGNORED=$(grep -rnE "#\[ignore\]" --include="*.rs" src/ tests/ crates/ 2>/dev/null || true)
fi

if [[ -n "$IGNORED" ]]; then
  echo "Error: Found tests marked with #[ignore]. These must be removed or enabled for release."
  echo "$IGNORED"
  exit 1
fi

echo ""
echo "✅ All quality gates passed."