#!/bin/bash
# Run a code review on uncommitted changes
# Usage: ./examples/05-code-review.sh

set -e

echo "=== Code Review Example ==="
echo ""

# Check for uncommitted changes
if [ -z "$(git status --porcelain)" ]; then
    echo "No uncommitted changes found. Creating sample diff for demo..."

    # Create a sample file with issues for demonstration
    mkdir -p /tmp/chatbot-demo
    cat > /tmp/chatbot-demo/sample.rs << 'EOF'
fn unsafe_function() {
    // TODO: This is insecure - remove before production
    let cmd = "rm -rf /";
    std::process::Command::new(cmd).spawn().unwrap();
}

fn inefficient_code(items: &[i32]) {
    // This loop is O(n²) - should use hash map
    for item in items {
        for other in items {
            if item == other {
                println!("Found: {}", item);
            }
        }
    }
}
EOF

    echo "Created sample file at /tmp/chatbot-demo/sample.rs"
    echo ""
    echo "Run code review on it with:"
    echo "  chatbot 'Review this code for security and performance issues:'"
else
    echo "Running code review on uncommitted changes..."
    ./target/debug/chatbot review --uncommitted
fi