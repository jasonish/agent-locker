#!/bin/bash
# Bubblewrap-based agent wrapper
# Restricts write access to current working directory only

set -e

print_help() {
    echo "Usage: $0 [-C <directory>] <command> [args...]"
    echo "       $0 [-C <directory>] opencode [command] [args...]"
    echo "       $0 [-C <directory>] claude [args...]"
    echo "       $0 [-C <directory>] codex [args...]"
    echo "Runs command with write access restricted to current directory"
    echo
    echo "Options:"
    echo "  -C <directory>  Use <directory> as context directory with write access"
    echo "                  (instead of current directory)"
    echo "  -h, --help      Show this help message"
    echo
    echo "Special modes:"
    echo "  opencode - Also allow writes to ~/.opencode, ~/.local/share/opencode,"
    echo "             and ~/.cache/opencode"
    echo "             If no command specified, runs 'opencode'"
    echo "  claude   - Runs 'claude --dangerously-skip-permissions' with remaining args"
    echo "             Also allows writes to home directory (~)"
    echo "  codex    - Runs 'codex --dangerously-bypass-approvals-and-sandbox'"
    echo "             with remaining args"
    echo "             Also allows writes to ~/.codex"
}

if [ $# -eq 0 ]; then
    print_help
    exit 1
fi

# Check for help flag
if [ "$1" = "-h" ] || [ "$1" = "--help" ]; then
    print_help
    exit 0
fi

# Check for -C option
CONTEXT_DIR=""
if [ "$1" = "-C" ]; then
    if [ $# -lt 3 ]; then
        echo "Error: -C requires a directory argument and a command" >&2
        exit 1
    fi
    # Resolve to absolute path
    CONTEXT_DIR="$(realpath "$2")" || exit 1
    shift 2
fi

# Get absolute path of current working directory
CWD="$(pwd)"

# Determine which directory gets write access
if [ -n "$CONTEXT_DIR" ]; then
    WRITE_DIR="$CONTEXT_DIR"
else
    WRITE_DIR="$CWD"
fi

# Check if this is a Git worktree and get the real .git directory
REAL_GIT_DIR=""
if [ -f "$WRITE_DIR/.git" ]; then
    # .git is a file, not a directory - this is a worktree
    # Read the file to get the real git directory path
    GITDIR_LINE=$(head -n 1 "$WRITE_DIR/.git")
    if [[ "$GITDIR_LINE" =~ ^gitdir:\ (.+)$ ]]; then
        WORKTREE_PATH="${BASH_REMATCH[1]}"
        # Extract the parent of the worktrees directory
        # Path format: /repo/.git/worktrees/name
        # We want: /repo/.git
        if [[ "$WORKTREE_PATH" =~ ^(.+)/worktrees/[^/]+$ ]]; then
            REAL_GIT_DIR="${BASH_REMATCH[1]}"
            echo "Detected Git worktree: adding write access to $REAL_GIT_DIR" >&2
        fi
    fi
fi

# Check for special mode
IS_OPENCODE=0
IS_CLAUDE=0
IS_CODEX=0
if [ "$1" = "opencode" ]; then
    IS_OPENCODE=1
    shift
    # If no additional command provided, run 'opencode'
    if [ $# -eq 0 ]; then
        set -- opencode
    fi
elif [ "$1" = "claude" ]; then
    IS_CLAUDE=1
    shift
    # Build command: claude --dangerously-skip-permissions [remaining args]
    set -- claude --dangerously-skip-permissions "$@"
elif [ "$1" = "codex" ]; then
    IS_CODEX=1
    shift
    # Build command: codex --dangerously-bypass-approvals-and-sandbox [remaining args]
    set -- codex --dangerously-bypass-approvals-and-sandbox "$@"
fi

# Build bwrap command
BWRAP_CMD=(
    bwrap
    --ro-bind / /
    --dev-bind /dev /dev
    --bind "$WRITE_DIR" "$WRITE_DIR"
    --bind /tmp /tmp
    --bind "/run/user/$(id -u)" "/run/user/$(id -u)"
    --proc /proc
    --tmpfs /var/tmp
    --tmpfs "$HOME/.cache"
)

# If this is a Git worktree, add bind mount for the real .git directory
if [ -n "$REAL_GIT_DIR" ] && [ -d "$REAL_GIT_DIR" ]; then
    BWRAP_CMD+=(--bind "$REAL_GIT_DIR" "$REAL_GIT_DIR")
fi

# If opencode mode, allow write access to opencode directories
if [ "$IS_OPENCODE" -eq 1 ]; then
    OPENCODE_DIR="$HOME/.opencode"
    OPENCODE_DATA_DIR="$HOME/.local/share/opencode"
    OPENCODE_CACHE_DIR="$HOME/.cache/opencode"

    # Create directories if they don't exist
    mkdir -p "$OPENCODE_DIR"
    mkdir -p "$OPENCODE_DATA_DIR"
    mkdir -p "$OPENCODE_CACHE_DIR"

    BWRAP_CMD+=(--bind "$OPENCODE_DIR" "$OPENCODE_DIR")
    BWRAP_CMD+=(--bind "$OPENCODE_DATA_DIR" "$OPENCODE_DATA_DIR")
    BWRAP_CMD+=(--bind "$OPENCODE_CACHE_DIR" "$OPENCODE_CACHE_DIR")
fi

# If claude mode, allow write access to home directory
# Note: Bubblewrap requires per-file binds, but claude needs ~/.claude.json
# and potentially other files, so we grant access to the entire home directory
if [ "$IS_CLAUDE" -eq 1 ]; then
    BWRAP_CMD+=(--bind "$HOME" "$HOME")
fi

# If codex mode, allow write access to ~/.codex
if [ "$IS_CODEX" -eq 1 ]; then
    CODEX_DIR="$HOME/.codex"
    mkdir -p "$CODEX_DIR"
    BWRAP_CMD+=(--bind "$CODEX_DIR" "$CODEX_DIR")
fi

BWRAP_CMD+=(
    --unshare-user-try
    --unshare-ipc
    --unshare-uts
    --unshare-cgroup-try
    --die-with-parent
    "$@"
)

# Execute bubblewrap
exec "${BWRAP_CMD[@]}"
