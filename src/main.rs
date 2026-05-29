mod backend;
mod cli;
mod git;
mod policy;
mod replace;
mod safe_rm;

use std::env;
use std::ffi::{OsStr, OsString};
use std::process;

use policy::Policy;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() {
    if let Err(err) = real_main() {
        eprintln!("agent-locker: {err}");
        process::exit(1);
    }
}

fn real_main() -> Result<()> {
    let argv0 = env::args_os()
        .next()
        .unwrap_or_else(|| OsString::from("agent-locker"));

    if exe_name(&argv0).as_deref() == Some("rm") {
        return safe_rm::run(env::args_os().skip(1).collect());
    }

    let cli = cli::Cli::parse(env::args_os().skip(1).collect())?;

    if cli.help {
        print_help();
        return Ok(());
    }

    let policy = Policy::from_cli(cli)?;

    if policy.print_plan {
        println!("{}", policy.render_plan());
        if policy.dry_run {
            return Ok(());
        }
    }

    backend::exec(&policy)
}

fn exe_name(path: &OsStr) -> Option<String> {
    std::path::Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .map(|s| s.to_string())
}

fn print_help() {
    eprintln!(
        "Usage: agent-locker [-C DIR] [--allow-write PATH] [--replace NAME] <cmd> [args...]\n\
         \\       agent-locker [-C DIR] opencode [args...]\n\
         \\       agent-locker [-C DIR] claude [args...]\n\
         \\       agent-locker [-C DIR] codex [args...]\n\n\
         Options:\n\
         \\  -C, --context-dir DIR  Use DIR as the main writable project directory\n\
         \\      --allow-write PATH Add an extra writable path\n\
         \\      --replace NAME     Replace a command with an agent-locker builtin\n\
         \\                        Currently supported: rm\n\
         \\      --print-plan       Print the resolved sandbox plan\n\
         \\      --dry-run          Print the plan and do not exec\n\
         \\  -h, --help             Show this help\n\n\
         Notes:\n\
         \\  - Current backend uses Landlock to allow writes only in the context directory and a few extra paths.\n\
         \\  - Command replacement is planned, but not supported by the current backend yet.\n\
         \\  - The binary already contains multicall scaffolding for future replacements like 'rm'."
    );
}
