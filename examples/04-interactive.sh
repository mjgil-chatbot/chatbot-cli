#!/bin/bash
# Interactive mode example
# Usage: ./examples/04-interactive.sh

echo "=== Interactive Mode ==="
echo ""
echo "Starting chatbot in interactive mode..."
echo "Type your prompts and press Enter. Press Ctrl+D to exit."
echo ""

# Ensure config exists
if [ ! -f ".chatbot/config.toml" ]; then
    echo "Setting up MiniMax config first..."
    ./target/debug/chatbot config minimax
    echo ""
fi

# Run chatbot without arguments for interactive mode
# Note: MINIMAX_API_KEY must be set in environment
export MINIMAX_API_KEY="${MINIMAX_API_KEY:-}"

if [ -z "$MINIMAX_API_KEY" ]; then
    echo "ERROR: MINIMAX_API_KEY not set"
    exit 1
fi

./target/debug/chatbot