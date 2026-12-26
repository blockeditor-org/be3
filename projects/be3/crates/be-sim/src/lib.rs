//! Rounds (projects/be3/guides/test_host.md, Rounds): a scheduler the guests a test spawns
//! step under, through be-wasm-guest-host's `Pacer` seam, in place of each running a step as soon
//! as it is asked. Each round every guest with a step to run steps once, each on its own thread
//! as in production, one at a time or all at once; what they produce is held until every step of
//! the round returned, then released to their spawners, guest by guest in the order they joined.
//! A guest's step depends only on its state and what it was handed, so a round's outcome is the
//! same however its threads raced, and one at a time or in parallel give the same trace.
//!
//! The canonical schedule releases what every step produced at its round's barrier (Seeds). A
//! seeded one holds some of it back a round, as a slow guest would: a step that started a call is
//! released late when a hash of the seed and a stable name for the call (its guest's name, its
//! method's and its number among that guest's calls of that method, `Schedule::holds`) says so,
//! never a draw from one stream, so a change in one guest leaves the decisions about the others
//! as they were. A test names a call to hold the same way (`Hold`, `Pacer::hold`, drive's `hold`),
//! and the holds a run made (`Rounds::holds_made`) are what a test writes to make them again.
//!
//! What runs on tokio, as be-server does, runs on a [`Polled`] runtime (`Rounds::poll`), which
//! each round polls on the spawner's thread until nothing in it is ready, before its guests step.

mod polled;

pub use polled::Polled;

use std::{
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

pub use be_wasm_guest_host::thread::Hold;
use be_wasm_guest_host::{
    Wake,
    pipe::Crossing,
    thread::{Gate, Pacer},
};

/// Which calls a round holds back.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Schedule {
    /// What every step produced is released at its round's barrier.
    #[default]
    Canonical,
    /// A call is held back a round when a hash of the seed, its guest's name, its method's and
    /// its number says so (one in three).
    Seeded(u64),
}

impl Schedule {
    /// How many rounds the `call`th call of `method` by the guests named `guest` is held back.
    pub fn holds(self, guest: &str, method: &str, call: u64) -> u64 {
        match self {
            Self::Canonical => 0,
            Self::Seeded(seed) => u64::from(hash(seed, guest, method, call) % 3 == 0),
        }
    }

    /// How many rounds the `frame`th frame (from 1) of a spawner that steps between rounds may
    /// run before its deadline passes: none on the canonical schedule; under a seed, none for
    /// half the frames, by a hash of the seed and the frame's number, and one to three rounds
    /// for the rest.
    pub fn frame_rounds(self, frame: u64) -> Option<usize> {
        match self {
            Self::Canonical => None,
            Self::Seeded(seed) => {
                let hashed = hash(seed, "frame", "", frame);
                (hashed % 2 == 0).then(|| 1 + (hashed / 2 % 3) as usize)
            }
        }
    }
}

/// A hash of a seed and a stable name for a decision (FNV-1a), never a draw from one stream.
fn hash(seed: u64, guest: &str, method: &str, call: u64) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let named = seed
        .to_le_bytes()
        .into_iter()
        .chain(guest.bytes())
        .chain([0])
        .chain(method.bytes())
        .chain(call.to_le_bytes());
    for byte in named {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// How a round runs the steps it picked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Run {
    /// Each step runs alone, in the order the guests joined.
    OneAtATime,
    /// Every step runs at once, each on its own thread.
    Parallel,
}

/// A step a round ran: which round, which guest (by its name) and the step's number within that
/// guest, its start the first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stepped {
    pub round: u64,
    pub guest: String,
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
    /// What guests stepped on the spawner's thread rather than joined sent, by name and method
    /// (`Pacer::sent`).
    inline_sent: std::collections::BTreeMap<(String, Option<be_wasm_ops::MethodId>), u64>,
    trace: Vec<Stepped>,
    /// Whether a round is running: rounds run one at a time, on the spawner's thread.
    rounding: bool,
    /// The calls a test asked to hold back (`Pacer::hold`).
    holds: Vec<Hold>,
    /// How many calls of each method the guests of each name started, by name and method.
    calls: std::collections::BTreeMap<(String, String), u64>,
    /// The holds the rounds made so far, asked for or seeded, in order (`Rounds::holds_made`).
    made: Vec<Hold>,
    /// Whether what it holds lands within the frame that held it (`Pacer::hold_within_frame`).
    within_frame: bool,
    /// How many frames its spawners began (`Pacer::frame_rounds`), which seeds name each by.
    frames: u64,
    /// What the guests draw their randomness from (`Rounds::drawing_from`).
    seed: u64,
    /// How many guests of each name asked for theirs (`Pacer::seed`).
    seeded: std::collections::BTreeMap<String, u64>,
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
    /// The calls its steps since the last barrier started, by method, in order.
    started: Vec<be_wasm_ops::MethodId>,
    /// The bytes its steps sent, by the method of the call each frame started or answered.
    sent: std::collections::BTreeMap<Option<be_wasm_ops::MethodId>, u64>,
    /// What each step it ran produced, in order, by the round its spawner may take it from.
    releases: std::collections::VecDeque<u64>,
    /// What its steps sent other instances (`Gate::left`), each to be sent as its step is
    /// released: those of the round's step first, then by the round they are released in.
    crossing: Vec<Crossing>,
    crossings: std::collections::VecDeque<(u64, Crossing)>,
    /// Steps run, its start the first.
    steps: u64,
    closed: bool,
}

/// Runs a future to its end or until nothing is ready, answering whether it is done
/// (`Rounds::polling`).
type Polling = Arc<
    dyn Fn(std::pin::Pin<&mut (dyn std::future::Future<Output = ()> + '_)>) -> bool + Send + Sync,
>;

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
                inline_sent: std::collections::BTreeMap::new(),
                trace: Vec::new(),
                rounding: false,
                holds: Vec::new(),
                calls: std::collections::BTreeMap::new(),
                made: Vec::new(),
                within_frame: false,
                frames: 0,
                seed: 0,
                seeded: std::collections::BTreeMap::new(),
            }),
            changed: Condvar::new(),
            polled: Mutex::new(None),
        }))
    }

    /// Has the guests draw their randomness from `seed`, each its own: from 0 unless said. The
    /// schedule's seed is another, so a run's holds change no id a guest makes.
    pub fn drawing_from(self, seed: u64) -> Self {
        self.0.lock().seed = seed;
        self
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

    /// Runs a future on the runtime each round polls (`poll`), and every task ready beside it,
    /// until it is done or nothing is ready, answering whether it is done: how a test's calls
    /// into a server in process run between rounds (be-host-server's `Transport::Memory`).
    pub fn polling(&self) -> Polling {
        let rounds = self.clone();
        Arc::new(move |future| rounds.polled().run(future).is_some())
    }

    /// What the rounds ran so far, in order.
    pub fn trace(&self) -> Vec<Stepped> {
        self.0.lock().trace.clone()
    }

    /// How many bytes each guest sent so far, by its name and the method of the call each frame
    /// started or answered (none for one it could not tell): what a test measures leaving the
    /// guests (a type module's saves, the block stack's answers to the root) as something is
    /// done.
    pub fn sent(&self) -> std::collections::BTreeMap<(String, Option<be_wasm_ops::MethodId>), u64> {
        let held = self.0.lock();
        let mut sent = held.inline_sent.clone();
        for guest in &held.guests {
            for (method, bytes) in &guest.sent {
                *sent.entry((guest.name.clone(), *method)).or_insert(0) += bytes;
            }
        }
        sent
    }

    /// How many calls of `method` the guests named `guest` started so far, as holds number them.
    pub fn calls(&self, guest: &str, method: &str) -> u64 {
        self.0
            .lock()
            .calls
            .get(&(guest.to_owned(), method.to_owned()))
            .copied()
            .unwrap_or(0)
    }

    /// The holds the rounds made so far, those asked for and those the schedule's seed made, in
    /// order: what a test holds (`Pacer::hold`) to make a seeded run's again.
    pub fn holds_made(&self) -> Vec<Hold> {
        self.0.lock().made.clone()
    }

    /// Whether what a step produced is held back to a later round.
    pub fn holding(&self) -> bool {
        let state = self.0.lock();
        state.guests.iter().any(|guest| guest.holding(state.round))
    }

    /// Whether some guest has a step to run, or what a step produced is held back to a later
    /// round, which only more rounds release.
    pub fn wanted(&self) -> bool {
        let state = self.0.lock();
        state
            .guests
            .iter()
            .any(|guest| guest.ready() || guest.holding(state.round))
    }

    /// Runs one round: every guest with a step to run steps once, and what each produced is
    /// released at the barrier, once every step returned, unless it started a call held back. Answers how many steps it ran, or why it gave up: a step that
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
        let picked: Vec<usize> = (0..state.guests.len())
            .filter(|&at| state.guests[at].ready())
            .collect();
        for &at in &picked {
            let guest = &mut state.guests[at];
            guest.wanted -= 1;
            guest.steps += 1;
            let stepped = Stepped {
                round,
                guest: guest.name.clone(),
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
        // The barrier: what the round's steps produced reaches their spawners, in join order,
        // but a step that started a call held back, which is released as many rounds late; what
        // was held back to this round is released with it.
        let State {
            guests,
            schedule,
            holds,
            calls,
            made,
            within_frame,
            ..
        } = &mut *state;
        for &at in &picked {
            let guest = &mut guests[at];
            let mut late = 0;
            for method in std::mem::take(&mut guest.started) {
                let method = be_wasm_guest_host::thread::method_name(method);
                let call = calls
                    .entry((guest.name.clone(), method.clone()))
                    .or_default();
                *call += 1;
                let rounds = holds
                    .iter()
                    .filter(|hold| {
                        hold.guest == guest.name && hold.method == method && hold.call == *call
                    })
                    .map(|hold| hold.rounds)
                    .max()
                    .unwrap_or(0)
                    .max(schedule.holds(&guest.name, &method, *call));
                if rounds > 0 {
                    made.push(Hold {
                        guest: guest.name.clone(),
                        method,
                        call: *call,
                        rounds,
                    });
                    late = late.max(rounds);
                }
            }
            let due = round.saturating_add(late);
            guest.releases.push_back(due);
            for crossing in std::mem::take(&mut guest.crossing) {
                guest.crossings.push_back((due, crossing));
            }
        }
        // Kept within the frame, a hold never makes the frame run a round the canonical
        // schedule would not: once no guest is ready to step but those held back themselves (for
        // a step they woke themselves for), what is held is released here, where the frame would
        // otherwise run rounds waiting on it, and polling the server and stepping others in them.
        let goes_on = |guest: &Guest| guest.ready() && !guest.holding(round);
        if *within_frame && !guests.iter().any(goes_on) {
            for guest in guests.iter_mut() {
                guest.release(round);
            }
        }
        let crossings: Vec<Crossing> = guests
            .iter_mut()
            .flat_map(|guest| guest.crossed(round))
            .collect();
        let wakes: Vec<Wake> = guests
            .iter()
            .filter(|guest| guest.releases.contains(&round))
            .map(|guest| Arc::clone(&guest.released_wake))
            .collect();
        inner.changed.notify_all();
        drop(state);
        for mut crossing in crossings {
            crossing.send();
        }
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
    /// Takes what one step produced, once round `round` released it, or the end once it closed
    /// with nothing left.
    fn take(&mut self, round: u64) -> bool {
        match self.releases.front() {
            None => self.closed,
            Some(due) if *due <= round => {
                self.releases.pop_front();
                true
            }
            Some(_) => false,
        }
    }

    /// Releases what its steps produced and is held back past round `round`.
    fn release(&mut self, round: u64) {
        for due in &mut self.releases {
            *due = (*due).min(round);
        }
        for (due, _) in &mut self.crossings {
            *due = (*due).min(round);
        }
    }

    /// What it sent other instances that round `round` released, none past one still held back.
    fn crossed(&mut self, round: u64) -> Vec<Crossing> {
        let released = self.crossings.iter().take_while(|(due, _)| *due <= round);
        let count = released.count();
        let released = self.crossings.drain(..count);
        released.map(|(_, crossing)| crossing).collect()
    }

    fn ready(&self) -> bool {
        self.wanted > 0 && !self.closed
    }

    /// Whether what a step produced is held back past round `round`, though one the guest woke
    /// itself for after it is not, but not for good (`Hold::FOREVER`).
    fn holding(&self, round: u64) -> bool {
        self.releases
            .iter()
            .any(|due| *due > round && *due != Hold::FOREVER)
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
    fn seed(&self, name: &str) -> [u8; 32] {
        let mut state = self.0.lock();
        let nth = state.seeded.entry(name.to_owned()).or_default();
        *nth += 1;
        let nth = *nth;
        let mut seed = [0; 32];
        for (at, bytes) in seed.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            *bytes = hash(state.seed, name, &format!("random {at}"), nth).to_le_bytes();
        }
        seed
    }

    fn sent(&self, guest: &str, sent: &[(Option<be_wasm_ops::MethodId>, usize)]) {
        let mut held = self.0.lock();
        for (method, bytes) in sent {
            *held
                .inline_sent
                .entry((guest.to_owned(), *method))
                .or_insert(0) += *bytes as u64;
        }
    }

    fn step_round(&self) -> Result<bool, String> {
        let ran = Rounds::round(self)?;
        Ok(ran > 0 || self.wanted())
    }

    fn hold(&self, hold: Hold) -> Result<(), String> {
        self.0.lock().holds.push(hold);
        Ok(())
    }

    fn frame_rounds(&self) -> Option<usize> {
        let mut state = self.0.lock();
        state.frames += 1;
        match state.within_frame {
            true => None,
            false => state.schedule.frame_rounds(state.frames),
        }
    }

    /// Within the frame, what is held is released now, at its end, with no step run for it:
    /// it reaches the spawner before its next frame, as it would have had the hold been shorter
    /// than the frame, and nothing else moves on sooner than the canonical schedule moves it.
    fn frame_done(&self) -> Result<(), String> {
        let (crossings, wakes): (Vec<Vec<Crossing>>, Vec<Wake>) = {
            let mut state = self.0.lock();
            if !state.within_frame {
                return Ok(());
            }
            let round = state.round;
            state
                .guests
                .iter_mut()
                .filter(|guest| guest.holding(round))
                .map(|guest| {
                    guest.release(round);
                    (guest.crossed(round), Arc::clone(&guest.released_wake))
                })
                .unzip()
        };
        self.0.changed.notify_all();
        for mut crossing in crossings.into_iter().flatten() {
            crossing.send();
        }
        be_wasm_guest_host::bell::ring();
        for wake in wakes {
            wake();
        }
        Ok(())
    }

    fn hold_within_frame(&self, within: bool) -> Result<(), String> {
        self.0.lock().within_frame = within;
        Ok(())
    }

    fn join(&self, name: &str, released: Wake) -> Arc<dyn Gate> {
        let mut state = self.0.lock();
        state.guests.push(Guest {
            name: name.to_owned(),
            released_wake: released,
            wanted: 1,
            permits: 0,
            in_flight: 0,
            started: Vec::new(),
            sent: std::collections::BTreeMap::new(),
            releases: std::collections::VecDeque::new(),
            crossing: Vec::new(),
            crossings: std::collections::VecDeque::new(),
            steps: 0,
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

    fn left(
        &self,
        started: &[be_wasm_ops::MethodId],
        sent: &[(Option<be_wasm_ops::MethodId>, usize)],
        crossing: Crossing,
    ) {
        self.with(|guest| {
            guest.crossing.push(crossing);
            guest.in_flight = guest.in_flight.saturating_sub(1);
            guest.started.extend_from_slice(started);
            for (method, bytes) in sent {
                *guest.sent.entry(*method).or_insert(0) += *bytes as u64;
            }
        });
    }

    /// Once it closed and nothing it produced is left, the channel's end comes through, so its
    /// spawner hears it stopped.
    fn take(&self) -> bool {
        let mut state = self.inner.lock();
        let round = state.round;
        state.guests[self.at].take(round)
    }

    fn take_within(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut state = self.inner.lock();
        loop {
            let round = state.round;
            if state.guests[self.at].take(round) {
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

#[cfg(test)]
mod tests;
