//! What a guest is given and what it does with it, for whoever records it or gives it the same
//! again (projects/be3/guides/apps/runtime.md, Recording a guest). A step depends on the guest's
//! memory, the frames delivered to it and what its imports answer, and nothing else, so a `Tape`
//! hears exactly those: the frames, and each answer the host gives that the guest could not have
//! had from its own state.
//! Those are the gpu's, its clocks' and its randomness. The rest of what it calls (its transport,
//! its standard error, its empty environment) comes out alike by itself, and is not heard.

use std::{borrow::Cow, sync::Arc, time::Duration};

use be_wasm_canonical::List;
pub use be_wasm_guest_host::Wake;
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
    /// The memory it goes on with from where another tape copied it (`copied`), in place of the one
    /// its module begins with. It is not started then.
    fn resumes(&mut self) -> Option<Vec<u8>> {
        None
    }
    /// It is loaded, and `wake` has it step, though it has nothing to do.
    fn loaded(&mut self, _wake: Wake) {}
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
    /// interrupted is never heard to end. Answers whether it is to be given the app's memory, as
    /// this left it (`copied`).
    fn ended(&mut self, returned: bool, failure: Option<&str>) -> bool;
    /// The app's memory, which waits for this to copy it.
    fn copied(&mut self, _memory: &[u8]) {}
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
