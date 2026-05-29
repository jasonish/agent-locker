mod landlock;

use crate::policy::Policy;
use crate::Result;

pub fn exec(policy: &Policy) -> Result<()> {
    landlock::exec(policy)
}
