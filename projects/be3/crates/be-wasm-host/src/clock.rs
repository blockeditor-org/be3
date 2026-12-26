//! The clock a granted instance's sleeps fire on (`be3:capabilities`' `timers.sleep-until`) and
//! its WASI monotonic clock reads: its host's frame clock. It follows the monotonic clock until
//! its host holds it (`hold`), as be-host does while drive's clock is stopped: it then stands
//! where the host put it, so a sleep fires only once the host moves it there, and its host reads
//! which sleeps wait and when each falls due (`pending`).

use std::{
    collections::BinaryHeap,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// A host's frame clock, shared by every instance it is handed to. Clones are the same clock,
/// and so is one handed to an instance of an app (`owned_by`), whose sleeps are counted
/// as that app's (`pending_of`).
#[derive(Clone)]
pub struct Clock {
    shared: Arc<Shared>,
    /// The app whose sleeps those set through it are, if any (`owned_by`).
    owner: Option<Arc<str>>,
}

impl Default for Clock {
    fn default() -> Self {
        // The monotonic clock starts here at the latest, so the instants its host holds it at,
        // which come after, read on it as they are.
        crate::wasi::origin();
        Self {
            shared: Arc::default(),
            owner: None,
        }
    }
}

#[derive(Default)]
struct Shared {
    timers: Mutex<Timers>,
    changed: Condvar,
}

#[derive(Default)]
struct Timers {
    /// Where the host holds it, in nanoseconds on the monotonic clock (`monotonic`).
    held: Option<u64>,
    /// The furthest it read, which it never reads behind.
    read: u64,
    /// How far ahead of the monotonic clock it runs once let go: as far as its host held it
    /// ahead (drive's `pause` moves a stopped clock past real time), so it runs on from there
    /// rather than standing still until the monotonic clock catches up. It never shrinks.
    offset: u64,
    due: BinaryHeap<Due>,
    order: u64,
    /// Whether a thread fires its sleeps: one runs while any wait.
    running: bool,
    /// How many of `due` were canceled since it was last compacted (`cancel`).
    canceled: usize,
    /// Where its host's wall clock stood, since the epoch, when the clock read the first
    /// number, while the host pins it (`pin_wall`).
    wall: Option<(u64, Duration)>,
}

struct Due {
    at: u64,
    /// The app that set it, if any (`Clock::owned_by`).
    owner: Option<Arc<str>>,
    order: u64,
    fire: Box<dyn FnOnce() + Send>,
    canceled: Arc<AtomicBool>,
}

impl PartialEq for Due {
    fn eq(&self, other: &Self) -> bool {
        (self.at, self.order) == (other.at, other.order)
    }
}

impl Eq for Due {}

impl PartialOrd for Due {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Due {
    // Soonest first in a max-heap.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (other.at, other.order).cmp(&(self.at, self.order))
    }
}

impl Timers {
    fn now(&mut self) -> u64 {
        let now = self
            .held
            .unwrap_or_else(|| crate::wasi::monotonic() + self.offset)
            .max(self.read);
        self.read = now;
        now
    }

    /// Takes what the sleeps it reached call, and drops the canceled sleeps at the front, which
    /// go as soon as they are the soonest rather than when they fall due.
    fn take_due(&mut self) -> Vec<Box<dyn FnOnce() + Send>> {
        let now = self.now();
        let mut fired = Vec::new();
        while let Some(due) = self.due.peek()
            && (due.at <= now || due.canceled.load(Ordering::Acquire))
        {
            if let Some(due) = self.due.pop()
                && !due.canceled.load(Ordering::Acquire)
            {
                fired.push(due.fire);
            }
        }
        fired
    }
}

impl Clock {
    fn lock(&self) -> MutexGuard<'_, Timers> {
        self.shared
            .timers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds it at `at`, the host's frame clock while it is stopped, firing the sleeps that
    /// reached it here, before it answers, so their instances are asked for a step before the
    /// host's frame waits on them; `None` lets it follow the monotonic clock again.
    pub fn hold(&self, at: Option<Instant>) {
        let held = at.map(nanoseconds);
        let mut timers = self.lock();
        if timers.held == held {
            return;
        }
        if held.is_none() {
            let read = timers.now();
            timers.offset = timers
                .offset
                .max(read.saturating_sub(crate::wasi::monotonic()));
        }
        timers.held = held;
        let fired = timers.take_due();
        drop(timers);
        self.shared.changed.notify_all();
        for fire in fired {
            fire();
        }
    }

    /// Has the wall clock WASI reads to its instances follow `wall`, the host's wall clock while
    /// a test pins it (drive's headless host), running on from there as this clock moves;
    /// `None` lets it read the system's again. A block stack an instance runs stamps its
    /// commits with it, which a server on the test's clock would refuse from the system's.
    pub fn pin_wall(&self, wall: Option<Duration>) {
        let mut timers = self.lock();
        timers.wall = wall.map(|wall| (timers.now(), wall));
    }

    /// Has it stand rather than follow the system's clocks, where its host neither holds it nor
    /// pins its wall clock: at the start of the monotonic clock, and of the epoch. An app loaded
    /// in a test's rounds stands its clock before it runs (`Wasi::app`), so none reads real time.
    pub(crate) fn stand(&self) {
        let mut timers = self.lock();
        timers.held.get_or_insert(0);
        timers.wall.get_or_insert((0, Duration::ZERO));
    }

    /// Where the wall clock stands, in nanoseconds since the epoch, while its host pins it
    /// (`pin_wall`).
    pub(crate) fn wall(&self) -> Option<u64> {
        let mut timers = self.lock();
        let (at, wall) = timers.wall?;
        let since = timers.now().saturating_sub(at);
        Some(
            u64::try_from(wall.as_nanos())
                .unwrap_or(u64::MAX)
                .saturating_add(since),
        )
    }

    /// The instant the monotonic clock WASI reads to guests counts its nanoseconds from.
    pub fn origin() -> Instant {
        crate::wasi::origin()
    }

    /// Where it stands now, in nanoseconds on the monotonic clock WASI reads to guests.
    pub fn now(&self) -> u64 {
        self.lock().now()
    }

    /// Blocks until it reads `at` (nanoseconds on the monotonic clock) or later, as a guest's
    /// own wait (`thread::sleep`, WASI's `poll_oneoff`) does: held, until its host moves it
    /// there; following the monotonic clock, as long as that takes. Wakes every `slice` to ask
    /// `stopped`, and gives up waiting once it answers true.
    pub(crate) fn wait_until(&self, at: u64, slice: Duration, stopped: impl Fn() -> bool) {
        let mut timers = self.lock();
        loop {
            let now = timers.now();
            if now >= at || stopped() {
                return;
            }
            let wait = match timers.held {
                // Only the host moves it: `hold` tells this wait when it does.
                Some(_) => slice,
                None => Duration::from_nanos(at - now).min(slice),
            };
            timers = self
                .shared
                .changed
                .wait_timeout(timers, wait)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// The same clock, handed to an instance of the app `owner`: the sleeps set through
    /// it are that app's (`pending_of`).
    pub fn owned_by(&self, owner: &str) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            owner: Some(Arc::from(owner)),
        }
    }

    /// When each sleep that has not fired falls due, soonest first: those a held clock waits
    /// for the host to reach.
    pub fn pending(&self) -> Vec<Instant> {
        self.pending_where(|_| true)
    }

    /// When each sleep the instances of the app `owner` set falls due, soonest first, as
    /// `pending`: what that app has next to do on the clock.
    pub fn pending_of(&self, owner: &str) -> Vec<Instant> {
        self.pending_where(|due| due.owner.as_deref() == Some(owner))
    }

    fn pending_where(&self, of: impl Fn(&Due) -> bool) -> Vec<Instant> {
        let timers = self.lock();
        let mut due: Vec<u64> = timers
            .due
            .iter()
            .filter(|due| !due.canceled.load(Ordering::Acquire) && of(due))
            .map(|due| due.at)
            .collect();
        drop(timers);
        due.sort_unstable();
        due.into_iter().map(instant).collect()
    }

    fn run(self) {
        let mut timers = self.lock();
        loop {
            // Held, its host fires what falls due as it moves it (`hold`), on its own thread, and
            // a sleep asked for at a time it reached fires in the step that asked (`at`): this
            // thread fires none, so when a held clock's sleep ends never depends on how fast
            // a thread ran.
            let fired = match timers.held {
                Some(_) => Vec::new(),
                None => timers.take_due(),
            };
            if !fired.is_empty() {
                drop(timers);
                for fire in fired {
                    fire();
                }
                timers = self.lock();
                continue;
            }
            let now = timers.now();
            let wait = match (timers.due.peek(), timers.held) {
                // Nothing waits: the thread goes, and the next sleep starts another.
                (None, _) => {
                    timers.running = false;
                    return;
                }
                // Held, only the host moves it.
                (Some(_), Some(_)) => None,
                (Some(due), None) => Some(Duration::from_nanos(due.at.saturating_sub(now))),
            };
            timers = match wait {
                Some(wait) => {
                    self.shared
                        .changed
                        .wait_timeout(timers, wait)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
                None => self
                    .shared
                    .changed
                    .wait(timers)
                    .unwrap_or_else(PoisonError::into_inner),
            };
        }
    }
}

impl be_wasm_capabilities_host::Timers for Clock {
    /// Calls `fire` once it reaches `at` nanoseconds, unless the flag it answers is set first.
    fn at(&self, at: u64, fire: Box<dyn FnOnce() + Send>) -> Arc<AtomicBool> {
        let canceled = Arc::new(AtomicBool::new(false));
        let mut timers = self.lock();
        // Held at or past it, it fires now, in the step that asked.
        if timers.held.is_some() && at <= timers.now() {
            drop(timers);
            fire();
            return canceled;
        }
        timers.order += 1;
        let order = timers.order;
        timers.due.push(Due {
            at,
            owner: self.owner.clone(),
            order,
            fire,
            canceled: Arc::clone(&canceled),
        });
        if !timers.running {
            let clock = self.clone();
            timers.running = std::thread::Builder::new()
                .name("wasm timers".to_owned())
                .spawn(move || {
                    be_wasm_thread_priority::normal();
                    clock.run();
                })
                .is_ok();
        }
        drop(timers);
        self.shared.changed.notify_all();
        canceled
    }

    /// Cancels the sleep `canceled` is the flag of: it lets go of it, and of what it holds (its
    /// instance's inbox), at once, whether or not it is the soonest.
    fn cancel(&self, canceled: &Arc<AtomicBool>) {
        canceled.store(true, Ordering::Release);
        let mut timers = self.lock();
        timers.canceled += 1;
        // Sorting the rest again costs more than one cancel saves, until they are most of it.
        if timers.canceled * 2 > timers.due.len() {
            timers
                .due
                .retain(|due| !due.canceled.load(Ordering::Acquire));
            timers.canceled = 0;
        }
        drop(timers);
        self.shared.changed.notify_all();
    }
}

/// `at` in nanoseconds on the monotonic clock WASI reads to guests.
fn nanoseconds(at: Instant) -> u64 {
    u64::try_from(
        at.saturating_duration_since(crate::wasi::origin())
            .as_nanos(),
    )
    .unwrap_or(u64::MAX)
}

/// The instant `at` nanoseconds on the monotonic clock WASI reads to guests is.
fn instant(at: u64) -> Instant {
    crate::wasi::origin() + Duration::from_nanos(at)
}

#[cfg(test)]
mod tests;
