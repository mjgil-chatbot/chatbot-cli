# Chatbot CLI Examples

This directory contains working examples for the chatbot-cli tool.

## Prerequisites

1. **Build the CLI:**
   ```bash
   cargo build -p chatbot-cli --no-default-features
   ```

2. **Set up your API key:**
   ```bash
   export MINIMAX_API_KEY="your-api-key-here"
   ```

## Examples

### 01-quick-test.sh
Quick verification test to ensure the CLI is working.
```bash
./examples/01-quick-test.sh
```

### 02-setup-minimax.sh
Configure the MiniMax provider for use with the CLI.
```bash
./examples/02-setup-minimax.sh
```

### 03-headless-run.sh
Run a one-shot prompt in headless/CI mode.
```bash
./examples/03-headless-run.sh "Your prompt here"
```

### 04-interactive.sh
Start interactive mode (TUI).
```bash
./examples/04-interactive.sh
```

### 05-code-review.sh
Run a code review on changes.
```bash
./examples/05-code-review.sh
```

### 06-plan-workflow.sh
Generate a plan for a task.
```bash
./examples/06-plan-workflow.sh "Add OAuth login"
```

### 07-doctor.sh
Check system prerequisites and configuration.
```bash
./examples/07-doctor.sh
```

## Running All Examples

```bash
# Set API key once
export MINIMAX_API_KEY="your-key"

# Run each example
for ex in examples/*.sh; do
    echo "Running: $ex"
    bash "$ex"
    echo ""
done
```

## Configuration

The CLI loads configuration from:
- Global: `~/.chatbot-cli/chatbot-cli/config.toml`
- Project: `.chatbot/config.toml` (local, gitignored)

Use `chatbot config minimax` to set up MiniMax provider in the project config.