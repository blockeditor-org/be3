use std::{
    cell::RefCell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{Channel, Event, Presented, Produced, Received, Wake, pipe::Crossing, wakes};

pub trait Runnable {
    type Presented: Presented + Send + 'static;

    fn start(&mut self) -> Result<Produced<Self::Presented>, String>;

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<Self::Presented>, String>;

    /// Whether the last step changed something its spawner reads beside what it sent, and waits
    /// to hear of.
    fn take_changed(&mut self) -> bool {
        false
    }

    /// Hands the guest what asks for another step of it, which its thread runs as soon as it is
    /// free: its spawner hears only of what that step sends.
    fn on_wake(&self, wake: Wake);

    /// Hands the guest's own host a way to step it on its thread with nothing from the spawner,
    /// for answers that host gives it itself (a capability its spawner granted it, which the
    /// spawner never sees). Such a step's frames reach the spawner as `Event::Ran`.
    fn on_host_steps(&mut self, _steps: HostSteps) {}

    /// Has it recorded no further, as what it hears from then on is not to be kept.
    /// Every guest says what it does, as one that keeps on would keep secrets.
    fn stop_recording(&mut self);

    /// What the guest's last step sent other instances over pipes of their own.
    fn take_crossing(&mut self) -> Crossing {
        Crossing::default()
    }

    fn stop(&mut self);
}

/// What paces the steps of the guests spawned under it (projects/be3/guides/test_host.md,
/// Rounds). With none, as in production, a guest's thread runs each step as soon as it is asked
/// for and its spawner takes what it produced as soon as it is sent. Under a pacer (be-sim's
/// rounds, which only tests ask for) each guest has a `Gate`: its thread runs a step only once
/// the gate lets it, and its spawner takes what the step produced only once the gate releases it.
pub trait Pacer: Send + Sync {
    /// A guest named `name` is spawned: its gate, which wants its start as a first step.
    /// `released` wakes its spawner, as the guest's thread does in production when it sends
    /// something: the pacer calls it, and rings the bell (`crate::bell`), whenever it releases
    /// what the guest produced.
    fn join(&self, name: &str, released: Wake) -> Arc<dyn Gate>;

    /// What an app named `name` about to be loaded draws its randomness (WASI's `random_get`)
    /// from in place of the system's, so a run draws the same every time: another for each it is
    /// asked for, in the order its spawners load them. With no pacer an app draws the system's,
    /// and only tests have one, so nothing drawn from a seed is ever a key a person holds.
    fn seed(&self, name: &str) -> [u8; 32];

    /// A guest named `guest` stepped on the calling thread rather than joined (be-wasm-root-host's
    /// root) sent frames of these many bytes by method (`sent_inline`), which a pacer that
    /// counts what guests send counts with theirs.
    fn sent(&self, guest: &str, sent: &[(Option<be_wasm_ops::MethodId>, usize)]) {
        let _ = (guest, sent);
    }

    /// Runs a round on the calling thread, for a spawner that steps between rounds rather than
    /// beside them (be-wasm-root-host's root, a block stack's type modules): whether it ran a
    /// step or still has one to run, or why it could not (a step ran past its time).
    fn step_round(&self) -> Result<bool, String>;

    /// Holds back `hold`'s call, once a step of its guest started it, as a slow guest would:
    /// what that step produced reaches its spawner `hold.rounds` rounds late (drive's
    /// `hold APP METHOD CALL ROUNDS`). A pacer that holds nothing refuses it.
    fn hold(&self, hold: Hold) -> Result<(), String> {
        Err(format!("hold {hold}: this pacer holds no calls"))
    }

    /// A frame of a spawner that steps between rounds begins: how many rounds may run in it
    /// before its deadline passes, as natively a frame waits for its guests only until its
    /// deadline and what lands later waits for the next frame; none for a frame whose deadline
    /// passes only once nothing is left to run.
    fn frame_rounds(&self) -> Option<usize> {
        None
    }

    /// The spawner's frame is done, before it answers: a pacer that keeps its holds within the
    /// frame (`hold_within_frame`) releases what it held back now, stepping nothing for it.
    fn frame_done(&self) -> Result<(), String> {
        Ok(())
    }

    /// Whether what it holds back lands within the frame that held it (drive's
    /// `holds within-frame`): no frame then has a deadline in rounds, and what each held is
    /// released once no guest is ready to step, or as it ends (`frame_done`), for a test that
    /// counts frames. A pacer that holds
    /// nothing refuses it.
    fn hold_within_frame(&self, within: bool) -> Result<(), String> {
        let _ = within;
        Err("this pacer holds no calls".to_owned())
    }
}

/// A call a `Pacer` holds back: the `call`th call (from 1) that the guests named `guest` started
/// of the method `method` (its name, `package/interface#method`, or its id in hex for a
/// method of no interface the host listed), whose step's frames reach their spawner `rounds`
/// rounds late. Written as drive takes it: `GUEST METHOD CALL ROUNDS`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Hold {
    pub guest: String,
    pub method: String,
    pub call: u64,
    pub rounds: u64,
}

impl Hold {
    /// The `rounds` of a call that hangs: its step's frames never arrive, and no one waits for them.
    pub const FOREVER: u64 = u64::MAX;
}

impl std::fmt::Display for Hold {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{} {} {} {}",
            self.guest, self.method, self.call, self.rounds
        )
    }
}

impl std::str::FromStr for Hold {
    type Err = String;

    /// `GUEST METHOD CALL ROUNDS`, as `Display` writes it.
    fn from_str(text: &str) -> Result<Self, String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let [guest, method, call, rounds] = words[..] else {
            return Err(format!("a hold is GUEST METHOD CALL ROUNDS, not {text:?}"));
        };
        let number = |word: &str, what: &str| {
            word.parse::<u64>()
                .ok()
                .filter(|number| *number > 0)
                .ok_or_else(|| format!("a hold's {what} is a number above 0, not {word:?}"))
        };
        Ok(Self {
            guest: guest.to_owned(),
            method: method.to_owned(),
            call: number(call, "CALL")?,
            rounds: number(rounds, "ROUNDS")?,
        })
    }
}

/// The name a `Hold` gives `method`: `package/interface#method`, from the methods the
/// host knows the names of (`be_wasm_ops::open::MethodNames::installed`), else its id in hex.
pub fn method_name(method: be_wasm_ops::MethodId) -> String {
    match be_wasm_ops::open::MethodNames::installed().name(method) {
        Some(name) => name.to_owned(),
        None => format!("{:#x}", method),
    }
}

/// The pacer the guests spawned on this thread step under (`paced`), if any: a spawner that
/// waits on its guests runs rounds with it instead (`Pacer::step_round`).
pub fn pacer() -> Option<Arc<dyn Pacer>> {
    PACER.with(|pacer| pacer.borrow().clone())
}

/// One guest's place under a `Pacer`.
pub trait Gate: Send + Sync {
    /// Its spawner (or its own host, `HostSteps`) asked it for a step.
    fn wanted(&self);
    /// On its thread: waits until the step it is about to run may run.
    fn enter(&self);
    /// On its thread: the step ran and what it produced was sent, which started calls of
    /// `started`, in order, in frames of `sent` bytes by the method of the call each started
    /// or answered (none for one it could not tell). `crossing`, what of that goes to other
    /// instances, is to be sent as the rest is released.
    fn left(
        &self,
        started: &[be_wasm_ops::MethodId],
        sent: &[(Option<be_wasm_ops::MethodId>, usize)],
        crossing: Crossing,
    );
    /// On the spawner's side: whether what one more step produced may be taken now.
    fn take(&self) -> bool;
    /// As `take`, waiting up to `timeout` for a release.
    fn take_within(&self, timeout: Duration) -> bool;
    /// It stopped, or its spawner let go of it: it is waited for no more.
    fn closed(&self);
}

pub use crate::tally::Tally;

/// For a guest stepped on the calling thread (be-wasm-root-host's root), under a pacer
/// (`paced`): `frames` were delivered to it, which `tally` keeps.
pub fn delivered_inline(tally: &mut Tally, frames: &[Vec<u8>]) {
    if PACER.with(|pacer| pacer.borrow().is_some()) {
        tally.delivered(frames);
    }
}

/// For a guest named `guest` stepped on the calling thread, under a pacer: it sent `frames`,
/// which the pacer counts (`Pacer::sent`).
pub fn sent_inline(guest: &str, tally: &mut Tally, frames: &[Vec<u8>]) {
    if let Some(pacer) = PACER.with(|pacer| pacer.borrow().clone()) {
        pacer.sent(guest, &tally.sent(frames));
    }
}

thread_local! {
    static PACER: RefCell<Option<Arc<dyn Pacer>>> = const { RefCell::new(None) };
}

/// Runs `run` with the guests spawned on this thread meanwhile paced by `pacer`: a test's way
/// to run guests in rounds. Production never calls it.
pub fn paced<T>(pacer: Arc<dyn Pacer>, run: impl FnOnce() -> T) -> T {
    struct Restore(Option<Arc<dyn Pacer>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let outer = self.0.take();
            PACER.with(|pacer| *pacer.borrow_mut() = outer);
        }
    }
    let _restore = Restore(PACER.with(|current| current.borrow_mut().replace(pacer)));
    run()
}

/// Steps a guest on its own thread for its host's answers (`Runnable::on_host_steps`), with no
/// frames from the spawner: the guest's host puts its answers where the guest takes them in at its
/// next step, then asks for one.
#[derive(Clone)]
pub struct HostSteps(Sender<Order>, Option<Arc<dyn Gate>>);

impl HostSteps {
    /// Asks for a step, which runs as soon as the guest is free. False once the guest stopped.
    pub fn step(&self) -> bool {
        let sent = self.0.send(Order::Host).is_ok();
        if let (true, Some(gate)) = (sent, &self.1) {
            gate.wanted();
        }
        sent
    }
}

/// What the guest's thread runs next: a step on the spawner's frames, one its host asked for, one
/// the guest woke itself for, or nothing more, once the spawner let go of it (the guest's host may
/// hold a sender still).
enum Order {
    Spawner(Vec<Vec<u8>>),
    Host,
    Woken,
    Stop,
}

pub struct Spawn {
    pub name: String,
    pub wake: Wake,
    pub waiting: Arc<AtomicBool>,
    pub interrupt: Box<dyn Fn() + Send>,
}

thread_local! {
    static STOPPING: RefCell<Vec<Stopping>> = const { RefCell::new(Vec::new()) };
}

struct Stopping {
    handle: thread::JoinHandle<()>,
    ended: Receiver<()>,
}

pub fn wait_for_workers(within: Duration) {
    let stopping = STOPPING.with(|stopping| std::mem::take(&mut *stopping.borrow_mut()));
    let deadline = Instant::now() + within;
    for thread in stopping {
        let left = deadline.saturating_duration_since(Instant::now());
        match thread.ended.recv_timeout(left) {
            Err(RecvTimeoutError::Disconnected) => {
                let _ = thread.handle.join();
            }
            Ok(()) | Err(RecvTimeoutError::Timeout) => {
                eprintln!("a guest's thread did not stop in time, so it is left running");
            }
        }
    }
}

pub struct Threaded<P> {
    steps: Sender<Order>,
    /// Its place under the pacer it was spawned under, if any (`paced`).
    gate: Option<Arc<dyn Gate>>,
    events: Receiver<Event<P>>,
    interrupt: Box<dyn Fn() + Send>,
    thread: Option<Stopping>,
}

impl<P> Drop for Threaded<P> {
    fn drop(&mut self) {
        // The guest's own host holds a sender too (`HostSteps`), so the orders never end on
        // their own: an idle thread waiting for one hears it is done.
        let _ = self.steps.send(Order::Stop);
        if let Some(gate) = &self.gate {
            gate.closed();
        }
        (self.interrupt)();
        let Some(thread) = self.thread.take() else {
            return;
        };
        let _ = STOPPING.try_with(|stopping| {
            let mut stopping = stopping.borrow_mut();
            stopping.retain(|stopping| !stopping.handle.is_finished());
            stopping.push(thread);
        });
    }
}

impl<P: Presented> Channel for Threaded<P> {
    type Presented = P;

    fn step(&mut self, frames: Vec<Vec<u8>>) -> bool {
        let sent = self.steps.send(Order::Spawner(frames)).is_ok();
        if let (true, Some(gate)) = (sent, &self.gate) {
            gate.wanted();
        }
        sent
    }

    fn receive(&mut self) -> Received<P> {
        if let Some(gate) = &self.gate
            && !gate.take()
        {
            return Received::Empty;
        }
        match self.events.try_recv() {
            Ok(event) => Received::Event(event),
            Err(TryRecvError::Empty) => Received::Empty,
            Err(TryRecvError::Disconnected) => Received::Stopped,
        }
    }

    /// Its thread runs the steps it wakes itself for.
    fn take_woken(&mut self) -> bool {
        false
    }

    fn wait(&mut self, timeout: Duration) -> Option<Received<P>> {
        if let Some(gate) = &self.gate
            && !gate.take_within(timeout)
        {
            return Some(Received::Empty);
        }
        Some(match self.events.recv_timeout(timeout) {
            Ok(event) => Received::Event(event),
            Err(RecvTimeoutError::Timeout) => Received::Empty,
            Err(RecvTimeoutError::Disconnected) => Received::Stopped,
        })
    }
}

pub fn spawn<R: Runnable + 'static>(
    options: Spawn,
    load: impl FnOnce() -> Result<R, String> + Send + 'static,
) -> Result<Threaded<R::Presented>, String> {
    let Spawn {
        name,
        wake,
        waiting,
        interrupt,
    } = options;
    let (steps, orders) = mpsc::channel();
    // What a paced guest spawns joins its rounds too: its thread runs under the same pacer.
    let pacer = PACER.with(|pacer| pacer.borrow().clone());
    let gate = pacer
        .as_ref()
        .map(|pacer| pacer.join(&name, Arc::clone(&wake)));
    let host_steps = HostSteps(steps.clone(), gate.clone());
    let thread_gate = gate.clone();
    let (reports, events) = mpsc::channel();
    let (ending, ended) = mpsc::channel();
    let woken = Woken::default();
    let guest_wake: Wake = {
        let (woken, steps, gate) = (woken.clone(), steps.clone(), gate.clone());
        Arc::new(move || {
            // Many wakes before the next step ask for that one step.
            if !woken.0.swap(true, Ordering::AcqRel)
                && steps.send(Order::Woken).is_ok()
                && let Some(gate) = &gate
            {
                gate.wanted();
            }
        })
    };
    let handle = thread::Builder::new()
        .name(name)
        .spawn(move || {
            let _ending: Sender<()> = ending;
            let failed = reports.clone();
            let failing = Arc::clone(&wake);
            // Contained, so a host's panic hook hears it as the guest's failure, which it is
            // reported as, rather than a crash of the whole host.
            let closing = thread_gate.clone();
            let reporter = Reporter {
                reports,
                wake,
                waiting,
                gate: thread_gate,
            };
            let ran = be_wasm_panic::contain(move || {
                let running = move || run(load, (guest_wake, woken), host_steps, orders, reporter);
                match pacer {
                    Some(pacer) => paced(pacer, running),
                    None => running(),
                }
            });
            if let Err(panic) = ran {
                let _ = failed.send(Event::Failed(format!(
                    "be-host failed while running it: {panic}"
                )));
                crate::bell::ring();
                failing();
                // The step it panicked in ended with the failure sent.
                if let Some(gate) = &closing {
                    gate.left(&[], &[], Crossing::default());
                }
            }
            if let Some(gate) = closing {
                gate.closed();
            }
        })
        .map_err(|error| format!("the guest's thread could not start: {error}"))?;
    Ok(Threaded {
        steps,
        gate,
        events,
        interrupt,
        thread: Some(Stopping { handle, ended }),
    })
}

/// Whether the guest woke itself since its last step began, whatever that step was asked for by.
#[derive(Clone, Default)]
struct Woken(Arc<AtomicBool>);

/// How a guest's thread tells its spawner what a step produced: the event, the wake, and its
/// gate under a pacer.
struct Reporter<P> {
    reports: Sender<Event<P>>,
    wake: Wake,
    waiting: Arc<AtomicBool>,
    gate: Option<Arc<dyn Gate>>,
}

fn run<R: Runnable>(
    load: impl FnOnce() -> Result<R, String>,
    (guest_wake, woken): (Wake, Woken),
    host_steps: HostSteps,
    orders: Receiver<Order>,
    reporter: Reporter<R::Presented>,
) {
    let Reporter {
        reports,
        wake,
        waiting,
        gate,
    } = reporter;
    // Under a pacer each step, the start among them, runs once its gate lets it, and is left
    // once what it produced was sent (`Gate`).
    let enter = || {
        if let Some(gate) = &gate {
            gate.enter();
        }
    };
    // Under a pacer, what the guest sends, which a test counts.
    let tally = RefCell::new(Tally::default());
    let report = |mut event: Event<R::Presented>, changed: bool, mut crossing: Crossing| {
        let quiet = event.quiet(changed);
        if let Event::Ready(produced) | Event::Stepped(produced) | Event::Ran(produced) = &mut event
        {
            produced.follows = woken.0.load(Ordering::Acquire);
        }
        let mut bytes = match (&gate, &event) {
            (Some(_), Event::Ready(produced) | Event::Stepped(produced) | Event::Ran(produced)) => {
                tally.borrow_mut().sent(&produced.outbound)
            }
            _ => Vec::new(),
        };
        // Under a pacer, the calls the step started, which it may hold back by method.
        let mut started: Vec<be_wasm_ops::MethodId> = match (&gate, &event) {
            (Some(_), Event::Ready(produced) | Event::Stepped(produced) | Event::Ran(produced)) => {
                produced
                    .outbound
                    .iter()
                    .filter_map(|frame| match be_wasm_ops::FrameHead::of(frame) {
                        Ok(be_wasm_ops::FrameHead::Start { method, .. }) => Some(method),
                        _ => None,
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        let sent = match &gate {
            Some(gate) => {
                started.extend(crossing.started());
                bytes.extend(crossing.bytes());
                let sent = reports.send(event).is_ok();
                gate.left(&started, &bytes, crossing);
                sent
            }
            // Before the step's end is reported, so its spawner hears of no step whose frames to
            // another instance are not on their way.
            None => {
                crossing.send();
                reports.send(event).is_ok()
            }
        };
        crate::bell::ring();
        // Under a pacer, the pacer wakes the spawner as it releases what the step produced, at
        // its barrier: woken from here too, after the step left, a spawner that steps in the
        // rounds itself (a block stack serving its type modules) would ask for its next step
        // as the next round starts or after it, as fast as this thread ran.
        if gate.is_none() && wakes(quiet, &waiting) {
            wake();
        }
        sent
    };
    enter();
    let mut guest = match load() {
        Ok(mut guest) => {
            guest.on_wake(guest_wake);
            guest.on_host_steps(host_steps);
            guest
        }
        Err(error) => {
            report(Event::Failed(error), true, Crossing::default());
            return;
        }
    };
    match guest.start() {
        Ok(produced) => {
            if !report(Event::Ready(produced), true, guest.take_crossing()) {
                return;
            }
        }
        Err(error) => {
            report(Event::Failed(error), true, Crossing::default());
            return;
        }
    }
    for order in orders {
        match order {
            Order::Stop => break,
            // A step since took in what it woke for. Under a pacer each step asked for is run, as
            // it counts them.
            Order::Woken if gate.is_none() && !woken.0.load(Ordering::Acquire) => continue,
            _ => {}
        }
        enter();
        woken.0.store(false, Ordering::Release);
        let event = match order {
            Order::Spawner(frames) => {
                if gate.is_some() {
                    tally.borrow_mut().delivered(&frames);
                }
                guest.step(frames).map(Event::Stepped)
            }
            Order::Host | Order::Woken => guest.step(Vec::new()).map(Event::Ran),
            Order::Stop => unreachable!("a stop ends the loop before its step"),
        }
        .unwrap_or_else(Event::Failed);
        let changed = guest.take_changed();
        let failed = matches!(event, Event::Failed(_));
        if !report(event, changed, guest.take_crossing()) || failed {
            return;
        }
    }
    guest.stop();
}
