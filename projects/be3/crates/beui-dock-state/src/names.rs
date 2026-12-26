//! What a dock's parts are called: each window, pane, split and group has the key it was declared
//! with, or one it was given as the user made it, which it keeps across copies of the state, as
//! into the dock it is joined to, and across runs. A key given is never given twice in a dock.

use super::{DockState, Leaf};

const MADE: &str = "made:";

/// The number in a key a part was given as the user made it, however many joined docks deep.
fn made_number(key: &str) -> Option<u64> {
    let own = key.rsplit('/').next().unwrap_or(key);
    own.strip_prefix(MADE)?.parse().ok()
}

/// Whether `key` was given to a part the user made, not declared.
pub fn is_made(key: &str) -> bool {
    made_number(key).is_some()
}

/// A key for a part the user makes, in a state that gave out ids up to `next`.
pub(super) fn made_key(next: &mut u64) -> String {
    *next += 1;
    format!("{MADE}{next}")
}

impl DockState {
    pub(super) fn made(&mut self) -> String {
        made_key(&mut self.next)
    }

    /// `key` as a part of this state has it from another: a new one where that has none.
    pub(super) fn named(&mut self, key: &str) -> String {
        if key.is_empty() {
            return self.made();
        }
        self.next = self.next.max(made_number(key).unwrap_or(0));
        key.to_owned()
    }
}

impl Leaf {
    pub(super) fn is_declared(&self) -> bool {
        !is_made(&self.key)
    }
}
