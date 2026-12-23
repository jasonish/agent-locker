mod backend;
mod cli;
mod config;
mod git;
mod policy;

use std::io::IsTerminal;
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
    let cli = cli::Cli::parse();
    let dry_run = cli.dry_run;
    if !dry_run && !cli.skip_tiocsti_check {
        check_tiocsti(std::fs::read_to_string("/proc/sys/dev/tty/legacy_tiocsti"))?;
    }
    let policy = Policy::from_cli(cli)?;

    if dry_run {
        print!(
            "{}",
            policy.render_banner(std::io::stdout().is_terminal(), "Would start")
        );
        return Ok(());
    }

    eprint!(
        "{}",
        policy.render_banner(std::io::stderr().is_terminal(), "Starting")
    );
    backend::exec(&policy)
}

fn check_tiocsti(setting: std::io::Result<String>) -> Result<()> {
    let reason = match setting {
        Ok(value) if value.trim() == "0" => return Ok(()),
        Ok(_) => "expected dev.tty.legacy_tiocsti = 0".to_string(),
        Err(err) => format!("cannot read dev.tty.legacy_tiocsti: {err}"),
    };
    Err(format!(
        "{reason}; use --skip-tiocsti-check only if you accept the risk of terminal input injection"
    )
    .into())
}

#[test]
fn only_explicitly_disabled_tiocsti_passes() {
    assert!(check_tiocsti(Ok("0\n".into())).is_ok());
    for value in ["1\n", "", "invalid"] {
        assert!(check_tiocsti(Ok(value.into())).is_err());
    }
    assert!(check_tiocsti(Err(std::io::ErrorKind::NotFound.into())).is_err());
}
