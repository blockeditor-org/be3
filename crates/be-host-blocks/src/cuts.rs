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

static CUTS: Mutex<BTreeMap<Uuid, Cut>> = Mutex::new(BTreeMap::new());

/// Records a cut of `blocks` from `holder`, replacing the cuts before it.
pub fn record(blocks: impl IntoIterator<Item = (Uuid, Cut)>) {
    *CUTS.lock().unwrap_or_else(PoisonError::into_inner) = blocks.into_iter().collect();
}

/// Uses up the record of `block`'s cut, if it has one.
pub fn take(block: Uuid) -> Option<Cut> {
    CUTS.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&block)
}
