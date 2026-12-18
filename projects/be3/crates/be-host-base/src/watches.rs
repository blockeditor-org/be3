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

/// One store per publishing thread: the host's, and in tests each test's.
static STORES: Mutex<Option<HashMap<ThreadId, Store>>> = Mutex::new(None);

/// Whose published values a granted part reads and whose host reads it: the thread that
/// publishes them, captured there (`publishing_scope`) as the host grants an instance, never on
/// the instance's own thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope(ThreadId);

/// The scope of what this thread publishes, for a part it grants an instance whose own thread
/// answers it (`granted_part`).
pub fn publishing_scope() -> Scope {
    Scope(std::thread::current().id())
}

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

/// Forgets what this thread published, as a be-host on it goes: one started on it again (a test's
/// in-process host, restarted) publishes from nothing, as one in a process of its own does.
pub fn forget() {
    if let Some(stores) = STORES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
    {
        stores.remove(&std::thread::current().id());
    }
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
/// open (be-host-core's): wherever the stack runs, it publishes them there, for the editors that
/// process serves, and they are no platform grant's
/// (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md). Published only through
/// `publish_stack`, which `publish` refuses them to.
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
    let granted: u64 = with_granted(|part| part.openings.get(&W::OPEN).copied().unwrap_or(0))
        .into_iter()
        .sum();
    own + granted
}

pub fn watched<W: Watched>() -> bool {
    HOST.with(Cell::get)
        .is_some_and(|host| host.watched(W::OPEN))
        || with_granted(|part| part.opens.contains_key(&W::OPEN))
            .into_iter()
            .any(|open| open)
}

/// Takes the calls `accept` takes, the host's runtimes' and then the granted parts'. `accept`
/// runs under a granted part's lock, so it must not call `call_granted`.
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
    with_granted(|part| part.calls.retain(|called| !take(called)));
    taken
}

/// How many calls of one method a granted part keeps for the platform to take, at most: one more
/// is refused (`GrantedPart::call`), as an editor's own queue is bounded.
pub const MAX_GRANTED_CALLS: usize = 64;

/// What an instance granted the platform's interfaces watches and calls, answered on its own
/// thread (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md): `watched`,
/// `openings` and `take_calls` read it beside the `WatchHost`'s, and a change published asks
/// it for a step (`wake`) while it holds that watch open.
pub struct GrantedPart {
    /// The thread that publishes what it watches and reads it (`granted_part`).
    scope: Scope,
    /// The watches it holds open, each with how many of its watches hold it.
    opens: HashMap<MethodId, usize>,
    openings: HashMap<MethodId, u64>,
    calls: Vec<Started>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl GrantedPart {
    /// The value published on the watch `open`, if any, in its publishing scope's store: read
    /// from the instance's own thread.
    pub fn value(&self, open: MethodId) -> Option<Arc<Vec<u8>>> {
        with_store_of(self.scope.0, |store| store.values.get(&open).cloned())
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

    /// Holds open exactly the watches `opens`, one each, in place of what it held: what a process
    /// gathers of editors it serves itself, whose openings their own serving counts.
    pub fn watching(&mut self, opens: impl IntoIterator<Item = MethodId>) {
        self.opens = opens.into_iter().map(|open| (open, 1)).collect();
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
static GRANTED: Mutex<Vec<(Scope, Weak<Mutex<GrantedPart>>)>> = Mutex::new(Vec::new());

/// A granted part of its own for an instance's interface, which reads what `scope` publishes
/// and which that scope's host reads until the interface lets it go: made wherever the interface
/// is, its scope captured on the host's thread (`publishing_scope`).
pub fn granted_part(scope: Scope) -> Arc<Mutex<GrantedPart>> {
    let part = Arc::new(Mutex::new(GrantedPart {
        scope,
        opens: HashMap::new(),
        openings: HashMap::new(),
        calls: Vec::new(),
        wake: None,
    }));
    GRANTED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push((scope, Arc::downgrade(&part)));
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

/// Queues `started` on `part` as `call_granted` does, only if `admit` holds when checked under
/// the part's lock: what a call that may be revoked meanwhile (a shell-only call) is queued with,
/// so a revocation that drops the part's calls under that lock after it changed what `admit`
/// reads leaves none of them queued.
pub fn call_granted_if(
    part: &Mutex<GrantedPart>,
    started: Started,
    admit: impl FnOnce() -> bool,
) -> bool {
    let queued = {
        let mut part = part.lock().unwrap_or_else(PoisonError::into_inner);
        admit() && part.call(started)
    };
    if queued {
        crate::host::wake();
    }
    queued
}

/// `read` of each granted part still held whose publishing scope is this thread's, forgetting
/// those let go.
fn with_granted<R>(mut read: impl FnMut(&mut GrantedPart) -> R) -> Vec<R> {
    let scope = publishing_scope();
    // Only this scope's are upgraded, so another scope's let go is not kept alive meanwhile.
    let parts: Vec<Arc<Mutex<GrantedPart>>> = {
        let mut granted = GRANTED.lock().unwrap_or_else(PoisonError::into_inner);
        granted.retain(|(_, part)| part.strong_count() > 0);
        granted
            .iter()
            .filter(|(part_scope, _)| *part_scope == scope)
            .filter_map(|(_, part)| part.upgrade())
            .collect()
    };
    parts
        .iter()
        .map(|part| read(&mut part.lock().unwrap_or_else(PoisonError::into_inner)))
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
