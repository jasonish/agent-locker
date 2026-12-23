use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

// Keep config and any directories created by the launcher out of the real HOME.
struct Home(PathBuf);

impl Home {
    fn new(tag: &str, config: &str) -> Self {
        let path = std::env::temp_dir().join(format!("agent-locker-{tag}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let home = Self(path.canonicalize().unwrap());
        let dir = home.0.join(".config/agent-locker");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.toml"), config).unwrap();
        home
    }

    fn locker(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_agent-locker"));
        cmd.current_dir(&self.0)
            .env("HOME", &self.0)
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("BASH_ENV");
        cmd
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn dry_run_previews_pi_without_creating_directories_or_launching_it() {
    let home = Home::new("preview", "[pi]\nargs = ['--no-session']");
    let output = home
        .locker()
        .env("PATH", "")
        .args(["--dry-run", "pi", "-p", "hello"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    let banner = String::from_utf8(output.stdout).unwrap();
    assert!(banner.contains("Context root: ~\nWritable:\n  - ~\n  - ~/.pi/agent\n"));
    assert!(banner.contains("Would start: pi --no-session -p hello"));
    assert!(!home.0.join(".pi").exists());
}

#[test]
fn dry_run_accounts_for_preset_directories_created_on_launch() {
    let home = Home::new("preset-dir", "");
    let output = home
        .locker()
        .args(["--dry-run", "-C", ".pi/agent", "pi"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let banner = String::from_utf8(output.stdout).unwrap();
    assert!(banner.contains("Writable:\n  - ~/.pi/agent\n  - /tmp\n"));
    assert!(!home.0.join(".pi").exists());
}

#[test]
fn dry_run_shows_the_parent_grant_for_a_missing_context() {
    let home = Home::new("missing-context", "");
    let output = home
        .locker()
        .args(["--dry-run", "-C", "missing", "pi"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let banner = String::from_utf8(output.stdout).unwrap();
    assert!(banner.contains("Context root: ~/missing\nWritable:\n  - ~\n"));
}

#[test]
#[ignore = "requires Landlock and Bash"]
fn shell_keeps_claude_setup_and_environment_but_skips_agent_args() {
    let home = Home::new("shell", "[claude]\nargs = ['--agent-only']");
    let mut child = home
        .locker()
        .args(["--skip-tiocsti-check", "--shell", "claude"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let script = br#"
        [[ -n $BASH_VERSION ]] &&
        [[ $CLAUDE_CONFIG_DIR == "$HOME/.claude" ]] &&
        [[ -f $CLAUDE_CONFIG_DIR/.claude.json ]]
    "#;
    child.stdin.take().unwrap().write_all(script).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let banner = String::from_utf8(output.stderr).unwrap();
    assert!(banner.contains("Starting: bash --noprofile --norc"));
    assert!(!banner.contains("--agent-only"));
}
