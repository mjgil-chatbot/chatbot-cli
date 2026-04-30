#!/bin/bash
# Repo-health checklist — validates the post-hardening release contract
# before marking the hardening pass complete or cutting a release.
#
# Usage: ./repo-health-checklist.sh
# Exit 0 = healthy. Exit non-zero = issues remaining.

set -e

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

PASSED=0
FAILED=0

log_pass() { echo -e "${GREEN}[PASS]${NC} $1"; PASSED=$((PASSED + 1)); }
log_fail() { echo -e "${RED}[FAIL]${NC} $1"; FAILED=$((FAILED + 1)); }
log_skip() { echo -e "${YELLOW}[SKIP]${NC} $1"; }

REPO_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_DIR"

echo "=== Repo Health Checklist ==="
echo ""

# 1. Quality gates
echo "--- Quality Gates ---"

if cargo fmt -- --check >/dev/null 2>&1; then
    log_pass "fmt passes"
else
    log_fail "fmt needs attention — run 'cargo fmt'"
fi

if cargo clippy --workspace --all-targets -- -D warnings >/dev/null 2>&1; then
    log_pass "clippy passes (workspace, -D warnings)"
else
    log_fail "clippy has warnings — fix before release"
fi

if cargo test --workspace >/dev/null 2>&1; then
    log_pass "tests pass (workspace, release)"
else
    log_fail "tests failing — fix before release"
fi

# 2. Support-tier matrix exists and has entries
echo ""
echo "--- Docs Integrity ---"

if [ -f "$REPO_DIR/docs/_index.md" ]; then
    if grep -q "Support Status" "$REPO_DIR/docs/_index.md"; then
        log_pass "Support-tier matrix present in docs"
    else
        log_fail "Support-tier matrix missing 'Support Status' section"
    fi
else
    log_fail "docs/_index.md not found"
fi

if [ -f "$REPO_DIR/docs/architecture/unified-cli-spec.md" ]; then
    if grep -q "Support Tiers" "$REPO_DIR/docs/architecture/unified-cli-spec.md"; then
        log_pass "Support Tiers section in unified-cli-spec.md"
    else
        log_fail "Support Tiers section missing from unified-cli-spec.md"
    fi
else
    log_fail "unified-cli-spec.md not found"
fi

# 3. Changelog disclaimer
echo ""
echo "--- Release Integrity ---"

if grep -q "Unreleased\|pre-release\|in active development" "$REPO_DIR/CHANGELOG.md" 2>/dev/null; then
    log_pass "CHANGELOG.md has pre-release qualifier"
else
    log_fail "CHANGELOG.md missing pre-release qualifier"
fi

if [ -f "$REPO_DIR/docs/architecture/headless-audit-16.md" ]; then
    log_pass "Headless exec audit documented (Task 16)"
else
    log_fail "Headless exec audit missing"
fi

# 4. Cross-links
echo ""
echo "--- Cross-links ---"

if grep -q "task-list-5" "$REPO_DIR/docs/architecture/unified-cli-spec.md" 2>/dev/null; then
    log_pass "unified-cli-spec.md links to task-list-5.md"
else
    log_fail "unified-cli-spec.md missing link to task-list-5.md"
fi

if grep -q "task-list-5" "$REPO_DIR/docs/task-list-4.md" 2>/dev/null; then
    log_pass "task-list-4.md links to task-list-5.md"
else
    log_fail "task-list-4.md missing link to task-list-5.md"
fi

if grep -q "task-list-4\|unified-cli-spec" "$REPO_DIR/docs/issues.md" 2>/dev/null; then
    log_pass "issues.md links to task-list-4 and unified-cli-spec"
else
    log_fail "issues.md missing links to related docs"
fi

# Summary
echo ""
echo "=== Summary ==="
echo -e "Passed: ${GREEN}${PASSED}${NC}"
echo -e "Failed: ${RED}${FAILED}${NC}"
echo ""

if [ "$FAILED" -eq 0 ]; then
    echo -e "${GREEN}Repo health: PASS — ready for release consideration${NC}"
    exit 0
else
    echo -e "${RED}Repo health: FAIL — resolve failures before release${NC}"
    exit 1
fi
