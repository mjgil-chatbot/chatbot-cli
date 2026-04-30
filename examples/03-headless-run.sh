#!/bin/bash
# Run chatbot with a one-shot prompt (headless/CI mode)
# Usage: ./examples/03-headless-run.sh "your prompt here"

set -e

PROMPT="${1:-Say hello and tell me your model name}"

echo "=== Headless Run ==="
echo "Prompt: $PROMPT"
echo ""

# Ensure config is set up
if [ ! -f ".chatbot/config.toml" ]; then
    echo "Setting up MiniMax config first..."
    ./target/debug/chatbot config minimax
fi

# Run with stream-json output
export MINIMAX_API_KEY="${MINIMAX_API_KEY:-}"

if [ -z "$MINIMAX_API_KEY" ]; then
    echo "ERROR: MINIMAX_API_KEY not set"
    exit 1
fi

./target/debug/chatbot run "$PROMPT" 2>/dev/null | grep -o '"result":"[^"]*"' | head -1