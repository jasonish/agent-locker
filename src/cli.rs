use std::ffi::OsString;
use std::path::PathBuf;

use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Basic,
    Opencode,
    Claude,
    Codex,
}

#[derive(Debug, Clone)]
pub struct Cli {
    pub help: bool,
    pub context_dir: Option<PathBuf>,
    pub extra_write_dirs: Vec<PathBuf>,
    pub replacements: Vec<String>,
    pub print_plan: bool,
    pub dry_run: bool,
    pub mode: Mode,
    pub command_and_args: Vec<OsString>,
}

impl Cli {
    pub fn parse(args: Vec<OsString>) -> Result<Self> {
        let mut help = false;
        let mut context_dir = None;
        let mut extra_write_dirs = Vec::new();
        let mut replacements = Vec::new();
        let mut print_plan = false;
        let mut dry_run = false;
        let mut positional = Vec::new();

        let mut i = 0;
        while i < args.len() {
            let arg = &args[i];
            let Some(s) = arg.to_str() else {
                positional.push(arg.clone());
                i += 1;
                continue;
            };

            match s {
                "-h" | "--help" => {
                    help = true;
                    i += 1;
                }
                "-C" | "--context-dir" => {
                    let value = args
                        .get(i + 1)
                        .ok_or("missing argument for --context-dir")?;
                    context_dir = Some(PathBuf::from(value));
                    i += 2;
                }
                "--allow-write" => {
                    let value = args
                        .get(i + 1)
                        .ok_or("missing argument for --allow-write")?;
                    extra_write_dirs.push(PathBuf::from(value));
                    i += 2;
                }
                "--replace" => {
                    let value = args.get(i + 1).ok_or("missing argument for --replace")?;
                    let value = value
                        .to_str()
                        .ok_or("replacement name must be valid UTF-8 for now")?;
                    replacements.push(value.to_string());
                    i += 2;
                }
                "--print-plan" => {
                    print_plan = true;
                    i += 1;
                }
                "--dry-run" => {
                    dry_run = true;
                    print_plan = true;
                    i += 1;
                }
                "--" => {
                    positional.extend_from_slice(&args[i + 1..]);
                    break;
                }
                _ if s.starts_with('-') => {
                    return Err(format!("unknown flag: {s}").into());
                }
                _ => {
                    positional.push(arg.clone());
                    positional.extend_from_slice(&args[i + 1..]);
                    break;
                }
            }
        }

        if help {
            return Ok(Self {
                help,
                context_dir,
                extra_write_dirs,
                replacements,
                print_plan,
                dry_run,
                mode: Mode::Basic,
                command_and_args: Vec::new(),
            });
        }

        if positional.is_empty() {
            return Err("missing command or mode".into());
        }

        let mode = match positional[0].to_str() {
            Some("opencode") => Mode::Opencode,
            Some("claude") => Mode::Claude,
            Some("codex") => Mode::Codex,
            _ => Mode::Basic,
        };

        let command_and_args = match mode {
            Mode::Basic => positional,
            Mode::Opencode | Mode::Claude | Mode::Codex => positional[1..].to_vec(),
        };

        Ok(Self {
            help,
            context_dir,
            extra_write_dirs,
            replacements,
            print_plan,
            dry_run,
            mode,
            command_and_args,
        })
    }
}
