use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepTime {
    /// The CPU time of the thread that ran it, or its wall time where the platform has no fine
    /// enough clock of that (Windows, the web).
    pub step: Duration,
    /// Its wall time, which a thread the system gave no core to lengthens.
    pub wall: Duration,
    /// The core its thread ran on as it ended, where the platform says.
    pub core: Option<u16>,
    /// The thread that ran it, by the system's id, on Linux and Android.
    pub thread: Option<i32>,
    pub gpu: Duration,
    pub submit: Duration,
    /// The pixels it painted of its surfaces, apart from those it copied where a scroll moved
    /// them (`Gpu::take_painted`). None are counted on the web.
    pub painted: u64,
}

/// What a guest's steps came to (`Worker::take_stepped`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    /// Those on frames its host sent.
    pub count: u64,
    /// The longest's `StepTime::step`, and all of theirs, those it took on its own too, as in what
    /// follows.
    pub longest: Duration,
    pub cpu: Duration,
    /// All of their wall time.
    pub wall: Duration,
    /// The core the last of them ended on, where the platform says.
    pub core: Option<u16>,
    /// The thread that ran them (`StepTime::thread`).
    pub thread: Option<i32>,
    /// The pixels all painted (`StepTime::painted`).
    pub painted: u64,
}

impl Steps {
    fn of(count: u64, took: StepTime) -> Self {
        Self {
            count,
            longest: took.step,
            cpu: took.step,
            wall: took.wall,
            core: took.core,
            thread: took.thread,
            painted: took.painted,
        }
    }

    /// Adds `other`, which came after.
    fn merge(&mut self, other: Self) {
        self.count += other.count;
        self.longest = self.longest.max(other.longest);
        self.cpu += other.cpu;
        self.wall += other.wall;
        self.core = other.core.or(self.core);
        self.thread = other.thread.or(self.thread);
        self.painted += other.painted;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Deadline {
    at: Instant,
}

impl Deadline {
    pub fn after(budget: Duration) -> Self {
        Self {
            at: Instant::now() + budget,
        }
    }

    pub fn at(at: Instant) -> Self {
        Self { at }
    }

    pub fn remaining(self) -> Option<Duration> {
        self.at.checked_duration_since(Instant::now())
    }
}

pub const STOPPED: &str = "The app worker stopped.";
pub const NOT_RESPONDING: &str = "The app stopped responding.";
pub const STEP_TIMEOUT: Duration = Duration::from_secs(10);

pub trait Presented {
    fn surface(&self) -> u32;
}

impl Presented for std::convert::Infallible {
    fn surface(&self) -> u32 {
        match *self {}
    }
}

pub struct Produced<P> {
    pub outbound: Vec<Vec<u8>>,
    pub presented: Vec<P>,
    /// The surfaces the guest let go of in the step, before it presented `presented`: a host
    /// that holds what a surface presented drops it.
    pub released: Vec<u32>,
    pub painted: bool,
    pub took: StepTime,
    /// Whether the guest woke itself for another step, which its own thread runs next.
    pub follows: bool,
}

impl<P> Produced<P> {
    pub fn sent(outbound: Vec<Vec<u8>>, took: StepTime) -> Self {
        Self {
            outbound,
            presented: Vec::new(),
            released: Vec::new(),
            painted: false,
            took,
            follows: false,
        }
    }

    fn is_empty(&self) -> bool {
        self.outbound.is_empty() && !self.painted
    }
}

pub enum Event<P> {
    Ready(Produced<P>),
    /// A step the host asked for (`Channel::step`).
    Stepped(Produced<P>),
    /// A step the guest's own thread ran with nothing from the host: for answers the guest's own
    /// host gave it itself (`thread::HostSteps`), or one the guest woke itself for.
    Ran(Produced<P>),
    Failed(String),
}

impl<P> Event<P> {
    /// Whether its host has nothing to take of it: it sent nothing, and nothing else of it was
    /// `noted`.
    pub fn quiet(&self, noted: bool) -> bool {
        !noted
            && matches!(self, Self::Stepped(produced) | Self::Ran(produced) if produced.is_empty())
    }
}

/// Whether a step wakes the guest's host: it sent something, or the host is `waiting` for a step
/// to end, whatever it sent (`Worker::waits`).
pub fn wakes(quiet: bool, waiting: &AtomicBool) -> bool {
    !quiet || waiting.load(Ordering::SeqCst)
}

pub enum Received<P> {
    Event(Event<P>),
    Empty,
    Stopped,
}

pub trait Channel {
    type Presented: Presented;

    fn step(&mut self, frames: Vec<Vec<u8>>) -> bool;

    fn receive(&mut self) -> Received<Self::Presented>;

    fn take_woken(&mut self) -> bool;

    fn wait(&mut self, _timeout: Duration) -> Option<Received<Self::Presented>> {
        None
    }
}

impl<C: Channel + ?Sized> Channel for Box<C> {
    type Presented = C::Presented;

    fn step(&mut self, frames: Vec<Vec<u8>>) -> bool {
        (**self).step(frames)
    }

    fn receive(&mut self) -> Received<Self::Presented> {
        (**self).receive()
    }

    fn take_woken(&mut self) -> bool {
        (**self).take_woken()
    }

    fn wait(&mut self, timeout: Duration) -> Option<Received<Self::Presented>> {
        (**self).wait(timeout)
    }
}

pub struct Worker<C: Channel> {
    pub channel: C,
    pending: Vec<Vec<u8>>,
    /// Where in `pending` a step must end (`barrier`): frames on either side go in steps of
    /// their own.
    barriers: std::collections::VecDeque<usize>,
    /// How many frames it was handed in all (`queued`).
    queued: u64,
    waiting: Arc<AtomicBool>,
    /// Whether the host waits for the guest to be done with what it sent it (`waited_for`).
    waited_for: Arc<AtomicBool>,
    received: Vec<Vec<u8>>,
    ready: bool,
    stepping: bool,
    /// Whether the guest's thread runs a step it woke itself for, after the last it told of.
    following: bool,
    /// Whether the step in flight, or the last one, works on frames the host sent: from a step
    /// that took them through the steps the guest woke itself for straight after.
    carrying: bool,
    presented: Vec<C::Presented>,
    /// The surfaces the guest let go of since `take_released`, and has not presented again.
    released: Vec<u32>,
    presents: u64,
    took: Option<StepTime>,
    stepped: Steps,
    taken_in: u64,
    steps: u64,
    watched: Option<(u64, Duration)>,
    /// The ops either side started on the channel and has had no answer to, read from the frames
    /// that pass through: what `awaited` names.
    ops: be_wasm_ops::open::OpenOps,
}

impl<C: Channel> Worker<C> {
    pub fn new(channel: C, waiting: Arc<AtomicBool>) -> Self {
        Self {
            channel,
            pending: Vec::new(),
            barriers: std::collections::VecDeque::new(),
            queued: 0,
            waiting,
            waited_for: Arc::new(AtomicBool::new(true)),
            received: Vec::new(),
            ready: false,
            stepping: false,
            following: false,
            carrying: false,
            presented: Vec::new(),
            released: Vec::new(),
            presents: 0,
            took: None,
            stepped: Steps::default(),
            taken_in: 0,
            steps: 0,
            watched: None,
            ops: be_wasm_ops::open::OpenOps::new(be_wasm_ops::open::MethodNames::installed()),
        }
    }

    /// Has the guest wake the host as it is done with what the host sent it only while `waited_for`,
    /// which many workers may share, and otherwise only for what it sends, or once frames wait for
    /// a step to end. A host that sets it polls each after, so none that ended before goes unheard.
    pub fn waited_for(mut self, waited_for: Arc<AtomicBool>) -> Self {
        self.waited_for = waited_for;
        self
    }

    /// Says whether the host waits for a step to end that sends nothing: for the next, with what
    /// waits for it, or while it hears the guest out.
    fn waits(&self) {
        let waits =
            !self.pending.is_empty() || (self.carrying && self.waited_for.load(Ordering::SeqCst));
        self.waiting.store(waits, Ordering::SeqCst);
    }

    /// The awaited ops open on the channel (`be_wasm_ops::open`), each by the side that waits
    /// (the host, or the guest: `Side::Guest`) and its method's name: each holds up settle until
    /// it is answered, whichever side owes the answer. A frame that is not an op's (a worker's
    /// own messages) is no op.
    pub fn awaited(&self) -> Vec<(be_wasm_ops::Side, String)> {
        self.ops.awaited_names()
    }

    pub fn ready(&self) -> bool {
        self.ready
    }

    /// The channel to the guest, for what the host hands it beside its frames.
    pub fn channel(&self) -> &C {
        &self.channel
    }

    pub fn queue(&mut self, frames: Vec<Vec<u8>>) -> Option<String> {
        for frame in &frames {
            let _ = self.ops.relayed(frame);
        }
        self.queued += frames.len() as u64;
        self.pending.extend(frames);
        if self.pending.is_empty() {
            return None;
        }
        self.poll()
    }

    /// How many frames it was handed in all: what the guest has taken in once it stepped on as
    /// many (a regrant given now takes effect after them, `barrier`).
    pub fn queued(&self) -> u64 {
        self.queued
    }

    /// How many of the frames it was handed it has stepped the guest with, or sent to be (the
    /// rest wait, `queued`).
    pub fn sent(&self) -> u64 {
        self.queued - self.pending.len() as u64
    }

    /// How many of the frames it was handed a step has ended on.
    pub fn taken_in(&self) -> u64 {
        self.taken_in
    }

    /// Ends a step after the frames queued so far: those queued after go in a step of their own,
    /// so what happens between them (a grant changed) falls between two steps.
    pub fn barrier(&mut self) {
        let at = self.pending.len();
        if at > 0 && self.barriers.back() != Some(&at) {
            self.barriers.push_back(at);
        }
    }

    pub fn poll(&mut self) -> Option<String> {
        // Before it hears what ended, so what ends from here on wakes it.
        self.waits();
        loop {
            match self.channel.receive() {
                Received::Event(event) => {
                    if let Some(failure) = self.handle(event) {
                        return Some(failure);
                    }
                }
                Received::Empty => break,
                Received::Stopped => return Some(STOPPED.to_owned()),
            }
        }
        if !self.ready || self.stepping {
            self.waits();
            return None;
        }
        // Nothing of the host's is in flight once no step is and no frames wait: the steps the
        // guest's worker runs on its own from here (its timers' and sockets' answers) wake the
        // host only for what they send, or an idle page would draw a frame for each.
        if !self.channel.take_woken() && self.pending.is_empty() {
            self.carrying &= self.following;
            self.waits();
            return None;
        }
        // A step the guest woke itself for straight after one that took the host's frames
        // finishes what those frames started (an answer it takes in one step and acts on in the
        // next), so it is in flight as theirs was. One it wakes for later, on its own, is not.
        self.carrying |= !self.pending.is_empty();
        let batch = match self.barriers.pop_front() {
            Some(at) => {
                let rest = self.pending.split_off(at);
                for barrier in &mut self.barriers {
                    *barrier -= at;
                }
                std::mem::replace(&mut self.pending, rest)
            }
            None => std::mem::take(&mut self.pending),
        };
        self.stepping = true;
        self.waits();
        if !self.channel.step(batch) {
            return Some(STOPPED.to_owned());
        }
        self.steps += 1;
        None
    }

    pub fn wait(&mut self, deadline: Deadline) -> Result<bool, String> {
        let Some(timeout) = deadline.remaining() else {
            return Ok(false);
        };
        match self.channel.wait(timeout) {
            None | Some(Received::Empty) => Ok(false),
            Some(Received::Stopped) => Err(STOPPED.to_owned()),
            Some(Received::Event(event)) => match self.handle(event).or_else(|| self.poll()) {
                Some(failure) => Err(failure),
                None => Ok(true),
            },
        }
    }

    pub fn hung(&mut self, now: Duration) -> Result<Option<Duration>, String> {
        if !self.stepping && !self.following {
            self.watched = None;
            return Ok(None);
        }
        let since = match self.watched {
            Some((step, since)) if step == self.steps => since,
            _ => {
                self.watched = Some((self.steps, now));
                now
            }
        };
        match STEP_TIMEOUT.checked_sub(now.saturating_sub(since)) {
            Some(left) if !left.is_zero() => Ok(Some(left)),
            _ => Err(NOT_RESPONDING.to_owned()),
        }
    }

    pub fn settled(&self) -> bool {
        self.unsettled().is_none()
    }

    /// Whether the guest has no step in flight, not even one it woke itself for, and no frames
    /// wait for one or for it to start.
    pub fn idle(&self) -> bool {
        !self.stepping && !self.following && self.pending.is_empty()
    }

    /// Whether frames wait for the guest to start, which `unsettled` leaves to whoever starts
    /// it to say.
    pub fn starting_with_frames(&self) -> bool {
        !self.ready && !self.pending.is_empty()
    }

    /// Whether the guest sent frames no one took yet (`take_received`).
    pub fn has_received(&self) -> bool {
        !self.received.is_empty()
    }

    /// Why the worker is not settled (`settled`), if it is not.
    pub fn unsettled(&self) -> Option<&'static str> {
        if !self.ready {
            return None;
        }
        if !self.pending.is_empty() {
            return Some(match self.stepping {
                true => "frames wait for the step in flight to end",
                false => "frames wait for a step",
            });
        }
        let steps = self.stepping || self.following;
        (steps && self.carrying).then_some("a step on the host's frames is in flight")
    }

    pub fn take_received(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.received)
    }

    pub fn take_presented(&mut self) -> Option<(Vec<C::Presented>, u64)> {
        if self.presented.is_empty() {
            return None;
        }
        Some((std::mem::take(&mut self.presented), self.presents))
    }

    /// The surfaces the guest let go of since the last call, and has not presented again.
    pub fn take_released(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.released)
    }

    pub fn take_stepped(&mut self) -> Steps {
        std::mem::take(&mut self.stepped)
    }

    fn handle(&mut self, event: Event<C::Presented>) -> Option<String> {
        match event {
            Event::Ready(produced) => {
                self.ready = true;
                self.absorb(produced);
            }
            Event::Stepped(produced) => {
                self.stepping = false;
                self.taken_in = self.sent();
                self.stepped.merge(Steps::of(1, produced.took));
                self.absorb(produced);
            }
            Event::Ran(produced) => {
                self.stepped.merge(Steps::of(0, produced.took));
                self.absorb(produced);
            }
            Event::Failed(error) => return Some(error),
        }
        None
    }

    fn absorb(&mut self, produced: Produced<C::Presented>) {
        self.following = produced.follows;
        self.steps += u64::from(produced.follows);
        for frame in &produced.outbound {
            let _ = self.ops.relayed(frame);
        }
        self.received.extend(produced.outbound);
        for surface in produced.released {
            self.presented.retain(|held| held.surface() != surface);
            if !self.released.contains(&surface) {
                self.released.push(surface);
            }
        }
        for presented in produced.presented {
            self.released
                .retain(|surface| *surface != presented.surface());
            self.presented
                .retain(|held| held.surface() != presented.surface());
            self.presented.push(presented);
        }
        if produced.painted {
            self.took = Some(produced.took);
            self.presents += 1;
        }
    }
}

#[cfg(test)]
mod tests;
