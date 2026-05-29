use std::env;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::cli::{Cli, Mode};
use crate::git;
use crate::replace::ReplacementPlan;
use crate::Result;

#[derive(Debug, Clone)]
pub struct CommandSpec {
    pub program: std::ffi::OsString,
    pub args: Vec<std::ffi::OsString>,
}

#[derive(Debug, Clone)]
pub struct Policy {
    pub cwd: PathBuf,
    pub context_dir: PathBuf,
    pub write_dirs: Vec<PathBuf>,
    pub command: CommandSpec,
    pub replacements: Vec<ReplacementPlan>,
    pub print_plan: bool,
    pub dry_run: bool,
    pub mode: Mode,
}

impl Policy {
    pub fn from_cli(cli: Cli) -> Result<Self> {
        let cwd = env::current_dir()?;
        let context_dir = match cli.context_dir {
            Some(path) => normalize_path(&cwd, &path),
            None => cwd.clone(),
        };

        let mut write_dirs = vec![context_dir.clone()];
        if let Some(real_git_dir) = git::detect_real_git_dir(&context_dir) {
            write_dirs.push(real_git_dir);
        }

        for path in cli.extra_write_dirs {
            write_dirs.push(normalize_path(&cwd, &path));
        }

        match cli.mode {
            Mode::Opencode => {
                for path in [
                    "~/.opencode",
                    "~/.local/share/opencode",
                    "~/.cache/opencode",
                ] {
                    write_dirs.push(expand_path(path, &cwd));
                }
            }
            Mode::Claude => write_dirs.push(expand_path("~", &cwd)),
            Mode::Codex => write_dirs.push(expand_path("~/.codex", &cwd)),
            Mode::Basic => {}
        }

        let command = build_command(cli.mode, &cli.command_and_args)?;
        let replacements = cli
            .replacements
            .iter()
            .map(|name| ReplacementPlan::parse(name))
            .collect::<Result<Vec<_>>>()?;

        dedup_paths(&mut write_dirs);

        Ok(Self {
            cwd,
            context_dir,
            write_dirs,
            command,
            replacements,
            print_plan: cli.print_plan,
            dry_run: cli.dry_run,
            mode: cli.mode,
        })
    }

    pub fn render_plan(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "backend: landlock (current Rust implementation)");
        let _ = writeln!(out, "mode: {:?}", self.mode);
        let _ = writeln!(out, "cwd: {}", self.cwd.display());
        let _ = writeln!(out, "context dir: {}", self.context_dir.display());
        let _ = writeln!(out, "write dirs:");
        for path in &self.write_dirs {
            let _ = writeln!(out, "  - {}", path.display());
        }

        if self.replacements.is_empty() {
            let _ = writeln!(out, "replacements: none");
        } else {
            let _ = writeln!(out, "replacements:");
            for replacement in &self.replacements {
                let builtin_name = match replacement.builtin {
                    crate::replace::BuiltinReplacement::Rm => "safe-rm",
                };
                let _ = writeln!(
                    out,
                    "  - {} -> self (multicall builtin: {builtin_name}; planned, not active on Landlock backend)",
                    replacement.executable_name
                );
                for target in &replacement.mount_targets {
                    let _ = writeln!(out, "      bind over {}", target.display());
                }
            }
        }

        let _ = writeln!(out, "exec:");
        let _ = writeln!(out, "  program: {:?}", self.command.program);
        let _ = writeln!(out, "  args: {:?}", self.command.args);
        out
    }
}

fn build_command(mode: Mode, input: &[std::ffi::OsString]) -> Result<CommandSpec> {
    Ok(match mode {
        Mode::Basic => {
            let Some(program) = input.first() else {
                return Err("missing command".into());
            };
            CommandSpec {
                program: program.clone(),
                args: input[1..].to_vec(),
            }
        }
        Mode::Opencode => CommandSpec {
            program: std::ffi::OsString::from("opencode"),
            args: input.to_vec(),
        },
        Mode::Claude => {
            let mut args = vec![std::ffi::OsString::from("--dangerously-skip-permissions")];
            args.extend_from_slice(input);
            CommandSpec {
                program: std::ffi::OsString::from("claude"),
                args,
            }
        }
        Mode::Codex => {
            let mut args = vec![std::ffi::OsString::from(
                "--dangerously-bypass-approvals-and-sandbox",
            )];
            args.extend_from_slice(input);
            CommandSpec {
                program: std::ffi::OsString::from("codex"),
                args,
            }
        }
    })
}

fn dedup_paths(paths: &mut Vec<PathBuf>) {
    let mut seen = std::collections::BTreeSet::new();
    paths.retain(|path| seen.insert(path.clone()));
}

fn normalize_path(cwd: &Path, path: &Path) -> PathBuf {
    let expanded = expand_os_path(path, cwd);
    expanded.canonicalize().unwrap_or(expanded)
}

fn expand_path(path: &str, cwd: &Path) -> PathBuf {
    expand_os_path(Path::new(path), cwd)
}

fn expand_os_path(path: &Path, cwd: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    let path = if raw == "~" || raw.starts_with("~/") {
        if let Some(home) = env::var_os("HOME") {
            let suffix = raw.strip_prefix('~').unwrap_or("");
            PathBuf::from(home).join(suffix.trim_start_matches('/'))
        } else {
            path.to_path_buf()
        }
    } else if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };

    path
}
