#!/bin/bash
# Quality gate smoke test - fast regression check for documented quality gates
# Exits 0 if all gates pass, non-zero if any regresses.
# This script is designed to be fast enough for pre-commit hooks and CI smoke.

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

GATES=0
FAILED=0

log_gate() {
    echo -e "${YELLOW}[GATE]${NC} $1"
    GATES=$((GATES + 1))
}

log_pass() {
    echo -e "${GREEN}[PASS]${NC} $1"
}

log_fail() {
    echo -e "${RED}[FAIL]${NC} $1"
    FAILED=$((FAILED + 1))
}

echo "=== Quality Gate Smoke Test ==="
echo ""

# Gate 1: fmt
log_gate "cargo fmt -- --check"
if cargo fmt -- --check >/dev/null 2>&1; then
    log_pass "fmt OK"
else
    log_fail "fmt failed - run 'cargo fmt' to fix"
fi
echo ""

# Gate 2: clippy
log_gate "cargo clippy --locked --release --workspace --all-targets -- -D warnings"
if cargo clippy --locked --release --workspace --all-targets -- -D warnings >/dev/null 2>&1; then
    log_pass "clippy OK"
else
    log_fail "clippy failed - fix warnings before committing"
fi
echo ""

# Gate 3: test (release mode is faster for CI)
log_gate "cargo test --locked --release --workspace"
if cargo test --locked --release --workspace >/dev/null 2>&1; then
    log_pass "tests OK"
else
    log_fail "tests failed - fix failing tests before committing"
fi
echo ""

# Summary
echo "=== Results ==="
echo -e "Gates checked: ${GATES}"
echo -e "Passed: ${GREEN}$((GATES - FAILED))${NC}"
echo -e "Failed: ${RED}${FAILED}${NC}"
echo ""

if [ "$FAILED" -eq 0 ]; then
    echo -e "${GREEN}All quality gates passed${NC}"
    exit 0
else
    echo -e "${RED}Quality gate(s) failed${NC}"
    exit 1
fi
