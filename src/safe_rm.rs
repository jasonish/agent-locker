use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::Result;

pub fn run(args: Vec<OsString>) -> Result<()> {
    if args.iter().any(|arg| arg == "--help") {
        print_help();
        return Ok(());
    }

    let mut force = false;
    let mut recursive = false;
    let mut operands = Vec::new();

    for arg in args {
        match arg.to_str() {
            Some("-f") | Some("--force") => force = true,
            Some("-r") | Some("-R") | Some("--recursive") => recursive = true,
            Some(value) if value.starts_with('-') => {
                return Err(format!("safe rm sketch does not support option: {value}").into())
            }
            _ => operands.push(PathBuf::from(arg)),
        }
    }

    if operands.is_empty() {
        return Err("rm: missing operand".into());
    }

    let trash_dir = std::env::current_dir()?.join(".agent-locker-trash");
    fs::create_dir_all(&trash_dir)?;

    for operand in operands {
        if !operand.exists() {
            if force {
                continue;
            }
            return Err(format!(
                "rm: cannot remove '{}': no such file or directory",
                operand.display()
            )
            .into());
        }

        if operand.is_dir() && !recursive {
            return Err(
                format!("rm: cannot remove '{}': is a directory", operand.display()).into(),
            );
        }

        let target = unique_trash_target(&trash_dir, &operand)?;
        fs::rename(&operand, &target).map_err(|err| {
            format!(
                "failed to move '{}' to '{}': {err}",
                operand.display(),
                target.display()
            )
        })?;
        eprintln!(
            "agent-locker: moved '{}' to '{}'",
            operand.display(),
            target.display()
        );
    }

    Ok(())
}

fn unique_trash_target(trash_dir: &Path, operand: &Path) -> Result<PathBuf> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let base = operand
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("unknown");
    Ok(trash_dir.join(format!("{stamp}-{base}")))
}

fn print_help() {
    eprintln!(
        "agent-locker rm (sketch)\n\n\
         Replaces rm by moving paths into .agent-locker-trash in the current directory.\n\
         Supported options: -f, -r, -R, --force, --recursive\n\
         This is only a minimal builtin for the replacement prototype."
    );
}
