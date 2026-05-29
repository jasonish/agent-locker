use std::ffi::OsString;
use std::path::PathBuf;

use clap::{CommandFactory, Parser};
use clap::builder::styling::{AnsiColor, Effects, Styles};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Opencode,
    Claude,
    Codex,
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
directory unless -C is given) plus its real git directory, and makes the rest \
of the filesystem read-only via Landlock. Each agent preset (opencode, claude, \
codex) additionally allows that agent's own config and cache directories.

Only the built-in agents are supported; arbitrary commands cannot be run.";

const AFTER_HELP: &str = "\
Examples:
  agent-locker claude                   Run claude in the current directory
  agent-locker -C ./project claude      Run claude scoped to ./project
  agent-locker codex --some-flag        Pass extra arguments through to codex

Notes:
  - Supported agents: claude, codex, opencode.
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

    /// Agent to run (claude, codex, opencode), followed by its arguments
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
            other => {
                let name = other.unwrap_or("<invalid>");
                return Err(format!(
                    "unsupported agent '{name}' (supported agents: claude, codex, opencode)"
                ));
            }
        };

        // The leading keyword selects the agent and is not part of its
        // command line; the remainder is passed through.
        Ok(Cli {
            context_dir: raw.context_dir,
            mode,
            command_and_args: raw.command_and_args[1..].to_vec(),
        })
    }
}
