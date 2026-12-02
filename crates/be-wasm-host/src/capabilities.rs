//! What a spawner grants a sandbox instance beside its frames (plans/host_as_platform_adapter.md,
//! step 5a): `be3:capabilities` (crates/be-wasm-capabilities-api), answered at the instance's own
//! end of its channel, on its thread, never through the spawner. `Capable` wraps the guest a
//! thread runs: of what the guest sends, the frames of its capability calls go to a host
//! connection of its own and the rest on to the spawner; what those calls answer arrives from
//! other threads (a socket's, a request's, the timer's) into its inbox, which asks the guest's
//! thread for a step of its own (`HostSteps`), so a socket's message wakes the instance at once.
//!
//! Files and randomness are WASI's: a granted directory is preopened as `/data`
//! (`Wasi::app_with_files`), and a staged app's `random_get` already reads the OS.

use std::{
    collections::{BTreeMap, BinaryHeap, HashMap, VecDeque},
    path::PathBuf,
    sync::{
        Arc, Condvar, LazyLock, Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

pub use be_wasm_capabilities_api::host::{Net, Socket, SocketEvent, SocketEvents};
use be_wasm_capabilities_api::{
    net::{Failure, Response, embed::Call as NetCall},
    timers::embed::Call as TimersCall,
};
use be_wasm_guest_host::{
    Produced, Wake,
    thread::{HostSteps, Runnable},
};
use be_wasm_ops::{Connection, Frame, Incoming, OpError, OpId, Outcome, Side, Started};

/// Why a call to a capability the instance was not granted fails.
pub const NOT_GRANTED: &str = "the instance was not granted this capability";

/// What an instance may do beside its frames. Only a staged app's module may be granted any.
#[derive(Clone, Default)]
pub struct Grants {
    /// The network, as the host reaches it (`Net`).
    pub net: Option<Arc<dyn Net>>,
    /// Sleeping on the host's monotonic clock.
    pub timers: bool,
    /// A directory preopened to it as `/data`, which must exist.
    pub files: Option<PathBuf>,
    /// Interfaces beside `be3:capabilities` answered at its end as these are, each made on its
    /// thread as it starts (`Interface`): the sandbox, for the block stack's type modules.
    pub interfaces: Vec<MakeInterface>,
}

impl Grants {
    /// Whether it grants nothing.
    pub fn is_empty(&self) -> bool {
        self.net.is_none() && !self.timers && self.files.is_none() && self.interfaces.is_empty()
    }
}

/// An interface beside `be3:capabilities` an instance is granted, answered at its end of its
/// channel on its thread as the capabilities are, never through its spawner: be-wasm-sandbox-host's
/// `Server` for the block stack's type modules. Its calls' frames are routed to it by their method
/// (`accepts`) and their op (`serves`).
pub trait Interface {
    /// Whether `started`, whose arguments are left out, is one of its calls.
    fn accepts(&self, started: &Started) -> bool;
    /// Whether it serves `op`: a call it took or a resource it made, until it answered or ended.
    fn serves(&self, op: OpId) -> bool;
    /// Takes one of its calls, answering it onto `connection` now or later (`poll`).
    fn call(&mut self, started: Started, connection: &mut Connection);
    /// The guest canceled `op`, which it serves.
    fn canceled(&mut self, op: OpId, connection: &mut Connection);
    /// Answers what finished since, onto `connection`.
    fn poll(&mut self, connection: &mut Connection);
    /// Why it has work left that the instance's spawner waits on to call the instance settled
    /// (be-wasm-host's `Instance::unsettled`), as of its latest `poll`: a type module's step.
    fn unsettled(&self) -> Option<&'static str>;
    /// How many resources it holds for the instance: instances it spawned.
    fn holds(&self) -> usize;
}

/// Makes an instance's `Interface` as it starts, given what asks for a step of the instance's own
/// (for an answer that arrived from another thread), after which the interface is polled.
pub type MakeInterface =
    Arc<dyn Fn(Arc<dyn Fn() + Send + Sync>) -> Box<dyn Interface> + Send + Sync>;

/// An answer that came back from another thread, waiting for the guest's next step.
enum Arrived {
    Socket(OpId, SocketEvent),
    Sent(OpId, Result<(), String>),
    Fetched(OpId, Result<Response, Failure>),
    Slept(OpId),
}

/// Where answers arrive, and how they ask for the step that hands them over.
#[derive(Clone, Default)]
struct Inbox {
    arrived: Arc<Mutex<Vec<Arrived>>>,
    steps: Arc<OnceLock<HostSteps>>,
    /// Whether a step was asked for that has not taken what arrived yet, so many arrivals ask for
    /// one step.
    asked: Arc<AtomicBool>,
}

impl Inbox {
    fn put(&self, arrived: Arrived) {
        self.arrived
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(arrived);
        if !self.asked.swap(true, Ordering::AcqRel) {
            self.step();
        }
    }

    fn step(&self) {
        if let Some(steps) = self.steps.get() {
            steps.step();
        }
    }

    fn take(&self) -> Vec<Arrived> {
        // Cleared first, so what arrives while this takes asks for a step of its own.
        self.asked.store(false, Ordering::Release);
        std::mem::take(&mut *self.arrived.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

type Answer<T> = Box<dyn FnOnce(&T) -> (OpId, Outcome)>;

/// The start of what a frame says, as be-wasm-ops' `Frame` encodes it, variant for variant, up
/// to the method: what `Serving::ours` reads to tell a capability call's frames apart.
#[derive(serde::Deserialize)]
enum Peeked {
    Start {
        op: OpId,
        parent: Option<OpId>,
        method: be_wasm_ops::MethodId,
    },
    /// What follows the kind is left unread.
    Yield,
    Complete,
    Cancel {
        op: OpId,
    },
    Credit {
        op: OpId,
    },
}

/// A socket as its instance holds it.
struct Held {
    socket: Box<dyn Socket>,
    /// Whether it opened, once it said.
    opened: Option<Result<(), String>>,
    messages: VecDeque<Vec<u8>>,
    /// How it ended, once it did.
    ended: Option<Result<(), String>>,
    opening: Option<(OpId, Answer<Result<(), String>>)>,
    next: Option<(OpId, Answer<Result<Option<Vec<u8>>, String>>)>,
}

impl Held {
    /// A socket that has said nothing yet, or one that `failed` to open and ended so.
    fn new(socket: Box<dyn Socket>, failed: Option<Result<(), String>>) -> Self {
        Self {
            socket,
            opened: failed.clone(),
            messages: VecDeque::new(),
            ended: failed,
            opening: None,
            next: None,
        }
    }

    /// Answers what it can of what waits, onto `connection`.
    fn answer(&mut self, connection: &mut Connection) {
        if let Some(opened) = &self.opened
            && let Some((_, answer)) = self.opening.take()
        {
            let (op, outcome) = answer(opened);
            connection.complete(op, outcome);
        }
        let next = match (self.messages.pop_front(), &self.ended) {
            (Some(message), _) => Some(Ok(Some(message))),
            (None, Some(Ok(()))) => Some(Ok(None)),
            (None, Some(Err(failure))) => Some(Err(failure.clone())),
            (None, None) => None,
        };
        match (next, self.next.take()) {
            (Some(next), Some((_, answer))) => {
                let (op, outcome) = answer(&next);
                connection.complete(op, outcome);
            }
            (Some(Ok(Some(message))), None) => self.messages.push_front(message),
            (_, waiting) => self.next = waiting,
        }
    }
}

/// The socket of an instance not granted the network, which sends nothing.
struct Refused;

impl Socket for Refused {
    fn send(&mut self, _: Vec<u8>, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
        done(Err(NOT_GRANTED.to_owned()));
    }
}

/// The calls answered on the guest's thread: its host connection and what each call waits on.
struct Serving {
    grants: Grants,
    inbox: Inbox,
    connection: Connection,
    sockets: BTreeMap<OpId, Held>,
    sending: HashMap<OpId, Answer<Result<(), String>>>,
    fetching: HashMap<OpId, Answer<Result<Response, Failure>>>,
    sleeping: HashMap<OpId, (Answer<()>, Arc<AtomicBool>)>,
    /// What the host connection answered, for the guest's next step.
    ready: Vec<Vec<u8>>,
    /// The other interfaces it was granted (`Grants::interfaces`).
    interfaces: Vec<Box<dyn Interface>>,
}

impl Serving {
    fn new(grants: Grants, inbox: Inbox) -> Self {
        let interfaces = grants
            .interfaces
            .iter()
            .map(|make| {
                let inbox = inbox.clone();
                make(Arc::new(move || inbox.step()))
            })
            .collect();
        Self {
            interfaces,
            grants,
            inbox,
            connection: Connection::new(Side::Host),
            sockets: BTreeMap::new(),
            sending: HashMap::new(),
            fetching: HashMap::new(),
            sleeping: HashMap::new(),
            ready: Vec::new(),
        }
    }

    /// Whether `frame`, which the guest sent, is one of its capability calls or about one. Only
    /// the frame's kind, op and method are read (`Peeked`), never its arguments, so a large frame
    /// the spawner gets (an editor's snapshot) is not copied to be told apart.
    fn ours(&self, frame: &[u8]) -> bool {
        let Some(peeked) = frame
            .get(4..)
            .and_then(|payload| postcard::take_from_bytes::<Peeked>(payload).ok())
        else {
            return false;
        };
        match peeked.0 {
            Peeked::Start { op, parent, method } => {
                let started = Started {
                    op,
                    parent,
                    method,
                    args: Vec::new(),
                };
                NetCall::accepts(&started)
                    || TimersCall::accepts(&started)
                    || self
                        .interfaces
                        .iter()
                        .any(|interface| interface.accepts(&started))
            }
            Peeked::Cancel { op } | Peeked::Credit { op } => {
                self.serves(op) || self.interfaces.iter().any(|interface| interface.serves(op))
            }
            Peeked::Yield | Peeked::Complete => false,
        }
    }

    /// A capability call's start, with no parent unless the parent is one of its own resources (a
    /// socket, an interface's), held or `starting` in this batch (a resource's calls are started
    /// under it, which is how they name it). A guest may start a call
    /// under an op its spawner started (as an editor's calls run under its editor's op), which the
    /// host's connection never saw and would end the call for at once: the call is the
    /// instance's own, and the guest's connection cancels it itself when that parent ends.
    /// Answers the frame to take, and the op it starts, if it starts one.
    fn unparented(&self, frame: Vec<u8>, starting: &[OpId]) -> (Vec<u8>, Option<OpId>) {
        let Ok(Frame::Start {
            op,
            parent,
            method,
            args,
        }) = be_wasm_ops::decode_frame::<Frame>(&frame)
        else {
            return (frame, None);
        };
        let ours = |parent: &OpId| {
            self.sockets.contains_key(parent)
                || starting.contains(parent)
                || self
                    .interfaces
                    .iter()
                    .any(|interface| interface.serves(*parent))
        };
        if parent.is_none_or(|parent| ours(&parent)) {
            return (frame, Some(op));
        }
        let frame = be_wasm_ops::encode_frame(&Frame::Start {
            op,
            parent: None,
            method,
            args,
        });
        (frame, Some(op))
    }

    fn serves(&self, op: OpId) -> bool {
        self.sockets.contains_key(&op)
            || self.sending.contains_key(&op)
            || self.fetching.contains_key(&op)
            || self.sleeping.contains_key(&op)
            || self.sockets.values().any(|held| {
                held.opening
                    .as_ref()
                    .is_some_and(|(waiting, _)| *waiting == op)
            })
            || self.sockets.values().any(|held| {
                held.next
                    .as_ref()
                    .is_some_and(|(waiting, _)| *waiting == op)
            })
    }

    /// Splits what the guest sent: its capability frames are taken here, the rest returned for the
    /// spawner.
    fn route(&mut self, outbound: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
        let mut onward = Vec::with_capacity(outbound.len());
        // The calls this batch starts, which a later frame of it may start a call under (a
        // socket and its first calls), before `serve` holds them.
        let mut starting = Vec::new();
        for frame in outbound {
            if self.ours(&frame) {
                let (frame, started) = self.unparented(frame, &starting);
                starting.extend(started);
                // A frame that does not decode was not taken for ours.
                let _ = self.connection.receive(&frame);
            } else {
                onward.push(frame);
            }
        }
        self.serve();
        onward
    }

    /// Takes in what arrived from other threads.
    fn take_arrived(&mut self) {
        for interface in &mut self.interfaces {
            interface.poll(&mut self.connection);
        }
        for arrived in self.inbox.take() {
            match arrived {
                Arrived::Socket(socket, event) => {
                    let Some(held) = self.sockets.get_mut(&socket) else {
                        continue;
                    };
                    match event {
                        SocketEvent::Opened(opened) => {
                            // One that did not open has ended so too, which a waiting `next`
                            // hears.
                            if let Err(failure) = &opened {
                                held.ended.get_or_insert_with(|| Err(failure.clone()));
                            }
                            held.opened = Some(opened);
                        }
                        SocketEvent::Message(message) => held.messages.push_back(message),
                        SocketEvent::Ended(ended) => held.ended = Some(ended),
                    }
                    held.answer(&mut self.connection);
                }
                Arrived::Sent(op, sent) => {
                    if let Some(answer) = self.sending.remove(&op) {
                        let (op, outcome) = answer(&sent);
                        self.connection.complete(op, outcome);
                    }
                }
                Arrived::Fetched(op, fetched) => {
                    if let Some(answer) = self.fetching.remove(&op) {
                        let (op, outcome) = answer(&fetched);
                        self.connection.complete(op, outcome);
                    }
                }
                Arrived::Slept(op) => {
                    if let Some((answer, _)) = self.sleeping.remove(&op) {
                        let (op, outcome) = answer(&());
                        self.connection.complete(op, outcome);
                    }
                }
            }
        }
    }

    /// Answers the calls the host connection heard.
    fn serve(&mut self) {
        while let Some(incoming) = self.connection.next_event() {
            match incoming {
                Incoming::Started(started) if NetCall::accepts(&started) => {
                    if let Some(call) = NetCall::accept(&mut self.connection, started) {
                        self.net(call);
                    }
                }
                Incoming::Started(started) if TimersCall::accepts(&started) => {
                    if let Some(call) = TimersCall::accept(&mut self.connection, started) {
                        self.timers(call);
                    }
                }
                Incoming::Started(started) => {
                    match self
                        .interfaces
                        .iter_mut()
                        .find(|interface| interface.accepts(&started))
                    {
                        Some(interface) => interface.call(started, &mut self.connection),
                        None => self
                            .connection
                            .complete(started.op, Outcome::Err(OpError::Unsupported)),
                    }
                }
                Incoming::Canceled { op } => {
                    match self
                        .interfaces
                        .iter_mut()
                        .find(|interface| interface.serves(op))
                    {
                        Some(interface) => interface.canceled(op, &mut self.connection),
                        None => self.canceled(op),
                    }
                }
                Incoming::Yielded { .. }
                | Incoming::Completed { .. }
                | Incoming::Credited { .. } => {}
            }
        }
        self.ready.extend(self.connection.take_outbound());
    }

    fn net(&mut self, call: NetCall) {
        let net = self.grants.net.clone();
        match call {
            NetCall::SocketNew {
                resource,
                url,
                headers,
            } => {
                let op = resource.op();
                let held = match net {
                    Some(net) => {
                        let inbox = self.inbox.clone();
                        let socket = net.connect(
                            url,
                            headers,
                            Box::new(move |event| inbox.put(Arrived::Socket(op, event))),
                        );
                        Held::new(socket, None)
                    }
                    // Held as a socket that could not open, so its calls say why.
                    None => Held::new(Box::new(Refused), Some(Err(NOT_GRANTED.to_owned()))),
                };
                self.sockets.insert(op, held);
            }
            NetCall::SocketOpened { this, reply } => match self.sockets.get_mut(&this.op()) {
                Some(held) => {
                    held.opening = Some((reply.op(), Box::new(move |value| reply.answer(value))));
                    held.answer(&mut self.connection);
                }
                None => reply.fail(&mut self.connection, OpError::Canceled),
            },
            NetCall::SocketNext { this, reply } => match self.sockets.get_mut(&this.op()) {
                Some(held) => {
                    held.next = Some((reply.op(), Box::new(move |value| reply.answer(value))));
                    held.answer(&mut self.connection);
                }
                None => reply.fail(&mut self.connection, OpError::Canceled),
            },
            NetCall::SocketSend {
                this,
                reply,
                message,
            } => match self.sockets.get_mut(&this.op()) {
                Some(held) => {
                    let op = reply.op();
                    self.sending
                        .insert(op, Box::new(move |value| reply.answer(value)));
                    let inbox = self.inbox.clone();
                    held.socket.send(
                        message,
                        Box::new(move |sent| inbox.put(Arrived::Sent(op, sent))),
                    );
                }
                None => reply.fail(&mut self.connection, OpError::Canceled),
            },
            NetCall::Fetch { reply, request } => {
                let Some(net) = net else {
                    reply.fail(&mut self.connection, OpError::Denied);
                    return;
                };
                let op = reply.op();
                self.fetching
                    .insert(op, Box::new(move |value| reply.answer(value)));
                let inbox = self.inbox.clone();
                net.fetch(
                    request,
                    Box::new(move |fetched| inbox.put(Arrived::Fetched(op, fetched))),
                );
            }
        }
    }

    fn timers(&mut self, call: TimersCall) {
        let TimersCall::SleepUntil { reply, at } = call;
        if !self.grants.timers {
            reply.fail(&mut self.connection, OpError::Denied);
            return;
        }
        let op = reply.op();
        let inbox = self.inbox.clone();
        let canceled = timer::at(at, Box::new(move || inbox.put(Arrived::Slept(op))));
        self.sleeping
            .insert(op, (Box::new(move |value| reply.answer(value)), canceled));
    }

    fn canceled(&mut self, op: OpId) {
        if let Some(held) = self.sockets.remove(&op) {
            for waiting in [held.opening.map(|(op, _)| op), held.next.map(|(op, _)| op)]
                .into_iter()
                .flatten()
            {
                self.connection
                    .complete(waiting, Outcome::Err(OpError::Canceled));
            }
            drop(held.socket);
            self.connection.complete(op, Outcome::returned(&()));
            return;
        }
        if let Some((_, canceled)) = self.sleeping.remove(&op) {
            timer::cancel(&canceled);
        } else if self.sending.remove(&op).is_none() && self.fetching.remove(&op).is_none() {
            let Some(held) = self.sockets.values_mut().find(|held| {
                held.opening
                    .as_ref()
                    .is_some_and(|(waiting, _)| *waiting == op)
                    || held
                        .next
                        .as_ref()
                        .is_some_and(|(waiting, _)| *waiting == op)
            }) else {
                return;
            };
            if held
                .opening
                .as_ref()
                .is_some_and(|(waiting, _)| *waiting == op)
            {
                held.opening = None;
            } else {
                held.next = None;
            }
        }
        self.connection
            .complete(op, Outcome::Err(OpError::Canceled));
    }
}

impl Drop for Serving {
    /// Its sleeps fire for no one now: the timer lets go of them at once.
    fn drop(&mut self) {
        for (_, canceled) in self.sleeping.values() {
            timer::cancel(canceled);
        }
    }
}

/// A guest run with what its spawner granted it: its capability calls are answered here, on its
/// own thread, and only its other frames reach the spawner. One granted nothing passes everything
/// through.
pub(crate) struct Capable<R> {
    guest: R,
    serving: Option<Serving>,
    /// What its interfaces are doing, as of its latest step, for its spawner's thread.
    granted: Granted,
    /// Whether that changed in a step whose end has not been reported yet (`take_wake`).
    changed: bool,
}

/// What an instance's granted interfaces are doing, written on its thread as each step ends and
/// read on its spawner's. It is written before the step's end is reported, and an interface
/// whose work ends asks for a step, which writes it again.
pub(crate) type Granted = Arc<Mutex<Interfaces>>;

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Interfaces {
    /// Why they have work left (`Interface::unsettled`), or answers wait for the instance.
    pub(crate) unsettled: Option<&'static str>,
    /// The resources they hold for it (`Interface::holds`).
    pub(crate) holds: usize,
}

impl<R> Capable<R> {
    pub(crate) fn new(guest: R, grants: Grants, granted: Granted) -> Self {
        // Any grant at all answers every capability call here, refusing those not granted, so
        // none reaches a spawner that may not speak them.
        let serving = (!grants.is_empty()).then(|| Serving::new(grants, Inbox::default()));
        Self {
            guest,
            serving,
            granted,
            changed: false,
        }
    }

    fn produced<P>(&mut self, mut produced: Produced<P>) -> Produced<P> {
        if let Some(serving) = &mut self.serving {
            produced.outbound = serving.route(std::mem::take(&mut produced.outbound));
            if !serving.ready.is_empty() {
                serving.inbox.step();
            }
            let interfaces = &serving.interfaces;
            let now = Interfaces {
                unsettled: match serving.ready.is_empty() {
                    true => interfaces
                        .iter()
                        .find_map(|interface| interface.unsettled()),
                    false => Some("answers wait for the instance's next step"),
                },
                holds: interfaces.iter().map(|interface| interface.holds()).sum(),
            };
            let mut granted = self.granted.lock().unwrap_or_else(PoisonError::into_inner);
            self.changed |= *granted != now;
            *granted = now;
        }
        produced
    }
}

impl<R: Runnable> Runnable for Capable<R> {
    type Presented = R::Presented;

    fn start(&mut self) -> Result<Produced<R::Presented>, String> {
        let produced = self.guest.start()?;
        Ok(self.produced(produced))
    }

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<R::Presented>, String> {
        let frames = match &mut self.serving {
            Some(serving) => {
                serving.take_arrived();
                serving.ready.extend(serving.connection.take_outbound());
                let mut answered = std::mem::take(&mut serving.ready);
                answered.extend(frames);
                answered
            }
            None => frames,
        };
        let produced = self.guest.step(frames)?;
        Ok(self.produced(produced))
    }

    /// A step that changed what its interfaces are doing wakes the spawner, which reads it, even
    /// when the step sent nothing (a quiet `Event::Ran` otherwise wakes no one).
    fn take_wake(&mut self) -> bool {
        self.guest.take_wake() | std::mem::take(&mut self.changed)
    }

    fn on_wake(&self, wake: Wake) {
        self.guest.on_wake(wake);
    }

    fn on_host_steps(&mut self, steps: HostSteps) {
        if let Some(serving) = &self.serving {
            let _ = serving.inbox.steps.set(steps.clone());
        }
        self.guest.on_host_steps(steps);
    }

    fn stop(&mut self) {
        // Dropping the sockets closes them, and a sleep that fires later finds no step to ask.
        self.serving = None;
        *self.granted.lock().unwrap_or_else(PoisonError::into_inner) = Interfaces::default();
        self.guest.stop();
    }
}

/// One thread for every sleep in the process, firing each at its time on the monotonic clock
/// WASI reads to guests.
mod timer {
    use super::*;

    struct Due {
        at: u64,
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

    #[derive(Default)]
    struct Timers {
        due: BinaryHeap<Due>,
        order: u64,
        running: bool,
        /// How many of `due` were canceled since it was last compacted (`cancel`).
        canceled: usize,
    }

    static TIMERS: LazyLock<(Mutex<Timers>, Condvar)> = LazyLock::new(Default::default);

    /// Calls `fire` once the monotonic clock reaches `at` nanoseconds, unless the flag it answers
    /// is set first.
    pub(super) fn at(at: u64, fire: Box<dyn FnOnce() + Send>) -> Arc<AtomicBool> {
        let canceled = Arc::new(AtomicBool::new(false));
        let (timers, changed) = &*TIMERS;
        let mut held = timers.lock().unwrap_or_else(PoisonError::into_inner);
        held.order += 1;
        let order = held.order;
        held.due.push(Due {
            at,
            order,
            fire,
            canceled: Arc::clone(&canceled),
        });
        if !held.running {
            held.running = std::thread::Builder::new()
                .name("wasm timers".to_owned())
                .spawn(run)
                .is_ok();
        }
        changed.notify_all();
        canceled
    }

    /// Cancels the sleep `canceled` is the flag of: the timer lets go of it, and of what it holds
    /// (its instance's inbox), at once, whether or not it is the soonest.
    pub(super) fn cancel(canceled: &AtomicBool) {
        canceled.store(true, Ordering::Release);
        let (timers, changed) = &*TIMERS;
        let mut held = timers.lock().unwrap_or_else(PoisonError::into_inner);
        held.canceled += 1;
        // Sorting the rest again costs more than one cancel saves, until they are most of it.
        if held.canceled * 2 > held.due.len() {
            held.due.retain(|due| !due.canceled.load(Ordering::Acquire));
            held.canceled = 0;
        }
        changed.notify_all();
    }

    fn run() {
        let (timers, changed) = &*TIMERS;
        let mut held = timers.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            // A canceled sleep goes as soon as it is the soonest, not when it falls due.
            while held
                .due
                .peek()
                .is_some_and(|due| due.canceled.load(Ordering::Acquire))
            {
                held.due.pop();
            }
            let now = crate::wasi::monotonic();
            let mut fired = Vec::new();
            while held.due.peek().is_some_and(|due| due.at <= now) {
                if let Some(due) = held.due.pop()
                    && !due.canceled.load(Ordering::Acquire)
                {
                    fired.push(due.fire);
                }
            }
            if !fired.is_empty() {
                drop(held);
                for fire in fired {
                    fire();
                }
                held = timers.lock().unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            held = match held.due.peek() {
                Some(due) => {
                    let wait = Duration::from_nanos(due.at.saturating_sub(now));
                    changed
                        .wait_timeout(held, wait)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
                None => changed.wait(held).unwrap_or_else(PoisonError::into_inner),
            };
        }
    }
}

#[cfg(test)]
mod tests;
