#!/bin/bash
# Install script for agent wrappers

set -e

INSTALL_DIR="${HOME}/.local/bin"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

echo "=== Agent Wrapper Installer ==="
echo

# Check for required tools
if ! command -v gcc &> /dev/null; then
    echo "Error: gcc not found. Please install gcc to build landlock-agent"
    exit 1
fi

if ! command -v bwrap &> /dev/null; then
    echo "Warning: bubblewrap (bwrap) not found."
    echo "bwrap-agent.sh will be installed but won't work without it."
    echo "Install with: sudo pacman -S bubblewrap"
    echo
fi

# Create install directory if it doesn't exist
mkdir -p "$INSTALL_DIR"

# Build landlock-agent
echo "Building landlock-agent..."
gcc -O2 -o "$SCRIPT_DIR/landlock-agent" "$SCRIPT_DIR/landlock-agent.c"
if [ $? -ne 0 ]; then
    echo "Error: Failed to compile landlock-agent"
    exit 1
fi
echo "✓ Built landlock-agent"

# Install landlock-agent
echo "Installing landlock-agent to $INSTALL_DIR..."
cp "$SCRIPT_DIR/landlock-agent" "$INSTALL_DIR/landlock-agent"
chmod +x "$INSTALL_DIR/landlock-agent"
echo "✓ Installed landlock-agent"

# Install bwrap-agent.sh
echo "Installing bwrap-agent.sh to $INSTALL_DIR..."
cp "$SCRIPT_DIR/bwrap-agent.sh" "$INSTALL_DIR/bwrap-agent.sh"
chmod +x "$INSTALL_DIR/bwrap-agent.sh"
echo "✓ Installed bwrap-agent.sh"

echo
echo "=== Installation Complete ==="
echo
echo "Installed to: $INSTALL_DIR"
echo "  - landlock-agent"
echo "  - bwrap-agent.sh"
echo

# Check if ~/.local/bin is in PATH
if [[ ":$PATH:" != *":$HOME/.local/bin:"* ]]; then
    echo "⚠ Warning: $INSTALL_DIR is not in your PATH"
    echo
    echo "Add this to your ~/.bashrc or ~/.zshrc:"
    echo "  export PATH=\"\$HOME/.local/bin:\$PATH\""
    echo
else
    echo "✓ $INSTALL_DIR is in your PATH"
fi

echo "Usage:"
echo "  landlock-agent <command> [args...]"
echo "  landlock-agent opencode <command> [args...]"
echo "  landlock-agent claude [args...]"
echo "  landlock-agent codex [args...]"
echo "  bwrap-agent.sh <command> [args...]"
echo "  bwrap-agent.sh opencode <command> [args...]"
echo "  bwrap-agent.sh claude [args...]"
echo "  bwrap-agent.sh codex [args...]"
echo
echo "Examples:"
echo "  landlock-agent python script.py"
echo "  landlock-agent opencode code /path/to/project"
echo "  landlock-agent codex --model o3"
echo "  bwrap-agent.sh npm install"
echo "  bwrap-agent.sh codex"
