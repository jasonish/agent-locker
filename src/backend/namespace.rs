use std::env;

use crate::policy::Policy;
use crate::Result;

pub fn exec(policy: &Policy) -> Result<()> {
    let self_exe = env::current_exe()?;

    Err(format!(
        "namespace backend not implemented yet\n\
         planned flow:\n\
         \\  1. unshare user + mount namespace\n\
         \\  2. make mount propagation private\n\
         \\  3. build a read-only view of /\n\
         \\  4. bind writable directories back on top\n\
         \\  5. bind {self_exe:?} over replacement targets: {:?}\n\
         \\  6. exec {:?} {:?}",
        policy
            .replacements
            .iter()
            .flat_map(|replacement| replacement.mount_targets.iter())
            .collect::<Vec<_>>(),
        policy.command.program,
        policy.command.args
    )
    .into())
}
