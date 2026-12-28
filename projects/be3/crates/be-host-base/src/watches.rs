use std::{
    cell::Cell,
    collections::HashMap,
    sync::{
        Arc, Mutex, PoisonError, Weak,
        atomic::{AtomicU64, Ordering},
    },
    thread::ThreadId,
};

use be_sdk_api::{
    Watched,
    ops::{MethodId, Started},
};

thread_local! {
    /// Whether this thread serves editors that hear what is published (`serve_editors`).
    static SERVING: Cell<bool> = const { Cell::new(false) };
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

/// How many changes were published so far: what serves a root's editors
/// (be-host-blocks' `ServedApp`) compares with the last it took, to take what is published
/// only when it changed.
pub fn revision() -> u64 {
    with_store(|store| store.revision)
}

/// Says this thread serves a root's editors (be-host-blocks' `ServedApp`), which hear what is
/// published each time they are stepped: each change wakes the host for that step.
pub fn serve_editors() {
    SERVING.with(|serving| serving.set(true));
}

/// Publishes `value` on the watch `W`.
pub fn publish<W: Watched>(value: &W::Value) {
    // As the watch's `next` answers it (`be_sdk_api::Watch`).
    let bytes = be_sdk_api::ops::encode(value);
    publish_encoded(W::OPEN, bytes);
}

/// Publishes `bytes` on the watch `open`, encoded as its `next` answers it: what another process
/// published, which reaches here as it was encoded there (`be3:stack`'s `publish`).
pub fn publish_encoded(open: MethodId, bytes: Vec<u8>) {
    let changed = with_store(|store| {
        if store
            .values
            .get(&open)
            .is_some_and(|published| **published == bytes)
        {
            return false;
        }
        store.values.insert(open, Arc::new(bytes));
        store.revision += 1;
        true
    });
    if changed {
        if SERVING.with(Cell::get) {
            crate::host::wake();
        }
        changed_for_granted(open);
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

/// How many watches of `W` have been opened, for a watch whose every opening starts something
/// (an input capture), which `watched` alone cannot tell from one kept open.
pub fn openings<W: Watched>() -> u64 {
    with_granted(|part| part.openings.get(&W::OPEN).copied().unwrap_or(0))
        .into_iter()
        .sum()
}

pub fn watched<W: Watched>() -> bool {
    with_granted(|part| part.opens.contains_key(&W::OPEN))
        .into_iter()
        .any(|open| open)
}

/// Takes the calls `accept` takes of the granted parts'. `accept`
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
    with_granted(|part| part.calls.retain(|called| !take(called)));
    taken
}

/// How many calls of one method a granted part keeps for the platform to take, at most: one more
/// is refused (`GrantedPart::call`), as an editor's own queue is bounded.
pub const MAX_GRANTED_CALLS: usize = 64;

/// What an instance granted the platform's interfaces watches and calls, answered on its own
/// thread (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md): `watched`,
/// `openings` and `take_calls` read it, and a change published asks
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
        note_asked();
    }

    /// Closes a watch of `open` it opened.
    pub fn close(&mut self, open: MethodId) {
        if let Some(count) = self.opens.get_mut(&open) {
            *count -= 1;
            if *count == 0 {
                self.opens.remove(&open);
                note_asked();
            }
        }
    }

    /// Holds open exactly the watches `opens`, one each, in place of what it held: what a process
    /// gathers of editors it serves itself, whose openings their own serving counts. Whether they
    /// are others than it held.
    pub fn watching(&mut self, opens: impl IntoIterator<Item = MethodId>) -> bool {
        let opens = opens.into_iter().map(|open| (open, 1)).collect();
        let others = self.opens != opens;
        self.opens = opens;
        if others {
            note_asked();
        }
        others
    }

    /// Closes every watch of `open`, as one it may no longer hold (a shell-only watch once it is
    /// not the shell's). Its `openings` stay counted: they were opened.
    pub fn close_all(&mut self, open: MethodId) {
        self.opens.remove(&open);
        note_asked();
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
        note_asked();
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

/// How many times what the granted parts watch changed or one called, of any scope: what a host that
/// polls them (`watched`, `take_calls`) looks at again only once it grew.
static ASKED: AtomicU64 = AtomicU64::new(0);

pub fn asked() -> u64 {
    ASKED.load(Ordering::Acquire)
}

fn note_asked() {
    ASKED.fetch_add(1, Ordering::AcqRel);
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
