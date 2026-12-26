//! Cut records: a cut of block references is recorded here, not in the clip,
//! so only the host can say a paste moves a block. The first paste of a block
//! uses its record up; later pastes add references.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use uuid::Uuid;

/// Where a block was cut from, and whether that place was its parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub holder: Uuid,
    pub was_parent: bool,
}

/// Each be-host's cut (`be_host_base::shell`): a block cut on one device of an account pastes
/// as a reference on another, even when both run in one process.
static CUTS: Mutex<BTreeMap<u64, BTreeMap<Uuid, Cut>>> = Mutex::new(BTreeMap::new());

/// Records a cut of `blocks` from `holder` by the be-host this thread works for, replacing its
/// cuts before it.
pub fn record(blocks: impl IntoIterator<Item = (Uuid, Cut)>) {
    let shell = be_host_base::shell::current();
    let blocks: BTreeMap<Uuid, Cut> = blocks.into_iter().collect();
    let mut cuts = CUTS.lock().unwrap_or_else(PoisonError::into_inner);
    match blocks.is_empty() {
        true => cuts.remove(&shell),
        false => cuts.insert(shell, blocks),
    };
}

/// Uses up the record of `block`'s cut by the be-host this thread works for, if it has one.
pub fn take(block: Uuid) -> Option<Cut> {
    let shell = be_host_base::shell::current();
    let mut cuts = CUTS.lock().unwrap_or_else(PoisonError::into_inner);
    let own = cuts.get_mut(&shell)?;
    let cut = own.remove(&block);
    if own.is_empty() {
        cuts.remove(&shell);
    }
    cut
}

#[cfg(test)]
mod tests;
