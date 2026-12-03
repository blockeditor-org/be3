use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::Arc,
};

use be_sdk_api::{
    Watched,
    ops::{MethodId, Started},
};

pub trait WatchHost {
    fn published(&self, open: MethodId, value: Arc<Vec<u8>>);
    fn watched(&self, open: MethodId) -> bool;
    fn take_calls(&self, accept: &mut dyn FnMut(&Started) -> bool);
}

thread_local! {
    static PUBLISHED: RefCell<HashMap<MethodId, Arc<Vec<u8>>>> = RefCell::new(HashMap::new());
    static HOST: Cell<Option<&'static dyn WatchHost>> = const { Cell::new(None) };
    static OPENINGS: RefCell<HashMap<MethodId, u64>> = RefCell::new(HashMap::new());
    /// Counts each change published (`revision`).
    static REVISION: Cell<u64> = const { Cell::new(0) };
    /// Whether editors outside the host's runtimes hear what is published (`serve_forwarded`).
    static FORWARDED: Cell<bool> = const { Cell::new(false) };
}

/// How many changes were published so far: what an editor served outside the host's runtimes
/// (be-host-runtime's `Forwarded`) compares with the last it took, to take what is published
/// only when it changed.
pub fn revision() -> u64 {
    REVISION.with(Cell::get)
}

/// Says editors outside the host's runtimes hear what is published, each frame they are stepped
/// (a root's, which be-host-runtime's `Forwarded` serves): each change wakes the host for that
/// frame, however it was published, as the host's runtimes ask for one when they watch it.
pub fn serve_forwarded() {
    FORWARDED.with(|forwarded| forwarded.set(true));
}

pub fn serve(host: &'static dyn WatchHost) {
    HOST.with(|held| held.set(Some(host)));
}

/// Publishes `value` on the watch `W`, which must not be one the block stack publishes itself
/// (`STACK_OWNED`, through `publish_stack`): one that is is refused, so the host's copy of it
/// never reaches the stack's instance in place of the instance's own.
pub fn publish<W: Watched>(value: &W::Value) {
    debug_assert!(
        !STACK_OWNED.contains(&W::OPEN),
        "{} is the block stack's to publish, through publish_stack",
        W::INTERFACE
    );
    if STACK_OWNED.contains(&W::OPEN) {
        return;
    }
    // As the watch's `next` answers it (`be_sdk_api::Watch`).
    let bytes = be_sdk_api::ops::wire::encode::<be_sdk_api::ops::wire::Schema, _>(value);
    publish_encoded(W::OPEN, bytes);
}

/// The watches the block stack publishes itself, from the state of the account and organization
/// open (be-host-core's): wherever the stack runs, it publishes them there, so a host that relays
/// its published values to the stack's instance leaves them out (be-host-blocks'
/// `published::relayed_values`), and its own stack's never reach the instance's editors in place
/// of the instance's. Published only through `publish_stack`, which `publish` refuses them to.
pub const STACK_OWNED: [MethodId; 5] = [
    be_sdk_api::ContactsWatch::OPEN,
    be_sdk_api::RoleWatch::OPEN,
    be_sdk_api::LinkBaseWatch::OPEN,
    be_sdk_api::StorageUsageWatch::OPEN,
    be_sdk_api::MutesWatch::OPEN,
];

/// Publishes a watch the block stack publishes itself, which must be one of `STACK_OWNED`: the
/// one way they are published, and the only one each of them is.
pub fn publish_stack<W: Watched>(value: &W::Value) {
    debug_assert!(
        STACK_OWNED.contains(&W::OPEN),
        "{} is published by the stack, so it belongs in STACK_OWNED",
        W::INTERFACE
    );
    let bytes = be_sdk_api::ops::wire::encode::<be_sdk_api::ops::wire::Schema, _>(value);
    publish_encoded(W::OPEN, bytes);
}

/// Publishes `bytes` on the watch `open`, encoded as its `next` answers it: what another process
/// published, which reaches here as it was encoded there (`be3:stack`'s `publish`).
pub fn publish_encoded(open: MethodId, bytes: Vec<u8>) {
    let value = PUBLISHED.with(|published| {
        let mut published = published.borrow_mut();
        if published
            .get(&open)
            .is_some_and(|published| **published == bytes)
        {
            return None;
        }
        let value = Arc::new(bytes);
        published.insert(open, Arc::clone(&value));
        Some(value)
    });
    if value.is_some() {
        REVISION.with(|revision| revision.set(revision.get() + 1));
        if FORWARDED.with(Cell::get) {
            crate::host::wake();
        }
    }
    if let Some(value) = value
        && let Some(host) = HOST.with(Cell::get)
    {
        host.published(open, value);
    }
}

pub fn published() -> Vec<(MethodId, Arc<Vec<u8>>)> {
    PUBLISHED.with(|published| {
        published
            .borrow()
            .iter()
            .map(|(open, value)| (*open, Arc::clone(value)))
            .collect()
    })
}

/// Counts a watch opened by an editor; the host that serves watches calls it.
pub fn opened(open: MethodId) {
    OPENINGS.with(|openings| *openings.borrow_mut().entry(open).or_default() += 1);
}

/// How many watches of `W` have been opened, for a watch whose every opening starts something
/// (an input capture), which `watched` alone cannot tell from one kept open.
pub fn openings<W: Watched>() -> u64 {
    let own =
        OPENINGS.with(|openings| openings.borrow().get(&W::OPEN).copied().unwrap_or_default());
    let relayed: u64 = RELAYED.with(|relayed| {
        relayed
            .borrow()
            .values()
            .filter_map(|part| part.openings.get(&W::OPEN))
            .sum()
    });
    own + relayed
}

/// The watches opened here so far, each with how often (`opened`), which a process that hands
/// its editors' watches to another tells it (`relay_watching`).
pub fn all_openings() -> Vec<(MethodId, u64)> {
    let mut openings: Vec<_> = OPENINGS.with(|openings| {
        openings
            .borrow()
            .iter()
            .map(|(open, count)| (*open, *count))
            .collect()
    });
    openings.sort_unstable();
    openings
}

pub fn watched<W: Watched>() -> bool {
    HOST.with(Cell::get)
        .is_some_and(|host| host.watched(W::OPEN))
        || RELAYED.with(|relayed| {
            relayed
                .borrow()
                .values()
                .any(|part| part.opens.contains(&W::OPEN))
        })
}

pub fn take_calls<C>(accept: impl Fn(&Started) -> Option<C>) -> Vec<C> {
    let mut taken = Vec::new();
    let mut take = |called: &Started| match accept(called) {
        Some(call) => {
            taken.push(call);
            true
        }
        None => false,
    };
    if let Some(host) = HOST.with(Cell::get) {
        host.take_calls(&mut take);
    }
    RELAYED.with(|relayed| {
        let mut relayed = relayed.borrow_mut();
        let mut sources: Vec<_> = relayed.keys().copied().collect();
        sources.sort_unstable();
        for source in sources {
            if let Some(part) = relayed.get_mut(&source) {
                part.calls.retain(|called| !take(called));
            }
        }
    });
    taken
}

/// Where editors this process's `WatchHost` does not serve are served, whose watches and calls
/// reach here relayed (`relay_watching`, `relay_calls`): editors served for a root in this
/// process (`Forwarded`), or those of the block stack's instance, which its root relays.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Relayed {
    Forwarded,
    Instance,
}

/// What editors served from `Relayed` watch and called, which `watched`, `openings` and
/// `take_calls` read beside the `WatchHost`'s.
#[derive(Default)]
struct RelayedPart {
    opens: Vec<MethodId>,
    openings: HashMap<MethodId, u64>,
    /// At most `MAX_RELAYED_CALLS`, the oldest dropped first, as an editor's own queue is
    /// bounded.
    calls: std::collections::VecDeque<Started>,
}

/// How many calls relayed from one source wait to be taken, at most.
pub const MAX_RELAYED_CALLS: usize = 256;

thread_local! {
    static RELAYED: RefCell<HashMap<Relayed, RelayedPart>> = RefCell::new(HashMap::new());
}

/// The watches the editors served from `source` keep open (`opens`), and how often each was
/// opened there (`openings`, of a process that counts its own), in place of those said before.
pub fn relay_watching(
    source: Relayed,
    opens: impl IntoIterator<Item = MethodId>,
    openings: impl IntoIterator<Item = (MethodId, u64)>,
) {
    RELAYED.with(|relayed| {
        let mut relayed = relayed.borrow_mut();
        let part = relayed.entry(source).or_default();
        part.opens = opens.into_iter().collect();
        part.opens.sort_unstable();
        part.opens.dedup();
        part.openings = openings.into_iter().collect();
    });
}

/// Lets go of everything relayed from `source`: its watches, openings and calls not taken yet,
/// as what serves its editors went (a root that stopped, and its stack's instance with it).
pub fn forget_relayed(source: Relayed) {
    RELAYED.with(|relayed| relayed.borrow_mut().remove(&source));
}

/// Calls the editors served from `source` made, admitted there or by its relay, which
/// `take_calls` hands on after the `WatchHost`'s.
pub fn relay_calls(source: Relayed, calls: impl IntoIterator<Item = Started>) {
    RELAYED.with(|relayed| {
        let mut relayed = relayed.borrow_mut();
        let part = relayed.entry(source).or_default();
        part.calls.extend(calls);
        while part.calls.len() > MAX_RELAYED_CALLS {
            part.calls.pop_front();
        }
    });
}

#[cfg(test)]
mod tests;
