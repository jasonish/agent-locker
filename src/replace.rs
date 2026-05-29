use std::collections::BTreeSet;
use std::env;
use std::path::PathBuf;

use crate::Result;

#[derive(Debug, Clone)]
pub enum BuiltinReplacement {
    Rm,
}

#[derive(Debug, Clone)]
pub struct ReplacementPlan {
    pub builtin: BuiltinReplacement,
    pub executable_name: String,
    pub mount_targets: Vec<PathBuf>,
}

impl ReplacementPlan {
    pub fn parse(name: &str) -> Result<Self> {
        match name {
            "rm" => Ok(Self {
                builtin: BuiltinReplacement::Rm,
                executable_name: "rm".to_string(),
                mount_targets: resolve_command_targets("rm"),
            }),
            _ => Err(format!("unsupported replacement: {name}").into()),
        }
    }
}

fn resolve_command_targets(name: &str) -> Vec<PathBuf> {
    let mut targets = BTreeSet::new();

    for candidate in [format!("/bin/{name}"), format!("/usr/bin/{name}")] {
        let path = PathBuf::from(candidate);
        if path.exists() {
            targets.insert(path);
        }
    }

    if let Some(path) = env::var_os("PATH") {
        for dir in env::split_paths(&path) {
            let candidate = dir.join(name);
            if candidate.exists() {
                targets.insert(candidate);
            }
        }
    }

    targets.into_iter().collect()
}
