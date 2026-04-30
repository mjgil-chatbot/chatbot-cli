#!/bin/bash
# File-size guardrail script for Rust source files
# Fails if any .rs file exceeds the warning (750) or failure (800) threshold

set -e

THRESHOLD_WARN=750
THRESHOLD_FAIL=800

echo "Checking Rust source file sizes..."
echo "Warning threshold: $THRESHOLD_WARN lines"
echo "Failure threshold: $THRESHOLD_FAIL lines"
echo ""

FOUND_ISSUES=0

while IFS= read -r file; do
    lines=$(wc -l < "$file")
    rel_path="${file#./}"

    if [ "$lines" -ge "$THRESHOLD_FAIL" ]; then
        echo "FAIL: $rel_path has $lines lines (exceeds $THRESHOLD_FAIL)"
        FOUND_ISSUES=1
    elif [ "$lines" -ge "$THRESHOLD_WARN" ]; then
        echo "WARN: $rel_path has $lines lines (approaching $THRESHOLD_FAIL threshold)"
    fi
done < <(find . -name "*.rs" -type f \( -path "*/src/*" -o -name "lib.rs" -o -name "main.rs" \) | grep -v target)

echo ""
if [ "$FOUND_ISSUES" -eq 1 ]; then
    echo "ERROR: One or more files exceed the $THRESHOLD_FAIL line threshold"
    exit 1
else
    echo "All files within acceptable size limits"
    exit 0
fi