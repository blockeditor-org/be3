//! Rounds (plans/a_deterministic_test_host.md, Rounds): a scheduler the guests a test spawns
//! step under, through be-wasm-guest-host's `Pacer` seam, in place of each running a step as soon
//! as it is asked. Each round every guest with a step to run steps once, each on its own thread
//! as in production, one at a time or all at once; what they produce is held until every step of
//! the round returned, then released to their spawners, guest by guest in the order they joined.
//! A guest's step depends only on its state and what it was handed, so a round's outcome is the
//! same however its threads raced, and one at a time or in parallel give the same trace.
//!
//! The canonical schedule steps every guest with a step each round (Seeds). A seeded one holds a
//! guest's step back a round, as a slow thread would, by a hash of the seed and a stable name for
//! the decision (the guest's name and its step's number, `Schedule::holds`), never a draw from
//! one stream, so a change in one guest leaves the decisions about the others as they were.
//!
//! What runs on tokio, as be-server does, runs on a [`Polled`] runtime (`Rounds::poll`), which
//! each round polls on the spawner's thread until nothing in it is ready, before its guests step.

mod polled;

pub use polled::Polled;

use std::{
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use be_wasm_guest_host::{
    Wake,
    thread::{Gate, Pacer},
};

/// Which steps a round holds back.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Schedule {
    /// Every guest with a step steps each round.
    #[default]
    Canonical,
    /// A step waits one round when a hash of the seed, the guest's name and the step's number
    /// says so (one in three).
    Seeded(u64),
}

impl Schedule {
    /// Whether the step `step` of the guest named `guest` waits a round.
    pub fn holds(self, guest: &str, step: u64) -> bool {
        match self {
            Self::Canonical => false,
            Self::Seeded(seed) => {
                let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
                let named = seed
                    .to_le_bytes()
                    .into_iter()
                    .chain(guest.bytes())
                    .chain(step.to_le_bytes());
                for byte in named {
                    hash ^= u64::from(byte);
                    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
                }
                hash % 3 == 0
            }
        }
    }
}

/// How a round runs the steps it picked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Run {
    /// Each step runs alone, in the order the guests joined.
    OneAtATime,
    /// Every step runs at once, each on its own thread.
    Parallel,
}

/// A step a round ran: which round, which guest (its name and the order it joined in) and the
/// step's number within that guest, its start the first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stepped {
    pub round: u64,
    pub guest: String,
    pub joined: usize,
    pub step: u64,
}

/// The scheduler: a `Pacer` to spawn guests under (`be_wasm_guest_host::thread::paced`).
#[derive(Clone)]
pub struct Rounds(Arc<Inner>);

struct Inner {
    state: Mutex<State>,
    changed: Condvar,
    /// The tokio runtime each round polls first (`Rounds::poll`).
    polled: Mutex<Option<Polled>>,
}

struct State {
    run: Run,
    schedule: Schedule,
    round: u64,
    guests: Vec<Guest>,
    trace: Vec<Stepped>,
    /// Whether a round is running: rounds run one at a time, on the spawner's thread.
    rounding: bool,
}

struct Guest {
    name: String,
    /// Wakes its spawner for what is released (`Pacer::join`).
    released_wake: Wake,
    /// Steps asked for and not yet run.
    wanted: u64,
    /// Steps the round let run that its thread has yet to enter.
    permits: u64,
    /// Steps let run that have yet to leave.
    in_flight: u64,
    /// What steps produced that its spawner may take.
    released: u64,
    /// Steps run, its start the first.
    steps: u64,
    /// The step the schedule held back a round, which the next round runs.
    held: Option<u64>,
    closed: bool,
}

impl Rounds {
    pub fn new(run: Run) -> Self {
        Self::scheduled(run, Schedule::Canonical)
    }

    pub fn scheduled(run: Run, schedule: Schedule) -> Self {
        Self(Arc::new(Inner {
            state: Mutex::new(State {
                run,
                schedule,
                round: 0,
                guests: Vec::new(),
                trace: Vec::new(),
                rounding: false,
            }),
            changed: Condvar::new(),
            polled: Mutex::new(None),
        }))
    }

    /// Has each round first poll `polled` until nothing in it is ready (a server in process, its
    /// clients), on the spawner's thread as the round runs, so what it does falls between the
    /// guests' steps in the same place every run.
    pub fn poll(&self, polled: Polled) {
        *self.0.polled.lock().unwrap_or_else(PoisonError::into_inner) = Some(polled);
    }

    /// The runtime each round polls (`poll`): to spawn on it, run a future on it or move its
    /// clock, between rounds.
    pub fn polled(&self) -> impl std::ops::DerefMut<Target = Polled> + '_ {
        PolledGuard(self.0.polled.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// What the rounds ran so far, in order.
    pub fn trace(&self) -> Vec<Stepped> {
        self.0.lock().trace.clone()
    }

    /// Whether some guest has a step to run.
    pub fn wanted(&self) -> bool {
        self.0.lock().guests.iter().any(Guest::ready)
    }

    /// Runs one round: every guest with a step to run (and that the schedule does not hold back,
    /// a step at most one round) steps once, and what each produced is released at the barrier,
    /// once every step returned. Answers how many steps it ran, or why it gave up: a step that
    /// ran past `STEP_TIMEOUT` of wall time, which only fails the test.
    /// Rounds run one at a time, from the spawner's thread: a second caller while one runs (a
    /// guest's own thread among them, which the round would wait on) is refused.
    pub fn round(&self) -> Result<usize, String> {
        {
            let mut state = self.0.lock();
            if state.rounding {
                return Err(
                    "a round is already running: rounds run one at a time, from the spawner's \
                     thread, never from a guest's"
                        .to_owned(),
                );
            }
            state.rounding = true;
        }
        if let Some(polled) = self
            .0
            .polled
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
        {
            polled.settle();
        }
        let ran = self.run_round();
        self.0.lock().rounding = false;
        ran
    }

    fn run_round(&self) -> Result<usize, String> {
        let inner = &self.0;
        let mut state = inner.lock();
        state.round += 1;
        let round = state.round;
        let schedule = state.schedule;
        let mut picked = Vec::new();
        for at in 0..state.guests.len() {
            let guest = &mut state.guests[at];
            if !guest.ready() {
                continue;
            }
            let next = guest.steps + 1;
            if guest.held != Some(next) && schedule.holds(&guest.name, next) {
                guest.held = Some(next);
                continue;
            }
            picked.push(at);
        }
        for &at in &picked {
            let guest = &mut state.guests[at];
            guest.wanted -= 1;
            guest.steps += 1;
            let stepped = Stepped {
                round,
                guest: guest.name.clone(),
                joined: at,
                step: guest.steps,
            };
            state.trace.push(stepped);
        }
        let groups: Vec<Vec<usize>> = match state.run {
            Run::OneAtATime => picked.iter().map(|&at| vec![at]).collect(),
            Run::Parallel => vec![picked.clone()],
        };
        for group in groups {
            for &at in &group {
                let guest = &mut state.guests[at];
                guest.permits += 1;
                guest.in_flight += 1;
            }
            inner.changed.notify_all();
            let give_up = Instant::now() + be_wasm_guest_host::STEP_TIMEOUT;
            while let Some(&at) = group.iter().find(|&&at| {
                let guest = &state.guests[at];
                guest.in_flight > 0 && !guest.closed
            }) {
                let left = give_up.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(format!(
                        "{}'s step in round {round} ran past {} s",
                        state.guests[at].name,
                        be_wasm_guest_host::STEP_TIMEOUT.as_secs()
                    ));
                }
                state = inner
                    .changed
                    .wait_timeout(state, left)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
        }
        // The barrier: what the round's steps produced reaches their spawners, in join order.
        let mut wakes = Vec::with_capacity(picked.len());
        for &at in &picked {
            let guest = &mut state.guests[at];
            guest.released += 1;
            wakes.push(Arc::clone(&guest.released_wake));
        }
        inner.changed.notify_all();
        drop(state);
        be_wasm_guest_host::bell::ring();
        for wake in wakes {
            wake();
        }
        Ok(picked.len())
    }
}

/// The runtime a `Rounds` polls, while it is lent out.
struct PolledGuard<'a>(MutexGuard<'a, Option<Polled>>);

impl std::ops::Deref for PolledGuard<'_> {
    type Target = Polled;

    fn deref(&self) -> &Polled {
        self.0
            .as_ref()
            .expect("the rounds poll a runtime (`Rounds::poll`)")
    }
}

impl std::ops::DerefMut for PolledGuard<'_> {
    fn deref_mut(&mut self) -> &mut Polled {
        self.0
            .as_mut()
            .expect("the rounds poll a runtime (`Rounds::poll`)")
    }
}

impl Guest {
    /// Takes what one step produced, or the end once it closed with nothing left.
    fn take(&mut self) -> bool {
        match self.released {
            0 => self.closed,
            _ => {
                self.released -= 1;
                true
            }
        }
    }

    fn ready(&self) -> bool {
        self.wanted > 0 && !self.closed
    }
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed
            .wait(state)
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl Pacer for Rounds {
    fn round(&self) -> Result<bool, String> {
        let ran = Rounds::round(self)?;
        Ok(ran > 0 || self.wanted())
    }

    fn join(&self, name: &str, released: Wake) -> Arc<dyn Gate> {
        let mut state = self.0.lock();
        state.guests.push(Guest {
            name: name.to_owned(),
            released_wake: released,
            wanted: 1,
            permits: 0,
            in_flight: 0,
            released: 0,
            steps: 0,
            held: None,
            closed: false,
        });
        self.0.changed.notify_all();
        Arc::new(Place {
            inner: Arc::clone(&self.0),
            at: state.guests.len() - 1,
        })
    }
}

/// A guest's place in the rounds.
struct Place {
    inner: Arc<Inner>,
    at: usize,
}

impl Place {
    fn with<T>(&self, change: impl FnOnce(&mut Guest) -> T) -> T {
        let mut state = self.inner.lock();
        let changed = change(&mut state.guests[self.at]);
        self.inner.changed.notify_all();
        changed
    }
}

impl Gate for Place {
    /// Wakes its spawner too, as a step its own host asked for (`HostSteps`) is one only the
    /// spawner's next round runs.
    fn wanted(&self) {
        let wake = self.with(|guest| {
            guest.wanted += 1;
            Arc::clone(&guest.released_wake)
        });
        be_wasm_guest_host::bell::ring();
        wake();
    }

    fn enter(&self) {
        let mut state = self.inner.lock();
        loop {
            let guest = &mut state.guests[self.at];
            if guest.closed {
                return;
            }
            if guest.permits > 0 {
                guest.permits -= 1;
                return;
            }
            state = self.inner.wait(state);
        }
    }

    fn left(&self) {
        self.with(|guest| guest.in_flight = guest.in_flight.saturating_sub(1));
    }

    /// Once it closed and nothing it produced is left, the channel's end comes through, so its
    /// spawner hears it stopped.
    fn take(&self) -> bool {
        self.with(Guest::take)
    }

    fn take_within(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut state = self.inner.lock();
        loop {
            if state.guests[self.at].take() {
                return true;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            state = self
                .inner
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    fn closed(&self) {
        self.with(|guest| {
            guest.closed = true;
            guest.wanted = 0;
            guest.in_flight = 0;
        });
    }
}

pub mod net;

#[cfg(test)]
mod tests;
