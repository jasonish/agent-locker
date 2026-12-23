# Agent Locker

A sandbox for running coding agents with restricted filesystem access. The
whole filesystem is made **read-only** via
[Landlock](https://docs.kernel.org/userspace-api/landlock.html); only a small,
explicit set of paths is writable.

Choose a built-in agent preset (`claude`, `codex`, `opencode`, `pi`) to run that
agent, preview its writable paths, or open Bash in its sandbox. See
[Threat model](#threat-model) for what the sandbox does and does not protect.

Requires x86_64 Linux with Landlock ABI v3 or newer enabled. The default
terminal safety check requires Linux 6.2+ with `dev.tty.legacy_tiocsti = 0`.

## Threat model

agent-locker constrains **filesystem writes** and nothing else. It is an
*integrity* boundary — it stops unwanted modifications — not a *confidentiality*
or *network* boundary. Understand the difference before relying on it,
especially if you opt into flags like `--dangerously-skip-permissions` (see
[Configuration](#configuration)), which lean on this sandbox as the safety net.

**What it protects:** files and directories outside the writable set cannot be
modified, created, deleted, or have their metadata changed. An agent — or
anything it runs — cannot overwrite your home directory, system files, other
projects, or (by default) a git worktree's shared parent git directory.

**What it does *not* protect:**

- **Reading.** The entire filesystem stays readable. Secrets such as `~/.ssh`,
  `~/.aws/credentials`, API tokens, and other projects' source are all readable
  by the agent.
- **Network.** The Landlock backend restricts only the filesystem; outbound
  network access is unrestricted. Anything readable can be exfiltrated.
- **Process execution.** The whole filesystem remains executable. Both the
  agent and the inspection shell can spawn arbitrary subprocesses and run any
  binary on the system.
- **Later unsandboxed runs.** A sandboxed agent can modify executables,
  extensions, or hooks in its [writable directories](#agent-specific-writable-paths).
  For example, `~/.pi/agent` can contain Pi's launcher and global extensions,
  and `~/.opencode` can contain the OpenCode executable. These changes persist
  after the sandbox exits. Running the agent later without agent-locker can
  execute the modified code with your normal user permissions.

Interactive agents need a writable terminal. At startup, agent-locker checks
that `/proc/sys/dev/tty/legacy_tiocsti` reads `0`, so the kernel blocks
unprivileged use of the `TIOCSTI` ioctl. Otherwise, an agent could inject
keystrokes into the terminal for the launching shell to run outside the sandbox.

If the setting is enabled, unreadable, missing, or invalid, agent-locker
refuses to start. This is a one-time check, not a per-process filter: it
relies on the setting staying disabled and the agent lacking `CAP_SYS_ADMIN`.

If you need confidentiality, network isolation, or execution confinement, run
the agent in a VM or container with no network and no access to your secrets;
agent-locker alone does not provide them.

## Usage

```
agent-locker [OPTIONS] <agent> [args...]
```

- `-C, --context-dir DIR` — the main writable project directory (defaults to
  the current directory). If DIR is missing, its existing parent can become
  writable. Check the **Writable** list with `--dry-run` before launching.
- `--dry-run` — print the context root, writable paths, and planned command
  to standard output, then exit.
- `--shell` — start Bash in the selected agent's sandbox.
- `--skip-tiocsti-check` — skip the terminal safety check for this invocation
  only. This accepts the risk of terminal input injection. Landlock is still
  required and enforced.
- `-g, --allow-parent-git` — grant write access to a git worktree's parent git
  directory, which is read-only by default (see
  [Git worktrees](#git-worktrees)). `--no-allow-parent-git` denies it,
  overriding the config.
- `<agent>` must be one of `claude`, `codex`, `opencode`, or `pi`. Put agent-locker
  options **before** the agent name. Arguments after it belong to the agent.

```sh
agent-locker claude               # claude in the current directory
agent-locker -C ./project claude  # claude scoped to ./project
agent-locker -g claude            # allow writes to a worktree's parent .git
agent-locker codex --some-flag    # pass extra arguments through to codex
agent-locker pi                   # start Pi in the current directory
```

### Inspect the sandbox

```sh
agent-locker --dry-run pi         # preview Pi's sandbox without starting Pi
agent-locker --shell pi           # explore the same sandbox in Bash
```

Both commands use the usual context roots and git worktree settings. Choose one
inspection option per invocation.

`--dry-run` includes configured and command-line agent arguments in the preview.
It skips the terminal safety check, directory creation, config seeding, and
Landlock setup. The agent does not need to be installed.

`--shell` performs the usual startup checks and directory setup. It runs
`bash --noprofile --norc` with the preset's environment and write permissions,
so you can inspect variables such as `CLAUDE_CONFIG_DIR` with `--shell claude`.
It ignores configured agent arguments and rejects arguments after the agent
name. Type `exit` to leave the shell.

## What's writable

Every launched agent or shell gets write access to

- the **context directory**,
- `/tmp`,
- `/dev/null` and `/dev/tty` — the only device nodes any agent needs to
  *write* (verified via `strace`). Reads elsewhere (e.g. `/dev/urandom`) still
  work because the rest of the filesystem remains readable.

Everything else — including the home directory, `/dev`, and `/run/user` — is
read-only unless listed below.

### Agent-specific writable paths

Each agent additionally allows its own config/cache directories:

| Agent      | Program    | Extra writable paths                                          |
|------------|------------|---------------------------------------------------------------|
| `claude`   | `claude`   | `~/.claude` (see below)                                       |
| `codex`    | `codex`    | `~/.codex`                                                     |
| `opencode` | `opencode` | `~/.opencode`, `~/.local/share/opencode`, `~/.cache/opencode` |
| `pi`       | `pi`       | `~/.pi/agent`                                                  |

Pi stores its [configuration](https://docs.earendil.com/pi/latest/configuration)
and sessions under `~/.pi/agent` by default. If you override the agent or session
directory, choose a location inside an already writable path. Pi's flags and
environment variables do not expand the sandbox's writable paths.

claude normally stores its main config in `~/.claude.json`, but it writes that
file atomically — to a temp file in the same directory, then `rename()`d over
the target — which needs permission to create and remove files in the file's
**parent** directory. Granting that on `$HOME` would make the whole home
directory writable, defeating the sandbox, and a file-level Landlock rule on
`~/.claude.json` cannot authorize the rename. So for the `claude` preset,
agent-locker sets `CLAUDE_CONFIG_DIR=~/.claude`, which relocates the config to
`~/.claude/.claude.json` — inside the already-writable config directory, where
the atomic write succeeds. On first sandboxed run an existing `~/.claude.json`
is copied in so history, onboarding, and MCP approvals carry over.

Because of this, a sandboxed claude reads and writes `~/.claude/.claude.json`
while a claude launched normally (outside agent-locker) still uses
`~/.claude.json`; the two diverge after the initial copy. To keep a single
config across both, set `CLAUDE_CONFIG_DIR=~/.claude` in your own environment so
the normal claude uses the same relocated file.

Agents run in their **default mode** — agent-locker does not force flags like
`--dangerously-skip-permissions`. Use the config file to opt in.

## Git worktrees

In a [git worktree](https://git-scm.com/docs/git-worktree), the `.git` entry is
a file pointing at the parent repository's git directory, which lives outside
the worktree (e.g. working in `…/suricata/review`, a worktree of
`…/suricata/main`, the parent git directory is `…/suricata/main/.git`). Writing
there — to commit, create branches, stash, etc. — needs an explicit grant,
because that directory is shared with the main checkout and every other
worktree.

agent-locker leaves it **read-only** by default and never prompts. The startup
summary shows the directory and whether it is writable:

```
Parent git: ~/suricata/main/.git (read-only; use -g to allow writes)
```

To allow writes, pass `-g` (`--allow-parent-git`) before the agent name:

```sh
agent-locker -g claude
```

To allow them every time, set `allow_parent_git = true` in the
[config file](#configuration). `--no-allow-parent-git` overrides that for one
run.

Ordinary (non-worktree) repositories are unaffected: their `.git` lives inside
the context directory and is writable as part of it.

## Context roots

Sometimes you want a wider writable area than the current directory — for
example, a development tree where you move between sibling checkouts and expect
the agent to write across all of them. The `context_roots` config key lists
such directories:

```toml
context_roots = ["~/oisf/dev"]
```

When you launch an agent **without** `-C` and the current directory is at or
below a configured root, that root becomes the context (the main writable
project directory) instead of the current directory. So running anywhere under
`~/oisf/dev` — say `~/oisf/dev/suricata/src` — scopes the sandbox to all of
`~/oisf/dev`.

- The deepest (most specific) matching root wins, so you can list both
  `~/oisf` and `~/oisf/dev` and the latter applies when you are beneath it.
- An explicit `-C`/`--context-dir` always overrides context roots.
- Matching is by path component, so `~/oisf/dev` does not match a sibling like
  `~/oisf/development`.
- Because the root becomes the context, git worktree detection (and the
  `-g` / `allow_parent_git` grant) applies to the root, not the current directory.

## Configuration

Optional config file at `$XDG_CONFIG_HOME/agent-locker/config.toml`, falling
back to `~/.config/agent-locker/config.toml` when `XDG_CONFIG_HOME` is unset.

The top-level `allow_parent_git` key sets the default for a git worktree's
parent git directory (see [Git worktrees](#git-worktrees)). It is read-only if
unset; `-g` / `--no-allow-parent-git` override it.

The top-level `context_roots` key lists directories that become the context
whenever the agent is launched at or beneath them (see
[Context roots](#context-roots)).

Each preset section may supply `args`, which are prepended to the preset's
command line, before any arguments you pass on the command line. A missing
config file is fine. Unknown keys are ignored so a config written for a
different agent-locker version still loads; only a config that is not valid
TOML is an error.

### Exhaustive example

```toml
# Default for granting write access to a git worktree's parent git directory.
# Defaults to false; the -g (--allow-parent-git) / --no-allow-parent-git flags
# override this.
allow_parent_git = false

# Directories that become the context (the main writable project directory)
# whenever the agent is launched at or beneath them. See "Context roots" below.
context_roots = ["~/projects/evebox"]

# Arguments are prepended to the preset's command line, before any arguments
# passed on the command line. Each section is optional; omit a section to run
# that preset with no extra arguments.

[claude]
# Skip claude's interactive permission prompts.
args = ["--dangerously-skip-permissions"]

[codex]
# Bypass codex's own approval/sandbox prompts.
args = ["--dangerously-bypass-approvals-and-sandbox"]

[opencode]
# opencode takes no special arguments by default; add your own here.
args = []

[pi]
# For example, use ["--no-session"] to disable session saving.
args = []
```
