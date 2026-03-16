# Agent Wrapper Tools

Filesystem sandboxing tools that restrict write access to specific directories while allowing full read and execute access to the entire system.

## Files

- `landlock-agent.c` - Landlock-based wrapper (requires kernel 5.13+)
- `bwrap-agent.sh` - Bubblewrap-based wrapper (requires bubblewrap package)
- `install.sh` - Installation script

## Installation

```bash
./install.sh
```

This will:
1. Compile `landlock-agent`
2. Install both tools to `~/.local/bin`
3. Make them executable

## Usage

### Basic Mode
Restricts writes to current working directory only:

```bash
landlock-agent <command> [args...]
bwrap-agent.sh <command> [args...]
```

### OpenCode Mode
Allows writes to current directory + OpenCode directories:

```bash
landlock-agent opencode [command] [args...]
bwrap-agent.sh opencode [command] [args...]
```

If no command is specified after `opencode`, it will run the `opencode` command.

In `opencode` mode, the following directories are also writable:
- `~/.opencode`
- `~/.local/share/opencode`
- `~/.cache/opencode`

### Claude Mode
Runs Claude Code CLI with home directory write access:

```bash
landlock-agent claude [args...]
bwrap-agent.sh claude [args...]
```

Automatically runs `claude --dangerously-skip-permissions` with the provided arguments.

In `claude` mode, the entire home directory (`~`) is writable. This is necessary because Claude writes configuration files like `~/.claude.json` directly in the home directory, and Landlock only supports directory-level sandboxing (not per-file rules).

### Codex Mode
Runs Codex CLI with `dangerously-bypass-approvals-and-sandbox` enabled:

```bash
landlock-agent codex [args...]
bwrap-agent.sh codex [args...]
```

Automatically runs `codex --dangerously-bypass-approvals-and-sandbox` with the provided arguments.

In `codex` mode, `~/.codex` is writable for Codex configuration, history, sessions, and logs.

## Examples

```bash
# Run a script with limited write access
landlock-agent python untrusted-script.py

# Run npm install (writes only to current directory)
landlock-agent npm install

# Run OpenCode with proper permissions
landlock-agent opencode

# Run OpenCode with a specific path
landlock-agent opencode /path/to/project

# Run Claude Code CLI with home directory access
landlock-agent claude

# Run Claude with specific options
landlock-agent claude --model sonnet

# Run Codex CLI with approvals and sandbox bypassed
landlock-agent codex

# Run Codex with specific options
landlock-agent codex --model o3

# Use bubblewrap version
bwrap-agent.sh opencode
bwrap-agent.sh claude
bwrap-agent.sh codex
```

## Permissions

Both tools provide:
- ✓ Read access to entire filesystem
- ✓ Execute access to all binaries
- ✓ Write access to current working directory
- ✗ Write access blocked everywhere else

In `opencode` mode, additionally:
- ✓ Write access to `~/.opencode`
- ✓ Write access to `~/.local/share/opencode`
- ✓ Write access to `~/.cache/opencode`

In `claude` mode, additionally:
- ✓ Write access to home directory (`~`)

In `codex` mode, additionally:
- ✓ Write access to `~/.codex`

## Choosing Between Tools

**Use landlock-agent:**
- Fastest (5x faster than bubblewrap)
- No external dependencies after compilation
- Modern kernel-native solution

**Use bwrap-agent.sh:**
- Works on older kernels
- More flexible if you need to customize
- Can be modified without recompiling
