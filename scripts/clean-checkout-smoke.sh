#!/bin/bash
set -euo pipefail

echo "Running clean checkout smoke test..."
checkout_root=$(mktemp -d)
trap 'rm -rf -- "$checkout_root"' EXIT
git clone --quiet . "$checkout_root/checkout"
cd "$checkout_root/checkout"

cargo metadata --locked --offline --no-deps --format-version 1 >/dev/null
if git grep -l -E '/(home|Users)/[^/[:space:]]+/(git|workspaces|Desktop|Documents)/' -- '*.rs'; then
    echo "WARNING: Found potential local-only assumptions in source code"
fi
echo "Clean checkout smoke test completed successfully!"
