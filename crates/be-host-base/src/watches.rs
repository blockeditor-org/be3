use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError, Weak},
    thread::ThreadId,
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
    static HOST: Cell<Option<&'static dyn WatchHost>> = const { Cell::new(None) };
    static OPENINGS: RefCell<HashMap<MethodId, u64>> = RefCell::new(HashMap::new());
    /// Whether editors outside the host's runtimes hear what is published (`serve_forwarded`).
    static FORWARDED: Cell<bool> = const { Cell::new(false) };
}

/// What is published, by watch, and how many changes were (`revision`), of the thread that
/// publishes it (the host's): readable from any thread, as an instance granted the platform's
/// interfaces answers its watches on its own (`GrantedPart::value`). Kept by publishing thread,
/// so tests that each publish on their own thread never see each other's.
#[derive(Default)]
struct Store {
    values: HashMap<MethodId, Arc<Vec<u8>>>,
    revision: u64,
}

static STORES: Mutex<Option<HashMap<ThreadId, Store>>> = Mutex::new(None);

/// `act` on the store of `scope`, the thread that publishes it.
fn with_store_of<R>(scope: ThreadId, act: impl FnOnce(&mut Store) -> R) -> R {
    act(STORES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .entry(scope)
        .or_default())
}

/// `act` on this thread's store.
fn with_store<R>(act: impl FnOnce(&mut Store) -> R) -> R {
    with_store_of(std::thread::current().id(), act)
}

/// How many changes were published so far: what an editor served outside the host's runtimes
/// (be-host-runtime's `Forwarded`) compares with the last it took, to take what is published
/// only when it changed.
pub fn revision() -> u64 {
    with_store(|store| store.revision)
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
    let value = with_store(|store| {
        if store
            .values
            .get(&open)
            .is_some_and(|published| **published == bytes)
        {
            return None;
        }
        let value = Arc::new(bytes);
        store.values.insert(open, Arc::clone(&value));
        store.revision += 1;
        Some(value)
    });
    if value.is_some() {
        if FORWARDED.with(Cell::get) {
            crate::host::wake();
        }
        changed_for_granted(open);
    }
    if let Some(value) = value
        && let Some(host) = HOST.with(Cell::get)
    {
        host.published(open, value);
    }
}

pub fn published() -> Vec<(MethodId, Arc<Vec<u8>>)> {
    with_store(|store| {
        store
            .values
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
    let granted: u64 = with_granted(|part| part.openings.get(&W::OPEN).copied().unwrap_or(0))
        .into_iter()
        .sum();
    own + relayed + granted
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
        || with_granted(|part| part.opens.contains_key(&W::OPEN))
            .into_iter()
            .any(|open| open)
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
    with_granted(|part| part.calls.retain(|called| !take(called)));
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

/// How many calls of one method a granted part keeps for the platform to take, at most: one more
/// is refused (`GrantedPart::call`), as an editor's own queue is bounded.
pub const MAX_GRANTED_CALLS: usize = 64;

/// What an instance granted the platform's interfaces watches and calls, answered on its own
/// thread (decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md): `watched`,
/// `openings` and `take_calls` read it beside the `WatchHost`'s, and a change published asks
/// it for a step (`wake`) while it holds that watch open.
pub struct GrantedPart {
    /// The thread that publishes what it watches, which made it (`granted_part`).
    scope: ThreadId,
    /// The watches it holds open, each with how many of its watches hold it.
    opens: HashMap<MethodId, usize>,
    openings: HashMap<MethodId, u64>,
    calls: Vec<Started>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl GrantedPart {
    /// The value published on the watch `open`, if any, by the thread that made the part: read
    /// from the instance's own thread.
    pub fn value(&self, open: MethodId) -> Option<Arc<Vec<u8>>> {
        with_store_of(self.scope, |store| store.values.get(&open).cloned())
    }

    /// Asks for a step of its instance (`wake`) whenever a watch it holds open changes.
    pub fn wake_with(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.wake = Some(wake);
    }

    /// Opens a watch of `open`, counted as an opening (`openings`).
    pub fn open(&mut self, open: MethodId) {
        *self.opens.entry(open).or_default() += 1;
        *self.openings.entry(open).or_default() += 1;
    }

    /// Closes a watch of `open` it opened.
    pub fn close(&mut self, open: MethodId) {
        if let Some(count) = self.opens.get_mut(&open) {
            *count -= 1;
            if *count == 0 {
                self.opens.remove(&open);
            }
        }
    }

    /// Closes every watch of `open`, as one it may no longer hold (a shell-only watch once it is
    /// not the shell's). Its `openings` stay counted: they were opened.
    pub fn close_all(&mut self, open: MethodId) {
        self.opens.remove(&open);
    }

    /// Queues `started` for the platform to take (`take_calls`). False, and not queued, once
    /// `MAX_GRANTED_CALLS` of its method wait. `call_granted` queues and wakes the host.
    fn call(&mut self, started: Started) -> bool {
        let waiting = self
            .calls
            .iter()
            .filter(|queued| queued.method == started.method)
            .count();
        if waiting >= MAX_GRANTED_CALLS {
            return false;
        }
        self.calls.push(started);
        true
    }

    /// Drops the calls it queued that `drop` names, not taken yet.
    pub fn drop_calls(&mut self, mut drop: impl FnMut(&Started) -> bool) {
        self.calls.retain(|called| !drop(called));
    }
}

/// The granted parts, each held by its instance's interface: one whose instance stopped is
/// forgotten as its last `Arc` goes.
static GRANTED: Mutex<Vec<Weak<Mutex<GrantedPart>>>> = Mutex::new(Vec::new());

/// A granted part of its own for an instance's interface, which the host reads until the
/// interface lets it go.
pub fn granted_part() -> Arc<Mutex<GrantedPart>> {
    let part = Arc::new(Mutex::new(GrantedPart {
        scope: std::thread::current().id(),
        opens: HashMap::new(),
        openings: HashMap::new(),
        calls: Vec::new(),
        wake: None,
    }));
    GRANTED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(Arc::downgrade(&part));
    part
}

/// Queues `started` on `part` for the platform to take (`take_calls`), then wakes the host for
/// it, once the part's lock is let go (a waker may take the calls). False, and not queued, once
/// `MAX_GRANTED_CALLS` of its method wait.
pub fn call_granted(part: &Mutex<GrantedPart>, started: Started) -> bool {
    let queued = part
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .call(started);
    if queued {
        crate::host::wake();
    }
    queued
}

/// `read` of each granted part still held that this thread made (whose published values it
/// watches), forgetting those let go.
fn with_granted<R>(mut read: impl FnMut(&mut GrantedPart) -> R) -> Vec<R> {
    let scope = std::thread::current().id();
    let parts: Vec<Arc<Mutex<GrantedPart>>> = {
        let mut granted = GRANTED.lock().unwrap_or_else(PoisonError::into_inner);
        granted.retain(|part| part.strong_count() > 0);
        granted.iter().filter_map(Weak::upgrade).collect()
    };
    parts
        .iter()
        .filter_map(|part| {
            let mut part = part.lock().unwrap_or_else(PoisonError::into_inner);
            (part.scope == scope).then(|| read(&mut part))
        })
        .collect()
}

/// Asks each granted part holding `open` open for a step, to set what was just published.
fn changed_for_granted(open: MethodId) {
    let wakes: Vec<_> = with_granted(|part| {
        part.opens
            .contains_key(&open)
            .then(|| part.wake.clone())
            .flatten()
    });
    for wake in wakes.into_iter().flatten() {
        wake();
    }
}

#[cfg(test)]
mod tests;
