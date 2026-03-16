# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

This repository contains filesystem sandboxing tools that restrict write access to specific directories while allowing full read and execute access to the entire system. There are two implementations:

1. **landlock-agent** - A C program using Linux Landlock LSM (kernel 5.13+)
2. **bwrap-agent.sh** - A shell script using bubblewrap (external dependency)

Both tools support special modes:
- `opencode` mode grants additional write permissions to `~/.opencode`, `~/.local/share/opencode`, and `~/.cache/opencode`
- `claude` mode grants write access to the home directory for Claude Code CLI
- `codex` mode grants write access to `~/.codex` for Codex CLI

Both tools also support the `-C <directory>` option to specify a context directory that gets write access (instead of the current working directory). The command still runs in the current directory, but writes are restricted to the context directory. This is useful for working in subdirectories while granting write access to parent directories:
- `landlock-agent -C .. claude` - Run Claude in current directory with write access to parent
- `landlock-agent -C /path/to/project opencode` - Run OpenCode with write access to a specific project

## Build and Installation

```bash
# Build landlock-agent
make

# Install both tools to ~/.local/bin
make install
# or
./install.sh

# Run tests
make test

# Clean build artifacts
make clean
```

## Testing Changes

After modifying the tools:

```bash
# Test basic write restriction
./landlock-agent touch test.txt        # Should work (CWD write)
./landlock-agent touch /tmp/test.txt   # Should fail (blocked)

# Test -C option
./landlock-agent -C .. sh -c 'pwd && touch ../test.txt'  # pwd shows CWD, writes to parent
./landlock-agent -C subdir touch subdir/file.txt         # Writes to subdirectory

# Test opencode mode
./landlock-agent opencode              # Should launch 'opencode' command
./landlock-agent opencode touch ~/.opencode/test.txt  # Should work
./landlock-agent opencode touch ~/.local/share/opencode/test.txt  # Should work
./landlock-agent -C .. opencode        # Launch opencode with write access to parent

# Test claude mode
./landlock-agent claude                # Should launch 'claude' command
./landlock-agent sh -c 'touch ~/test.txt'  # Should fail (no home write in regular mode)
./landlock-agent -C .. claude          # Launch claude with write access to parent

# Test codex mode
./landlock-agent codex                 # Should launch 'codex' command
./landlock-agent codex --help          # Should run codex with sandbox/approval bypass flag
./landlock-agent -C .. codex           # Launch codex with write access to parent project

# Test bwrap version
./bwrap-agent.sh touch test.txt        # Should work
./bwrap-agent.sh opencode              # Should launch 'opencode'
./bwrap-agent.sh claude                # Should launch 'claude'
./bwrap-agent.sh codex                 # Should launch 'codex'
./bwrap-agent.sh -C .. opencode        # Launch opencode with write access to parent
```

## Architecture

### landlock-agent.c

The Landlock implementation uses kernel syscalls to enforce filesystem restrictions:
- Uses `landlock_create_ruleset`, `landlock_add_rule`, and `landlock_restrict_self` syscalls
- Defines two access levels: `LL_FS_RO` (read-only) and `LL_FS_RW` (read-write)
- `-C <directory>` option: Specifies which directory gets write access (resolved to absolute path) without changing the current directory
- Special modes:
  - `opencode`: Adds write permissions to `~/.opencode`, `~/.local/share/opencode`, and `~/.cache/opencode`. If no command follows, executes "opencode" binary
  - `claude`: Grants write access to home directory (`~`) and executes `claude --dangerously-skip-permissions`
  - `codex`: Grants write access to `~/.codex` and executes `codex --dangerously-bypass-approvals-and-sandbox`
- Path expansion using `wordexp()` for tilde expansion
- **Note**: Landlock only supports directory-level rules, not per-file rules

### bwrap-agent.sh

The bubblewrap implementation uses namespace isolation:
- Creates read-only bind mount of root filesystem
- Overlays CWD with read-write permissions
- `-C <directory>` option: Specifies which directory gets write access (resolved to absolute path) without changing the current directory
- Uses tmpfs for `/tmp` and `/var/tmp`
- Special modes:
  - `opencode`: Adds bind mounts for OpenCode directories
  - `claude`: Adds bind mount for home directory and executes `claude --dangerously-skip-permissions`
  - `codex`: Adds a bind mount for `~/.codex` and executes `codex --dangerously-bypass-approvals-and-sandbox`
- Relies on external `bwrap` command (must be installed via package manager)

## Key Design Decisions

1. **No SUID required**: Both implementations work without elevated privileges
2. **Fail-safe defaults**: All filesystem access is read-only except explicitly allowed paths
3. **Transparent execution**: Child processes inherit restrictions automatically
4. **Editor integrations**: 
   - `opencode` mode for OpenCode editor with specific data/cache write paths
   - `claude` mode for Claude Code CLI with home directory write access
   - `codex` mode for Codex CLI with `~/.codex` write access
5. **Performance**: Landlock is ~5x faster than bubblewrap (3ms vs 14.5ms overhead)

## Common Modifications

### Adding new special modes (like opencode)

For landlock-agent.c:
1. Check for the mode name in argv[1]
2. Add path rules using `add_path_rule()` for additional directories
3. Handle default command execution if no command provided

For bwrap-agent.sh:
1. Check for the mode name in $1
2. Add `--bind` flags to BWRAP_CMD array for additional directories
3. Set default command using `set --` if no command provided

### Changing install location

Modify the `INSTALL_DIR` variable in `install.sh` (currently `~/.local/bin`)

## Dependencies

- **landlock-agent**: gcc compiler, Linux kernel 5.13+ with Landlock enabled
- **bwrap-agent.sh**: bubblewrap package (`sudo pacman -S bubblewrap` on Arch)