//! Ends a step of the root that never does: the root is stepped on its host's thread, which
//! nothing else would free. A thread of its own interrupts a step still under way after
//! `be_wasm_guest_host::STEP_TIMEOUT`, as an endless loop is.
//!
//! It looks a few times within that and counts its looks, not the time between them: a process
//! the system froze in the middle of a step, as Android does an app's, loses it one look. It
//! rests, waking for nothing, once no step ran between two.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::{self, Thread},
    time::{Duration, Instant},
};

/// How often it looks at a step before it interrupts it.
const LOOKS: u32 = 10;

pub(crate) struct Watch {
    shared: Arc<Shared>,
    thread: Thread,
    timeout: Duration,
}

#[derive(Default)]
struct Shared {
    /// Counts each step's start and its end, so it is odd while one is under way.
    steps: AtomicU64,
    /// Whether the thread rests until the next step.
    rests: AtomicBool,
    interrupted: AtomicBool,
    gone: AtomicBool,
}

impl Watch {
    /// Watches the steps run in `step`, and calls `interrupt` in one that takes `timeout`.
    pub(crate) fn start(
        timeout: Duration,
        interrupt: impl FnOnce() + Send + 'static,
    ) -> Result<Self, String> {
        let shared = Arc::new(Shared::default());
        let watched = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("root watch".to_owned())
            .spawn(move || {
                if watched.hung(timeout / LOOKS) {
                    watched.interrupted.store(true, Ordering::SeqCst);
                    interrupt();
                }
            })
            .map_err(|why| format!("the thread that watches the root did not start: {why}"))?;
        Ok(Self {
            shared,
            thread: thread.thread().clone(),
            timeout,
        })
    }

    pub(crate) fn step<T>(&self, step: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        self.shared.steps.fetch_add(1, Ordering::SeqCst);
        if self.shared.rests.load(Ordering::SeqCst) {
            self.thread.unpark();
        }
        let stepped = step();
        self.shared.steps.fetch_add(1, Ordering::SeqCst);
        stepped.map_err(|why| match self.shared.interrupted.load(Ordering::SeqCst) {
            true => format!("a step of it did not end in {:?}", self.timeout),
            false => why,
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.shared.gone.store(true, Ordering::SeqCst);
        self.thread.unpark();
    }
}

impl Shared {
    fn gone(&self) -> bool {
        self.gone.load(Ordering::SeqCst)
    }

    /// Answers whether a step hung, `LOOKS` looks `apart` long, or that nothing is watched any
    /// more.
    fn hung(&self, apart: Duration) -> bool {
        let mut seen = 0;
        let mut looks = 0;
        while !self.gone() {
            let step = self.steps.load(Ordering::SeqCst);
            let under_way = step % 2 == 1;
            if step != seen {
                (seen, looks) = (step, 0);
            } else if under_way {
                looks += 1;
                if looks == LOOKS {
                    return true;
                }
            } else {
                self.rest(step);
                continue;
            }
            let until = Instant::now() + apart;
            while !self.gone() {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                thread::park_timeout(left);
            }
        }
        false
    }

    /// Rests until a step after `step` begins, or something else wakes it.
    fn rest(&self, step: u64) {
        self.rests.store(true, Ordering::SeqCst);
        if self.steps.load(Ordering::SeqCst) == step && !self.gone() {
            thread::park();
        }
        self.rests.store(false, Ordering::SeqCst);
    }
}
