//! The server's notices to the account (`super::account_notices`), shown among the host's.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};

use be_host_base::notices;

struct Held {
    /// The host's notice (`be_host_base::notices`) each shows as, by its id on the server. Those
    /// that say the same show as one.
    shown: BTreeMap<u64, u64>,
    /// Those dismissed on this device, which stay hidden here though the server keeps them for the
    /// account's other devices.
    dismissed: BTreeSet<u64>,
}

static HELD: Mutex<Held> = Mutex::new(Held {
    shown: BTreeMap::new(),
    dismissed: BTreeSet::new(),
});

/// Shows the account's notices `listed`, and lets go of those dismissed elsewhere.
pub fn show(listed: Vec<(u64, String)>) {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let kept = |id: &u64| listed.iter().any(|(listed, _)| listed == id);
    held.dismissed.retain(kept);
    let gone: Vec<u64> = held
        .shown
        .extract_if(.., |id, _| !kept(id))
        .map(|(_, shown)| shown)
        .collect();
    for shown in gone {
        if !held.shown.values().any(|kept| *kept == shown) {
            notices::dismiss(shown);
        }
    }
    for (id, message) in listed {
        if !held.dismissed.contains(&id) && !held.shown.contains_key(&id) {
            held.shown.insert(id, notices::refuse(message));
        }
    }
}

/// Lets go of the host's notice `shown`; answers the account's notices it showed, which stay hidden
/// on this device and which the caller dismisses on the server too.
pub fn dismiss(shown: u64) -> Vec<u64> {
    notices::dismiss(shown);
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let ids: Vec<u64> = held
        .shown
        .extract_if(.., |_, notice| *notice == shown)
        .map(|(id, _)| id)
        .collect();
    held.dismissed.extend(&ids);
    ids
}

#[cfg(test)]
mod tests;
