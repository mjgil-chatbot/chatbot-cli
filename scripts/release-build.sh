#!/bin/bash
set -euo pipefail

PLATFORM="${1:-}"
VERSION="${VERSION:-1.0.0}"
TARGET_DIR="target/release"

if [ -z "$PLATFORM" ]; then
    echo "Usage: $0 <platform> [version]"
    echo "Platforms: linux-x86_64, macos-x86_64, macos-arm64, windows-x86_64"
    exit 1
fi

case "$PLATFORM" in
    linux-x86_64)
        TARGET="x86_64-unknown-linux-gnu"
        EXT=""
        ;;
    macos-x86_64)
        TARGET="x86_64-apple-darwin"
        EXT=""
        ;;
    macos-arm64)
        TARGET="aarch64-apple-darwin"
        EXT=""
        ;;
    windows-x86_64)
        TARGET="x86_64-pc-windows-msvc"
        EXT=".exe"
        ;;
    *)
        echo "Unknown platform: $PLATFORM"
        exit 1
        ;;
esac

echo "Building chatbot-cli for $PLATFORM (target: $TARGET)"

cargo build --release --locked --target "$TARGET" --package chatbot-cli

INPUT_BIN="$TARGET_DIR/$TARGET/chatbot$EXT"
OUTPUT_DIR="$TARGET_DIR/artifacts/$PLATFORM"
mkdir -p "$OUTPUT_DIR"

OUTPUT_BIN="$OUTPUT_DIR/chatbot$EXT"
cp "$INPUT_BIN" "$OUTPUT_BIN"

if [ "$PLATFORM" = "windows-x86_64" ]; then
    echo "Creating Windows zip..."
    cd "$OUTPUT_DIR"
    powershell -Command "Compress-Archive -Path 'chatbot.exe' -DestinationPath 'chatbot-windows-x86_64.zip' -Force"
    cd - > /dev/null
else
    echo "Creating tarball..."
    cd "$OUTPUT_DIR"
    tar -czvf "chatbot-${PLATFORM}.tar.gz" "chatbot$EXT"
    cd - > /dev/null
fi

if command -v sha256sum &> /dev/null; then
    echo "Computing SHA256 checksums..."
    cd "$OUTPUT_DIR"
    sha256sum "chatbot$EXT" | awk '{print $1}' > "chatbot${EXT}.sha256"
    if [ -f "chatbot-${PLATFORM}.tar.gz" ]; then
        sha256sum "chatbot-${PLATFORM}.tar.gz" | awk '{print $1}' > "chatbot-${PLATFORM}.tar.gz.sha256"
    elif [ -f "chatbot-windows-x86_64.zip" ]; then
        sha256sum "chatbot-windows-x86_64.zip" | awk '{print $1}' > "chatbot-windows-x86_64.zip.sha256"
    fi
    cd - > /dev/null
fi

echo "Build artifacts in $OUTPUT_DIR:"
ls -la "$OUTPUT_DIR"
echo "Done!"