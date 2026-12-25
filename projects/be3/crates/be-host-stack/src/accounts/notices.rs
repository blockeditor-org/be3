//! The server's notices to the account (`super::account_notices`), shown among the host's.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use be_host_base::notices;

#[derive(Default)]
struct Held {
    /// The host's notice (`be_host_base::notices`) each shows as, by its id on the server.
    shown: BTreeMap<u64, u64>,
    /// Those dismissed on this device, which stay hidden here though the server keeps them for the
    /// account's other devices.
    dismissed: BTreeSet<u64>,
}

thread_local! {
    /// The page's, which shows and dismisses them.
    static HELD: RefCell<Held> = RefCell::default();
}

/// Shows the account's notices `listed`, and lets go of those dismissed elsewhere.
pub fn show(listed: Vec<(u64, String)>) {
    HELD.with_borrow_mut(|held| {
        let kept = |id: &u64| listed.iter().any(|(listed, _)| listed == id);
        held.dismissed.retain(kept);
        for (_, gone) in held.shown.extract_if(.., |id, _| !kept(id)) {
            notices::dismiss(gone);
        }
        for (id, message) in listed {
            if !held.dismissed.contains(&id) {
                held.shown
                    .entry(id)
                    .or_insert_with(|| notices::tell(message));
            }
        }
    });
}

/// Lets go of the host's notice `shown`; answers the account's notice it showed, if it did, which
/// stays hidden on this device and which the caller dismisses on the server too.
pub fn dismiss(shown: u64) -> Option<u64> {
    notices::dismiss(shown);
    HELD.with_borrow_mut(|held| {
        let id = *held.shown.iter().find(|(_, notice)| **notice == shown)?.0;
        held.shown.remove(&id);
        held.dismissed.insert(id);
        Some(id)
    })
}

#[cfg(test)]
mod tests;
