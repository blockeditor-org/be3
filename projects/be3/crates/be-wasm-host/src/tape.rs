//! What a guest is given and what it does with it, for whoever records it or gives it the same
//! again (projects/be3/guides/apps/runtime.md, Recording a guest). A step depends on the guest's
//! memory, the frames delivered to it and what its imports answer, and nothing else, so a `Tape`
//! hears exactly those: the frames, and each answer the host gives that the guest could not have
//! had from its own state.
//! Those are the gpu's, its clocks' and its randomness. The rest of what it calls (its transport,
//! its standard error, its empty environment) comes out alike by itself, and is not heard.

use std::{
    borrow::Cow,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering, fence},
    },
    time::Duration,
};

use be_wasm_canonical::List;
use be_wasm_ops::{MethodId, method_id};

/// The clock a guest read, in nanoseconds; its argument says which.
pub const CLOCK: MethodId = method_id("wasi_snapshot_preview1#clock_time_get");
/// The random bytes a guest asked for; its argument says how many.
pub const RANDOM: MethodId = method_id("wasi_snapshot_preview1#random_get");
/// A guest waits on its clocks, which answers nothing.
pub const WAIT: MethodId = method_id("wasi_snapshot_preview1#poll_oneoff");

/// Gives the apps a host loads their tapes (`Host::with_recorder`).
pub trait Recorder: Send + Sync {
    /// The tape of an app about to load, if it is to have one.
    fn tape(&self, loading: Loading<'_>) -> Option<Box<dyn Tape>>;
}

/// Which recorder hears the apps of a host, and where those are among the apps it hears.
#[derive(Clone)]
pub struct Heard {
    pub by: Arc<dyn Recorder>,
    /// The ops of the `Instance`s from the first app to the one the host loads: none for that app.
    pub path: Vec<u64>,
}

impl Heard {
    /// The same for what that app spawns as `instance`.
    pub fn spawned(&self, instance: u64) -> Self {
        let path = self.path.iter().copied().chain([instance]);
        Self {
            by: Arc::clone(&self.by),
            path: path.collect(),
        }
    }
}

impl From<Arc<dyn Recorder>> for Heard {
    fn from(by: Arc<dyn Recorder>) -> Self {
        Self {
            by,
            path: Vec::new(),
        }
    }
}

/// An app about to load.
pub struct Loading<'a> {
    pub name: &'a str,
    /// Its host's `Heard::path`.
    pub path: &'a [u64],
    /// The SHA-256 of its module's bytes, which name the libraries it links by their own.
    pub module: [u8; 32],
    /// The most bytes its memory may hold, where its host set one.
    pub memory_limit: Option<usize>,
    /// What its wall clock says, since the Unix epoch.
    pub at: Duration,
}

/// Hears one app as it runs, or, playing back what another heard, answers it (`called`).
pub trait Tape: Send {
    /// The memory it goes on with from where another tape copied it (`Memory::copy`), in place of
    /// the one its module begins with. It is not started then.
    fn resumes(&mut self) -> Option<Vec<u8>> {
        None
    }
    /// It is loaded, and has this memory, where one can be read beside it.
    fn loaded(&mut self, _memory: Memory) {}
    /// Frames were put in its inbox.
    fn delivered(&mut self, frames: &[Vec<u8>]);
    /// One of its exports begins. `Call::Start` begins as the app loads, whose constructors run
    /// first.
    fn began(&mut self, call: Call);
    /// It calls its host. A tape being played answers it; one that records answers None, has the
    /// host answer it, and hears what that is (`answered`).
    fn called(&mut self, called: &Called<'_>) -> Option<Answer<'static>>;
    /// What its host answered the last call, `Nothing` last for one that returned no number.
    fn answered(&mut self, answer: Answer<'_>);
    /// It sent a frame.
    fn sent(&mut self, frame: &[u8]);
    /// What began ended: whether it returned, and why the app failed, if it did. One its host
    /// interrupted is never heard to end.
    fn ended(&mut self, returned: bool, failure: Option<&str>);
}

/// A guest's memory, which any thread may copy between the guest's calls while the guest waits for
/// nobody.
#[derive(Clone)]
pub struct Memory(Arc<Shared>);

struct Shared {
    /// It stays where it is as it grows (`engine::memories_stay_put`), and outlives its guest here.
    store: v8::SharedRef<v8::BackingStore>,
    /// How often the guest was called and returned: odd while it runs, and for good once a call
    /// did not return.
    calls: AtomicU64,
}

// a backing store may be read and dropped by any thread, and the bytes it holds are read as
// atomics (`copy`).
// unsafe(send-sync)
unsafe impl Send for Shared {}
// as above.
// unsafe(send-sync)
unsafe impl Sync for Shared {}

/// How many words are copied before it looks whether the guest was called meanwhile.
const PIECE: usize = 32 * 1024;

impl Memory {
    pub(crate) fn new(store: v8::SharedRef<v8::BackingStore>) -> Self {
        Self(Arc::new(Shared {
            store,
            calls: AtomicU64::new(0),
        }))
    }

    /// The guest is called.
    pub(crate) fn begin(&self) {
        self.0.calls.fetch_add(1, Ordering::Relaxed);
        fence(Ordering::Release);
    }

    /// It returned.
    pub(crate) fn end(&self) {
        self.0.calls.fetch_add(1, Ordering::Release);
    }

    pub fn size(&self) -> usize {
        self.0.store.byte_length()
    }

    /// Has `begin` write how many bytes it has to `into`, appends all of it, and answers between
    /// which calls that was, or None as soon as the guest is called, with part of it appended.
    pub fn copy(&self, into: &mut Vec<u8>, begin: fn(&mut Vec<u8>, usize)) -> Option<u64> {
        let calls = self.0.calls.load(Ordering::Acquire);
        if calls % 2 == 1 {
            return None;
        }
        // It may grow in a call, which makes this copy one that is thrown away.
        let size = self.size();
        begin(into, size);
        let words = size / size_of::<u64>();
        let from = self.0.store.data()?.as_ptr().cast::<AtomicU64>();
        into.reserve(words * size_of::<u64>());
        for start in (0..words).step_by(PIECE) {
            let count = PIECE.min(words - start);
            let length = into.len();
            // the words lie in the memory, whose pages are whole words and stay while `store`
            // does, and in the room reserved above; what the guest writes meanwhile is read as
            // atomics, and thrown away below.
            // unsafe(memory)
            unsafe {
                let to = into.as_mut_ptr().add(length).cast::<u64>();
                for word in 0..count {
                    let read = (*from.add(start + word)).load(Ordering::Relaxed);
                    to.add(word).write_unaligned(read);
                }
                into.set_len(length + count * size_of::<u64>());
            }
            fence(Ordering::Acquire);
            if !self.rests(calls) {
                return None;
            }
        }
        Some(calls)
    }

    /// Whether the guest was not called since a `copy` that answered `calls`.
    pub fn rests(&self, calls: u64) -> bool {
        self.0.calls.load(Ordering::Relaxed) == calls
    }
}

/// An export a guest is run by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Start,
    Step,
    Shutdown,
}

/// A guest's call of its host.
pub struct Called<'a> {
    /// `module#name`.
    pub import: MethodId,
    /// The bits of its core arguments, every NaN the same one.
    pub arguments: &'a [u64],
    /// Which of them are or may be pointers, a bit each from the lowest: those of a build of the
    /// guest that differs only in what it logs are others.
    pub pointers: u32,
}

/// What a host answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer<'a> {
    Nothing,
    /// The bits of the core value it returned.
    Number(u64),
    /// What it wrote where the guest asked for the result, and the lists in it, which the guest
    /// finds room for: no address of the guest's, so it can be written into another's memory.
    Written {
        head: Cow<'a, [u8]>,
        lists: Cow<'a, [List]>,
    },
    /// It stopped the guest, and why.
    Trap(Cow<'a, str>),
}
