#!/bin/bash
# Plan workflow example
# Usage: ./examples/06-plan-workflow.sh "task description"

set -e

TASK="${1:-Add user authentication to the application}"

echo "=== Plan Workflow ==="
echo "Task: $TASK"
echo ""

# Check config
if [ ! -f ".chatbot/config.toml" ]; then
    echo "Setting up MiniMax config..."
    ./target/debug/chatbot config minimax
fi

export MINIMAX_API_KEY="${MINIMAX_API_KEY:-}"

if [ -z "$MINIMAX_API_KEY" ]; then
    echo "ERROR: MINIMAX_API_KEY not set"
    exit 1
fi

# Run plan command
./target/debug/chatbot plan "$TASK"