#!/bin/bash
# Quick test to verify the chatbot CLI is working
# Usage: ./examples/01-quick-test.sh

set -e

echo "=== Chatbot CLI Quick Test ==="
echo ""

# Check if MINIMAX_API_KEY is set
if [ -z "$MINIMAX_API_KEY" ]; then
    echo "ERROR: MINIMAX_API_KEY environment variable not set"
    echo "Please set it with: export MINIMAX_API_KEY='your-api-key'"
    exit 1
fi

# Quick echo test
echo "Testing simple prompt..."
RESPONSE=$(./target/debug/chatbot run "Say 'Hello, Chatbot CLI works!' in exactly those words" 2>/dev/null | grep -o '"result":"[^"]*"' | head -1)

if [ -n "$RESPONSE" ]; then
    echo "SUCCESS: $RESPONSE"
else
    echo "ERROR: No response received"
    exit 1
fi

echo ""
echo "=== Test Complete ==="