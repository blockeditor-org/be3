//! Cut records: a cut of block references is recorded here, not in the clip,
//! so only the host can say a paste moves a block. The first paste of a block
//! uses its record up; later pastes add references.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use uuid::Uuid;

/// The blocks each be-host (`be_host_base::shell`) cut last, each with what it was cut from: a
/// block cut on one device of an account pastes as a reference on another, even when both run in
/// one process.
static CUTS: Mutex<BTreeMap<u64, BTreeMap<Uuid, Uuid>>> = Mutex::new(BTreeMap::new());

/// Records a cut of `blocks` from `holder` by the be-host this thread works for, replacing its
/// cuts before it.
pub fn record(blocks: Vec<Uuid>, holder: Uuid) {
    let shell = be_host_base::shell::current();
    let blocks: BTreeMap<Uuid, Uuid> = blocks.into_iter().map(|block| (block, holder)).collect();
    let mut cuts = CUTS.lock().unwrap_or_else(PoisonError::into_inner);
    match blocks.is_empty() {
        true => cuts.remove(&shell),
        false => cuts.insert(shell, blocks),
    };
}

/// The block the be-host this thread works for cut `block` from, if it did, leaving the record.
pub fn holder(block: Uuid) -> Option<Uuid> {
    let cuts = CUTS.lock().unwrap_or_else(PoisonError::into_inner);
    (cuts.get(&be_host_base::shell::current())?.get(&block)).copied()
}

/// Uses up the record of `block`'s cut, answering what it was cut from.
pub fn take(block: Uuid) -> Option<Uuid> {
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
