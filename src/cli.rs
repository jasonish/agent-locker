use std::ffi::OsString;
use std::path::PathBuf;

use clap::builder::styling::{AnsiColor, Effects, Styles};
use clap::{CommandFactory, Parser};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Opencode,
    Claude,
    Codex,
    Pi,
}

/// Color theme for help, usage, and error output.
const STYLES: Styles = Styles::styled()
    .header(AnsiColor::Green.on_default().effects(Effects::BOLD))
    .usage(AnsiColor::Green.on_default().effects(Effects::BOLD))
    .literal(AnsiColor::Cyan.on_default().effects(Effects::BOLD))
    .placeholder(AnsiColor::BrightBlue.on_default())
    .error(AnsiColor::Red.on_default().effects(Effects::BOLD))
    .valid(AnsiColor::Green.on_default().effects(Effects::BOLD))
    .invalid(AnsiColor::Yellow.on_default());

const LONG_ABOUT: &str = "\
Run a supported coding agent inside a filesystem sandbox so it can only write \
to a small set of directories.

The sandbox grants write access to the context directory (the current \
directory unless -C is given) and makes the rest of the filesystem read-only \
via Landlock. Each agent preset (opencode, claude, codex, pi) additionally \
allows that agent's own config and cache directories.

The context_roots config key lists directories that become the context \
whenever the agent is launched anywhere beneath them, widening write access \
from just the current directory to the whole root. An explicit -C overrides it.

When the context directory is a git worktree, its parent git directory lives \
outside the worktree and is read-only by default. Pass -g \
(--allow-parent-git) to grant write access to it, or set allow_parent_git in \
the config to change the default; --no-allow-parent-git overrides the config. \
The startup summary shows which applies.

Use --dry-run to preview the sandbox or --shell to inspect it with Bash. \
Both options take a built-in agent name to select its preset.";

const AFTER_HELP: &str = "\
Examples:
  agent-locker claude                   Run claude in the current directory
  agent-locker -C ./project claude      Run claude scoped to ./project
  agent-locker -g claude                Allow writes to a worktree's parent .git
  agent-locker codex --some-flag        Pass extra arguments through to codex
  agent-locker pi                       Start Pi in the current directory
  agent-locker --dry-run pi             Show Pi's writable paths and exit
  agent-locker --shell pi               Open Bash in Pi's sandbox

Notes:
  - Supported agents: claude, codex, opencode, pi.
  - The current backend uses Landlock to allow writes only in the context
    directory and a few extra paths; everything else is read-only.";

/// Argument layout as parsed by clap. Converted into [`Cli`] for the rest of
/// the program, which derives the run [`Mode`] from the leading positional.
#[derive(Parser, Debug)]
#[command(
    name = "agent-locker",
    version,
    about = "A sandbox for running coding agents with restricted filesystem access.",
    long_about = LONG_ABOUT,
    after_help = AFTER_HELP,
    styles = STYLES,
)]
struct RawCli {
    /// Use DIR as the main writable project directory
    #[arg(short = 'C', long = "context-dir", value_name = "DIR")]
    context_dir: Option<PathBuf>,

    /// Print the context root, writable paths and planned command, then exit
    #[arg(long)]
    dry_run: bool,

    /// Start Bash in the selected agent's sandbox instead of running the agent
    #[arg(long, conflicts_with = "dry_run")]
    shell: bool,

    /// Skip the kernel TIOCSTI check (risks terminal input injection)
    #[arg(long)]
    skip_tiocsti_check: bool,

    /// Grant write access to a worktree's parent git directory
    #[arg(
        short = 'g',
        long = "allow-parent-git",
        overrides_with = "no_allow_parent_git"
    )]
    allow_parent_git: bool,

    /// Deny write access to a worktree's parent git directory (the default)
    #[arg(long = "no-allow-parent-git", overrides_with = "allow_parent_git")]
    no_allow_parent_git: bool,

    /// Agent to run (claude, codex, opencode, pi), followed by its arguments
    #[arg(
        value_name = "AGENT",
        trailing_var_arg = true,
        allow_hyphen_values = true,
        required = true
    )]
    command_and_args: Vec<OsString>,
}

#[derive(Debug, Clone)]
pub struct Cli {
    pub context_dir: Option<PathBuf>,
    pub mode: Mode,
    pub dry_run: bool,
    pub shell: bool,
    /// Whether to grant write access to a git worktree's parent git directory.
    /// `None` (neither flag given) defers to the `allow_parent_git` config key.
    pub allow_parent_git: Option<bool>,
    pub skip_tiocsti_check: bool,
    pub command_and_args: Vec<OsString>,
}

impl Cli {
    /// Parse arguments from the process environment.
    ///
    /// On `--help`/`--version`, a parse error, or an unsupported agent, clap
    /// prints to the appropriate stream and exits the process.
    pub fn parse() -> Self {
        let raw = RawCli::parse();
        match Self::from_raw(raw) {
            Ok(cli) => cli,
            Err(message) => RawCli::command()
                .error(clap::error::ErrorKind::InvalidValue, message)
                .exit(),
        }
    }

    fn from_raw(raw: RawCli) -> Result<Self, String> {
        // `required = true` guarantees at least one value.
        let agent = raw.command_and_args[0].to_str();
        let mode = match agent {
            Some("opencode") => Mode::Opencode,
            Some("claude") => Mode::Claude,
            Some("codex") => Mode::Codex,
            Some("pi") => Mode::Pi,
            other => {
                let name = other.unwrap_or("<invalid>");
                return Err(format!(
                    "unsupported agent '{name}' (supported agents: claude, codex, opencode, pi)"
                ));
            }
        };

        if raw.shell && raw.command_and_args.len() > 1 {
            return Err("--shell takes an agent name without additional arguments".into());
        }

        // `overrides_with` makes the flags last-one-wins, so at most one is
        // set here.
        let allow_parent_git = if raw.allow_parent_git {
            Some(true)
        } else if raw.no_allow_parent_git {
            Some(false)
        } else {
            None
        };

        // The leading keyword selects the agent and is not part of its
        // command line; the remainder is passed through.
        Ok(Cli {
            context_dir: raw.context_dir,
            mode,
            dry_run: raw.dry_run,
            shell: raw.shell,
            allow_parent_git,
            skip_tiocsti_check: raw.skip_tiocsti_check,
            command_and_args: raw.command_and_args[1..].to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pi_forwards_flags_and_prompt() {
        let raw = RawCli::parse_from(["agent-locker", "pi", "-p", "Explain this project"]);
        let cli = Cli::from_raw(raw).unwrap();
        assert_eq!(cli.mode, Mode::Pi);
        assert_eq!(cli.command_and_args, ["-p", "Explain this project"]);
    }

    #[test]
    fn inspection_flags_after_the_agent_are_forwarded() {
        let raw = RawCli::parse_from(["agent-locker", "pi", "--dry-run", "--shell"]);
        let cli = Cli::from_raw(raw).unwrap();
        assert!(!cli.dry_run && !cli.shell);
        assert_eq!(cli.command_and_args, ["--dry-run", "--shell"]);
    }

    #[test]
    fn shell_rejects_dry_run_and_trailing_arguments() {
        let err =
            RawCli::try_parse_from(["agent-locker", "--dry-run", "--shell", "pi"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);

        let raw = RawCli::parse_from(["agent-locker", "--shell", "pi", "-p", "hello"]);
        assert!(Cli::from_raw(raw).is_err());
    }

    #[test]
    fn parent_git_flags_are_last_one_wins() {
        let parse = |args: &[&str]| {
            let args = ["agent-locker"].iter().chain(args);
            Cli::from_raw(RawCli::parse_from(args))
                .unwrap()
                .allow_parent_git
        };
        assert_eq!(parse(&["pi"]), None);
        assert_eq!(parse(&["-g", "pi"]), Some(true));
        assert_eq!(parse(&["--allow-parent-git", "pi"]), Some(true));
        assert_eq!(parse(&["-g", "--no-allow-parent-git", "pi"]), Some(false));
        assert_eq!(parse(&["--no-allow-parent-git", "-g", "pi"]), Some(true));
        // After the agent name, -g belongs to the agent.
        assert_eq!(parse(&["pi", "-g"]), None);
    }

    #[test]
    fn skip_tiocsti_check_must_precede_the_agent() {
        let flag = "--skip-tiocsti-check";
        let parse = |args| Cli::from_raw(RawCli::parse_from(args)).unwrap();
        let cli = parse(["agent-locker", flag, "codex"]);
        assert!(cli.skip_tiocsti_check);
        assert!(cli.command_and_args.is_empty());

        let cli = parse(["agent-locker", "codex", flag]);
        assert!(!cli.skip_tiocsti_check);
        assert_eq!(cli.command_and_args, [flag]);
    }
}
