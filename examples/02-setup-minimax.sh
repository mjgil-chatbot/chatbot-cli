#!/bin/bash
# Setup MiniMax provider configuration
# Usage: ./examples/02-setup-minimax.sh

set -e

echo "=== Setting up MiniMax Provider ==="
echo ""

# Check if MINIMAX_API_KEY is set
if [ -z "$MINIMAX_API_KEY" ]; then
    echo "ERROR: MINIMAX_API_KEY environment variable not set"
    echo "Please set it with: export MINIMAX_API_KEY='your-api-key'"
    exit 1
fi

echo "Using API key: ${MINIMAX_API_KEY:0:20}..."
echo ""

# Run the config minimax command
./target/debug/chatbot config minimax

echo ""
echo "Configuration saved to .chatbot/config.toml"
echo ""
echo "To verify, run:"
echo "  cat .chatbot/config.toml"