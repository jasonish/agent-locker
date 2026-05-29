use std::env;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cli::Mode;
use crate::policy::Policy;
use crate::Result;

pub fn exec(policy: &Policy) -> Result<()> {
    ensure_mode_paths(policy)?;

    let bwrap = find_bwrap()?;
    let self_exe = env::current_exe()?;

    let mut cmd = Command::new(bwrap);
    cmd.arg("--ro-bind").arg("/").arg("/");
    cmd.arg("--dev-bind").arg("/dev").arg("/dev");

    for path in &policy.write_dirs {
        ensure_bind_source_exists(path)?;
        cmd.arg("--bind").arg(path).arg(path);
    }

    if Path::new("/tmp").exists() {
        cmd.arg("--bind").arg("/tmp").arg("/tmp");
    }

    let runtime_dir = PathBuf::from(format!("/run/user/{}", current_uid()?));
    if runtime_dir.exists() {
        cmd.arg("--bind").arg(&runtime_dir).arg(&runtime_dir);
    }

    cmd.arg("--proc").arg("/proc");

    if Path::new("/var/tmp").exists() {
        cmd.arg("--tmpfs").arg("/var/tmp");
    }

    for replacement in &policy.replacements {
        for target in &replacement.mount_targets {
            cmd.arg("--bind").arg(&self_exe).arg(target);
        }
    }

    cmd.arg("--unshare-user-try");
    cmd.arg("--unshare-ipc");
    cmd.arg("--unshare-uts");
    cmd.arg("--unshare-cgroup-try");
    cmd.arg("--die-with-parent");

    cmd.arg(&policy.command.program);
    cmd.args(&policy.command.args);

    let err = cmd.exec();
    Err(format!("failed to exec bwrap backend: {err}").into())
}

fn find_bwrap() -> Result<PathBuf> {
    if let Some(path) = env::var_os("PATH") {
        for dir in env::split_paths(&path) {
            let candidate = dir.join("bwrap");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err("bwrap not found in PATH".into())
}

fn ensure_mode_paths(policy: &Policy) -> Result<()> {
    let home = env::var_os("HOME").map(PathBuf::from);

    match policy.mode {
        Mode::Basic | Mode::Claude => {}
        Mode::Opencode => {
            let home = home.ok_or("HOME is not set")?;
            for path in [
                home.join(".opencode"),
                home.join(".local/share/opencode"),
                home.join(".cache/opencode"),
            ] {
                fs::create_dir_all(path)?;
            }
        }
        Mode::Codex => {
            let home = home.ok_or("HOME is not set")?;
            fs::create_dir_all(home.join(".codex"))?;
        }
    }

    Ok(())
}

fn ensure_bind_source_exists(path: &Path) -> Result<()> {
    if path.exists() {
        return Ok(());
    }

    Err(format!(
        "writable path does not exist: {}\nuse an existing path, or create it first",
        path.display()
    )
    .into())
}

fn current_uid() -> Result<u32> {
    let output = Command::new("id").arg("-u").output()?;
    if !output.status.success() {
        return Err("failed to determine uid via id -u".into());
    }
    let uid = String::from_utf8(output.stdout)?;
    Ok(uid.trim().parse()?)
}
