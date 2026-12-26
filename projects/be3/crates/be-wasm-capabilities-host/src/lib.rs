//! Answering what an instance its spawner granted `be3:capabilities` calls
//! (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md), wherever its end of its channel is: on
//! its thread natively (be-wasm-host's `Capable`), in its worker on the web
//! (be-wasm-capabilities-shim). `Serving` splits what the guest sends into its capability calls,
//! which it answers, and the frames for its spawner, and takes in what the calls answer from
//! wherever they arrive (`Inbox`), asking the instance for a step of its own to hand them over.
//! What it needs of its platform is the network (`Net`), a timer (`Timers`), the sound output
//! (`Audio`) and a way to ask for that step.

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::{
        Arc, Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

pub use be_wasm_capabilities_api::host::{
    Audio, Fetching, Net, Output, OutputEvent, OutputEvents, Socket, SocketEvent, SocketEvents,
};
use be_wasm_capabilities_api::{
    audio::embed::Call as AudioCall,
    net::{
        Failure, MAX_WAITING_HEARD, MAX_WAITING_SENDS, MESSAGE_WEIGHT, Response,
        embed::Call as NetCall,
    },
    timers::embed::Call as TimersCall,
};
use be_wasm_guest_host::pipe::{Change, Crossing, End};
use be_wasm_ops::{Connection, FrameHead, Incoming, OpError, OpId, Outcome, Side, Started};
use be_wasm_sandbox_api::served::embed::Call as ServedCall;

mod siblings;

pub use siblings::Role;
use siblings::Siblings;

/// Why a call to a capability the instance was not granted fails.
pub const NOT_GRANTED: &str = "the instance was not granted this capability";

/// Why a stream cannot open on a host with no sound output (`NoOutput`).
pub const NO_OUTPUT: &str = "This host has no sound output";

/// The sound output of a host that has none: an instance granted sound there opens streams that
/// say they cannot, answered at its own end as any granted call is.
pub struct NoOutput;

impl Audio for NoOutput {
    fn open(
        &self,
        _: be_wasm_capabilities_api::audio::Format,
        mut events: OutputEvents,
    ) -> Box<dyn Output> {
        events(OutputEvent::Opened(Err(NO_OUTPUT.to_owned())));
        Box::new(Mute)
    }
}

/// Sleeping on the clock the instance reads as its monotonic one: a thread natively, the worker's
/// `setTimeout` on the web.
pub trait Timers: Send + Sync {
    /// Calls `fire` once that clock reaches `at` nanoseconds, unless the flag it answers is
    /// canceled first (`cancel`).
    fn at(&self, at: u64, fire: Box<dyn FnOnce() + Send>) -> Arc<AtomicBool>;
    /// Cancels the sleep `canceled` is the flag of, letting go of what it holds at once.
    fn cancel(&self, canceled: &Arc<AtomicBool>);
}

/// What an instance is granted that `Serving` answers: the capabilities, and interfaces beside
/// them. Files and randomness are its WASI's, which its platform sets up.
#[derive(Clone, Default)]
pub struct Grants {
    pub net: Option<Arc<dyn Net>>,
    pub timers: Option<Arc<dyn Timers>>,
    pub audio: Option<Arc<dyn Audio>>,
    /// `be3:sandbox`: what the instance spawns.
    pub sandbox: Option<MakeInterface>,
    /// The platform's interfaces of an extension, each by its name.
    pub extensions: Vec<(String, MakeInterface)>,
}

/// What a running instance is granted, or has taken back (`Serving::regrant`). Timers and files
/// are not among them: its WASI's clock and directories are set as it starts.
pub enum Regrant {
    Net(Option<Arc<dyn Net>>),
    Audio(Option<Arc<dyn Audio>>),
    /// The sandbox, in place of one it holds, or taken back.
    Sandbox(Option<MakeInterface>),
    /// The extension of this name, or taken back.
    Extension(String, Option<GivenExtension>),
    /// What it holds of another of its spawner's by this name, or serves one.
    Sibling(String, Role, Change<End>),
}

/// An extension given to an instance while it runs (`Regrant::Extension`).
#[derive(Clone)]
pub struct GivenExtension {
    /// Whether the instance holds its shell-only part too, now.
    pub shell: bool,
    /// Its interface, in place of one it holds: none where it goes on with the one it holds, or
    /// where the host offers nothing of the extension.
    pub interface: Option<MakeInterface>,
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
    /// Answers what finished since, onto `connection`: also called once all that a step of the
    /// instance's asked is served.
    fn poll(&mut self, connection: &mut Connection);
    /// Why it has work left that the instance's spawner waits on to call the instance settled
    /// (be-wasm-host's `Instance::unsettled`), as of its latest `poll`: a type module's step.
    fn unsettled(&self) -> Option<&'static str>;
    /// How many resources it holds for the instance: instances it spawned.
    fn holds(&self) -> usize;
    /// What the instance holds changes to `regrant`, which the sandbox passes on to what it
    /// spawned: a grant taken from the instance goes from each instance below it.
    fn regranted(&mut self, regrant: &Regrant);
    /// The clock the instance sleeps on is held at `at` now (`Serving::clock_held`). Natively
    /// what it spawned shares the clock itself. One that spawns nothing has none to tell.
    #[cfg(target_arch = "wasm32")]
    fn clock_held(&mut self, _at: Option<f64>) {}
    /// It is taken back (`Serving::regrant`): every op it serves ends now, `denied`, and what
    /// it holds for the instance goes.
    fn revoked(&mut self, connection: &mut Connection);
}

/// Makes an instance's `Interface` as it starts, given what asks for a step of the instance's own
/// (for an answer that arrived from another thread), after which the interface is polled.
#[cfg(not(target_arch = "wasm32"))]
pub type MakeInterface =
    Arc<dyn Fn(Arc<dyn Fn() + Send + Sync>) -> Box<dyn Interface> + Send + Sync>;
/// On the web an instance's worker makes it on its one thread, of what the browser holds.
#[cfg(target_arch = "wasm32")]
pub type MakeInterface = Arc<dyn Fn(Arc<dyn Fn() + Send + Sync>) -> Box<dyn Interface>>;

/// An answer that came back from another thread, waiting for the guest's next step.
enum Arrived {
    Socket(OpId, SocketEvent),
    Sent(OpId, Result<(), String>),
    Fetched(OpId, Result<Response, Failure>),
    Slept(OpId),
    Output(OpId, OutputEvent),
    Written(OpId, Result<(), String>),
}

/// What asks the instance for a step of its own, to hand over what arrived.
pub type Step = Arc<dyn Fn() + Send + Sync>;

/// Where answers arrive, and how they ask for the step that hands them over.
#[derive(Clone, Default)]
struct Inbox {
    arrived: Arc<Mutex<Vec<Arrived>>>,
    steps: Arc<OnceLock<Step>>,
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
        if let Some(step) = self.steps.get() {
            step();
        }
    }

    fn take(&self) -> Vec<Arrived> {
        // Cleared first, so what arrives while this takes asks for a step of its own.
        self.asked.store(false, Ordering::Release);
        std::mem::take(&mut *self.arrived.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The most bytes of an instance's frames one `next` answers, but for a longer frame alone: far
/// under the longest frame that crosses to a guest (be-wasm-canonical's `LONGEST`).
pub const NEXT_BYTES: usize = 64 << 20;

/// Takes the frames of `received` that one `next` answers: what is past `NEXT_BYTES` waits for
/// the `next` after, as all of it is one frame to whoever asked.
pub fn within(received: &mut Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    let mut bytes = 0;
    let within = received.iter().take_while(|frame| {
        bytes += frame.len();
        bytes <= NEXT_BYTES
    });
    let count = within.count().max(1);
    received.drain(..count).collect()
}

type Answer<T> = Box<dyn FnOnce(&T) -> (OpId, Outcome)>;

/// How much of a frame's start `Serving::claims` needs: its head, of at most two op ids,
/// a method and a flag.
pub const CLAIM_HEAD: usize = 64;

/// A socket as its instance holds it.
struct Held {
    socket: Box<dyn Socket>,
    /// Whether it opened, once it said.
    opened: Option<Result<(), String>>,
    messages: VecDeque<Vec<u8>>,
    /// What `messages` weigh (`net::MAX_WAITING_HEARD`).
    heard: usize,
    /// What its sends not handed to its connection yet weigh (`net::MAX_WAITING_SENDS`).
    waiting: usize,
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
            heard: 0,
            waiting: 0,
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
        let taken = self.messages.pop_front();
        if let Some(message) = &taken {
            self.heard -= weight(message);
        }
        let next = match (taken, &self.ended) {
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
            (Some(Ok(Some(message))), None) => {
                self.heard += weight(&message);
                self.messages.push_front(message);
            }
            (_, waiting) => self.next = waiting,
        }
    }
}

/// What a message waiting on a socket counts against its bounds.
fn weight(message: &[u8]) -> usize {
    message.len() + MESSAGE_WEIGHT
}

/// A sound stream as its instance holds it.
struct HeldOutput {
    output: Box<dyn Output>,
    /// Whether it opened, once it said.
    opened: Option<Result<(), String>>,
    /// Whether everything written has played since a `drained` last heard so.
    drained: bool,
    opening: Option<(OpId, Answer<Result<(), String>>)>,
    draining: Option<(OpId, Answer<()>)>,
}

impl HeldOutput {
    fn new(output: Box<dyn Output>, failed: Option<Result<(), String>>) -> Self {
        Self {
            output,
            opened: failed,
            drained: false,
            opening: None,
            draining: None,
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
        if self.drained
            && let Some((_, answer)) = self.draining.take()
        {
            self.drained = false;
            let (op, outcome) = answer(&());
            connection.complete(op, outcome);
        }
    }

    fn waits(&self, op: OpId) -> bool {
        [
            &self.opening.as_ref().map(|(op, _)| *op),
            &self.draining.as_ref().map(|(op, _)| *op),
        ]
        .into_iter()
        .any(|waiting| *waiting == Some(op))
    }
}

/// The stream of an instance not granted sound, which plays nothing.
struct Mute;

impl Output for Mute {
    fn write(&mut self, _: Vec<f32>, room: Box<dyn FnOnce(Result<(), String>) + Send>) {
        room(Err(NOT_GRANTED.to_owned()));
    }

    fn pause(&mut self, _: bool) {}

    fn clear(&mut self) {}

    fn played(&self) -> u64 {
        0
    }
}

/// The socket of an instance not granted the network, which sends nothing.
struct Refused;

impl Socket for Refused {
    fn send(&mut self, _: Vec<u8>, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
        done(Err(NOT_GRANTED.to_owned()));
    }
}

/// The calls answered at the instance's end of its channel: its host connection and what each
/// call waits on.
pub struct Serving {
    net: Option<Arc<dyn Net>>,
    timers: Option<Arc<dyn Timers>>,
    audio: Option<Arc<dyn Audio>>,
    inbox: Inbox,
    connection: Connection,
    sockets: BTreeMap<OpId, Held>,
    /// Each send waiting, with its socket and what it weighs.
    sending: HashMap<OpId, (OpId, usize, Answer<Result<(), String>>)>,
    /// Each request waiting, with what cancels it once dropped.
    fetching: HashMap<OpId, (Answer<Result<Response, Failure>>, Fetching)>,
    sleeping: HashMap<OpId, (Answer<()>, Arc<AtomicBool>)>,
    outputs: BTreeMap<OpId, HeldOutput>,
    writing: HashMap<OpId, Answer<Result<(), String>>>,
    /// The ops that ended with what the guest's step was handed (`take_answers`), which it may
    /// have canceled, or credited, in that step before it heard: such a frame is taken and
    /// dropped, never passed on to the spawner.
    told: std::collections::HashSet<OpId>,
    /// The calls `claims` took for its own since the last `route`.
    claimed: std::collections::HashSet<OpId>,
    /// The calls the guest canceled in the step that started them, whose acknowledgements wait
    /// in `ready`: they ride with its next step and ask for none of their own, so a call started
    /// and dropped at once costs the instance no step.
    forgotten: std::collections::HashSet<OpId>,
    /// The calls the batch `route` takes starts, while `serve` takes it.
    starting: Vec<OpId>,
    /// What the host connection answered, for the guest's next step.
    ready: Vec<Vec<u8>>,
    /// The other interfaces it was granted.
    interfaces: Vec<(Name, Box<dyn Interface>)>,
    siblings: Siblings,
}

/// Which grant an interface was made for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Name {
    Sandbox,
    Extension(String),
}

impl Serving {
    /// Answers the calls `grants` covers, refusing the rest, for an instance that asks for its
    /// own steps once its platform says how (`set_step`).
    pub fn new(grants: Grants) -> Self {
        let inbox = Inbox::default();
        let sandbox = grants.sandbox.as_ref().map(|make| (Name::Sandbox, make));
        let extensions = grants
            .extensions
            .iter()
            .map(|(name, make)| (Name::Extension(name.clone()), make));
        let interfaces = sandbox
            .into_iter()
            .chain(extensions)
            .map(|(name, make)| (name, Self::make(&inbox, make)))
            .collect();
        Self {
            interfaces,
            net: grants.net,
            timers: grants.timers,
            audio: grants.audio,
            inbox,
            connection: Connection::new(Side::Host),
            sockets: BTreeMap::new(),
            sending: HashMap::new(),
            fetching: HashMap::new(),
            sleeping: HashMap::new(),
            outputs: BTreeMap::new(),
            writing: HashMap::new(),
            told: std::collections::HashSet::new(),
            claimed: std::collections::HashSet::new(),
            forgotten: std::collections::HashSet::new(),
            starting: Vec::new(),
            ready: Vec::new(),
            siblings: Siblings::default(),
        }
    }

    fn make(inbox: &Inbox, make: &MakeInterface) -> Box<dyn Interface> {
        let inbox = inbox.clone();
        make(Arc::new(move || inbox.step()))
    }

    /// Grants the running instance `regrant`, or takes it back: what it held open of a grant
    /// taken back (its sockets, its streams, its pending calls of it, an interface's ops) ends
    /// now, `denied`, and its calls of it from now on are refused as not granted. What that
    /// ended is answered at the instance's next step.
    pub fn regrant(&mut self, regrant: Regrant) {
        // What it spawned loses a grant first, while its own calls of it still stand.
        for (_, interface) in &mut self.interfaces {
            interface.regranted(&regrant);
        }
        match regrant {
            Regrant::Net(net) => {
                if net.is_none() {
                    self.end_sockets();
                }
                self.net = net;
            }
            Regrant::Audio(audio) => {
                if audio.is_none() {
                    self.end_outputs();
                }
                self.audio = audio;
            }
            Regrant::Sandbox(make) => self.replace(Name::Sandbox, make),
            // One it holds goes on where only its shell changed.
            Regrant::Extension(
                _,
                Some(GivenExtension {
                    interface: None, ..
                }),
            ) => {}
            Regrant::Extension(name, given) => self.replace(
                Name::Extension(name),
                given.and_then(|given| given.interface),
            ),
            Regrant::Sibling(name, role, change) => {
                let inbox = self.inbox.clone();
                self.siblings.regrant(
                    name,
                    role,
                    change,
                    Arc::new(move || inbox.step()),
                    &mut self.ready,
                    &mut self.connection,
                );
            }
        }
        self.ready.extend(self.connection.take_outbound());
        if self.has_answers() {
            self.ask_step();
        }
    }

    /// Ends the interface it holds by `name`, if any, and has `make`'s in its place.
    fn replace(&mut self, name: Name, make: Option<MakeInterface>) {
        if let Some(at) = self.interfaces.iter().position(|(held, _)| *held == name) {
            let (_, mut interface) = self.interfaces.remove(at);
            interface.revoked(&mut self.connection);
        }
        if let Some(make) = make {
            let interface = Self::make(&self.inbox, &make);
            self.interfaces.push((name, interface));
        }
    }

    /// Tells the sandbox where the clock the instance sleeps on is held now, in milliseconds, or
    /// none while it runs (be-wasm-guest-host's `guest.js`), for what it spawned.
    #[cfg(target_arch = "wasm32")]
    pub fn clock_held(&mut self, at: Option<f64>) {
        for (_, interface) in &mut self.interfaces {
            interface.clock_held(at);
        }
    }

    /// Ends its sockets and the network calls waiting, as the network is taken back.
    fn end_sockets(&mut self) {
        for (op, held) in std::mem::take(&mut self.sockets) {
            for waiting in [held.opening.map(|(op, _)| op), held.next.map(|(op, _)| op)]
                .into_iter()
                .flatten()
            {
                self.connection
                    .complete(waiting, Outcome::Err(OpError::Denied));
            }
            self.connection.complete(op, Outcome::Err(OpError::Denied));
        }
        let waiting: Vec<OpId> = self
            .sending
            .drain()
            .map(|(op, _)| op)
            .chain(self.fetching.drain().map(|(op, _)| op))
            .collect();
        for op in waiting {
            self.connection.complete(op, Outcome::Err(OpError::Denied));
        }
    }

    /// Ends its sound streams and the writes waiting, as sound is taken back.
    fn end_outputs(&mut self) {
        for (op, held) in std::mem::take(&mut self.outputs) {
            for waiting in [
                held.opening.map(|(op, _)| op),
                held.draining.map(|(op, _)| op),
            ]
            .into_iter()
            .flatten()
            {
                self.connection
                    .complete(waiting, Outcome::Err(OpError::Denied));
            }
            self.connection.complete(op, Outcome::Err(OpError::Denied));
        }
        let waiting: Vec<OpId> = self.writing.drain().map(|(op, _)| op).collect();
        for op in waiting {
            self.connection.complete(op, Outcome::Err(OpError::Denied));
        }
    }

    /// Whether the frame of `head`, which the guest sent, is one of its calls' answered here: a
    /// call it accepts, or a cancel or credit of one it serves, `starting` in this batch, or
    /// `claimed` ahead of it. Only a frame's head is read, never its arguments, so a large frame
    /// the spawner gets (an editor's snapshot) is not copied to be told apart.
    fn ours(&self, head: FrameHead, starting: &[OpId]) -> bool {
        match head {
            FrameHead::Start {
                op, parent, method, ..
            } => {
                let started = Started::new(op, parent, method, Vec::new());
                NetCall::accepts(&started)
                    || TimersCall::accepts(&started)
                    || AudioCall::accepts(&started)
                    || ServedCall::accepts(&started)
                    || self
                        .interfaces
                        .iter()
                        .any(|(_, interface)| interface.accepts(&started))
            }
            FrameHead::Cancel { op } | FrameHead::Credit { op, .. } => {
                self.serves(op)
                    || starting.contains(&op)
                    || self.claimed.contains(&op)
                    || self
                        .interfaces
                        .iter()
                        .any(|(_, interface)| interface.serves(op))
            }
            FrameHead::Yield { .. } | FrameHead::Complete { .. } => false,
        }
    }

    /// A capability call's start, with no parent unless the parent is one of its own resources (a
    /// socket, an interface's), held or `starting` in this batch (a resource's calls are started
    /// under it, which is how they name it). A guest may start a call
    /// under an op its spawner started (as an editor's calls run under its editor's op), which the
    /// host's connection never saw and would end the call for at once: the call is the
    /// instance's own, and the guest's connection cancels it itself when that parent ends.
    /// Answers the frame to take, and the op it starts, if it starts one.
    fn unparented(&self, mut frame: Vec<u8>, starting: &[OpId]) -> (Vec<u8>, Option<OpId>) {
        let Ok(FrameHead::Start { op, parent, .. }) = FrameHead::of(&frame) else {
            return (frame, None);
        };
        let ours = |parent: &OpId| {
            self.sockets.contains_key(parent)
                || self.outputs.contains_key(parent)
                || self.siblings.serves(*parent)
                || starting.contains(parent)
                || self
                    .interfaces
                    .iter()
                    .any(|(_, interface)| interface.serves(*parent))
        };
        if parent.is_none_or(|parent| ours(&parent)) {
            return (frame, Some(op));
        }
        // Its arguments are copied across undecoded, and the frame they came in zeroed, as they
        // may hold a secret.
        let unparented = be_wasm_ops::unparented_start(&frame);
        be_wasm_ops::scrub(&mut frame);
        (
            unparented.expect("a frame whose head was read as a start is one"),
            Some(op),
        )
    }

    fn serves(&self, op: OpId) -> bool {
        self.told.contains(&op)
            || self.siblings.serves(op)
            || self.sockets.contains_key(&op)
            || self.sending.contains_key(&op)
            || self.fetching.contains_key(&op)
            || self.sleeping.contains_key(&op)
            || self.outputs.contains_key(&op)
            || self.writing.contains_key(&op)
            || self.outputs.values().any(|held| held.waits(op))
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

    /// Whether a frame the guest sent, of which `head` is the start (`CLAIM_HEAD` bytes, or all of
    /// it if shorter), is one of its capability calls' frames, which `route` takes: so a caller
    /// that has to copy a frame to hand it over (the web's shim) copies only those.
    /// A call it claims counts as its own for the frames claimed after it, before `route` takes
    /// them (a call the guest cancels in the step that started it).
    pub fn claims(&mut self, head: &[u8]) -> bool {
        let Ok(head) = FrameHead::of(head) else {
            return false;
        };
        if self.ours(head, &[]) {
            if let FrameHead::Start { op, .. } = head {
                self.claimed.insert(op);
            }
            return true;
        }
        let siblings = self.siblings.takes(&head);
        if siblings {
            self.siblings.claim(&head);
        }
        siblings
    }

    /// Splits what the guest sent: its capability frames are taken here, those of its calls of
    /// another instance are on their way to it (`take_crossing`), and the rest returned for the
    /// spawner. Asks for a step of the instance's own if answers wait for it already.
    pub fn route(&mut self, outbound: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
        let mut onward = Vec::with_capacity(outbound.len());
        // The calls this batch starts, which a later frame of it may start a call under (a
        // socket and its first calls), before `serve` holds them.
        let mut starting = Vec::new();
        for frame in outbound {
            let Ok(head) = FrameHead::of(&frame) else {
                onward.push(frame);
                continue;
            };
            if self.ours(head, &starting) {
                let (mut frame, started) = self.unparented(frame, &starting);
                starting.extend(started);
                // A frame that does not decode was not taken for ours.
                let _ = self.connection.receive(&frame);
                // What it carried lives on only in what it was decoded into.
                be_wasm_ops::scrub(&mut frame);
            } else if self.siblings.takes(&head) {
                self.siblings.route(head, frame, &mut self.ready);
            } else {
                onward.push(frame);
            }
        }
        self.claimed.clear();
        self.starting = starting;
        self.serve();
        self.starting.clear();
        if self.has_answers() {
            self.ask_step();
        }
        onward
    }

    /// What the guest's last step sent the other instances it holds something of or serves.
    pub fn take_crossing(&mut self) -> Crossing {
        self.siblings.take_crossing()
    }

    /// How the instance is asked for a step of its own, once what its calls wait on arrives:
    /// set once, before anything arrives.
    pub fn set_step(&self, step: Step) {
        let _ = self.inbox.steps.set(step);
    }

    /// Asks for that step.
    pub fn ask_step(&self) {
        self.inbox.step();
    }

    /// What its calls answered since, for the guest's next step, with what arrived taken in.
    pub fn take_answers(&mut self) -> Vec<Vec<u8>> {
        self.take_arrived();
        self.ready.extend(self.connection.take_outbound());
        self.forgotten.clear();
        self.told.clear();
        let ended = self
            .ready
            .iter()
            .filter_map(|frame| match FrameHead::of(frame) {
                Ok(FrameHead::Complete { op, .. }) => Some(op),
                _ => None,
            });
        self.told.extend(ended);
        std::mem::take(&mut self.ready)
    }

    /// Whether answers wait for the guest's next step that it waits on: not only the
    /// acknowledgements of calls it canceled.
    pub fn has_answers(&self) -> bool {
        self.ready.iter().any(|frame| {
            !matches!(
                FrameHead::of(frame),
                Ok(FrameHead::Complete { op, .. }) if self.forgotten.contains(&op)
            )
        })
    }

    /// Why its interfaces have work left (`Interface::unsettled`), or answers wait for the
    /// instance.
    pub fn unsettled(&self) -> Option<&'static str> {
        match !self.has_answers() {
            true => self
                .interfaces
                .iter()
                .find_map(|(_, interface)| interface.unsettled()),
            false => Some("answers wait for the instance's next step"),
        }
    }

    /// The resources its interfaces hold for the instance.
    pub fn holds(&self) -> usize {
        self.interfaces
            .iter()
            .map(|(_, interface)| interface.holds())
            .sum()
    }

    /// Takes in what arrived from elsewhere.
    fn take_arrived(&mut self) {
        self.siblings
            .take_arrived(&mut self.ready, &mut self.connection);
        for (_, interface) in &mut self.interfaces {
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
                        // What it hears after it ended goes nowhere.
                        SocketEvent::Message(_) if held.ended.is_some() => {}
                        SocketEvent::Message(message) => {
                            if held.heard + weight(&message) > MAX_WAITING_HEARD {
                                // Its instance does not keep up: the socket closes, and once it
                                // took what it heard, it hears why.
                                held.socket = Box::new(Refused);
                                held.ended.get_or_insert_with(|| {
                                    Err(format!(
                                        "it heard more than {MAX_WAITING_HEARD} bytes its \
                                         instance did not take"
                                    ))
                                });
                            } else {
                                held.heard += weight(&message);
                                held.messages.push_back(message);
                            }
                        }
                        SocketEvent::Ended(ended) => {
                            held.ended.get_or_insert(ended);
                        }
                    }
                    held.answer(&mut self.connection);
                }
                Arrived::Sent(op, sent) => {
                    if let Some((socket, weight, answer)) = self.sending.remove(&op) {
                        if let Some(held) = self.sockets.get_mut(&socket) {
                            held.waiting -= weight;
                        }
                        let (op, outcome) = answer(&sent);
                        self.connection.complete(op, outcome);
                    }
                }
                Arrived::Fetched(op, fetched) => {
                    if let Some((answer, _)) = self.fetching.remove(&op) {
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
                Arrived::Output(output, event) => {
                    let Some(held) = self.outputs.get_mut(&output) else {
                        continue;
                    };
                    match event {
                        OutputEvent::Opened(opened) => held.opened = Some(opened),
                        OutputEvent::Drained => held.drained = true,
                    }
                    held.answer(&mut self.connection);
                }
                Arrived::Written(op, written) => {
                    if let Some(answer) = self.writing.remove(&op) {
                        let (op, outcome) = answer(&written);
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
                Incoming::Started(started) if AudioCall::accepts(&started) => {
                    if let Some(call) = AudioCall::accept(&mut self.connection, started) {
                        self.audio(call);
                    }
                }
                Incoming::Started(started) if ServedCall::accepts(&started) => {
                    if let Some(call) = ServedCall::accept(&mut self.connection, started) {
                        self.siblings.call(call, &mut self.connection);
                    }
                }
                Incoming::Started(started) => {
                    match self
                        .interfaces
                        .iter_mut()
                        .map(|(_, interface)| interface)
                        .find(|interface| interface.accepts(&started))
                    {
                        Some(interface) => interface.call(started, &mut self.connection),
                        None => self
                            .connection
                            .complete(started.op, Outcome::Err(OpError::Unsupported)),
                    }
                }
                Incoming::Canceled { op } => {
                    if self.starting.contains(&op) {
                        self.forgotten.insert(op);
                    }
                    match self
                        .interfaces
                        .iter_mut()
                        .map(|(_, interface)| interface)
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
        for (_, interface) in &mut self.interfaces {
            interface.poll(&mut self.connection);
        }
        self.ready.extend(self.connection.take_outbound());
    }

    fn net(&mut self, call: NetCall) {
        let net = self.net.clone();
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
                    let weight = weight(&message);
                    if held.waiting + weight > MAX_WAITING_SENDS {
                        let (op, outcome) = reply.answer(&Err(format!(
                            "more than {MAX_WAITING_SENDS} bytes wait to be sent on the socket"
                        )));
                        self.connection.complete(op, outcome);
                        return;
                    }
                    held.waiting += weight;
                    self.sending.insert(
                        op,
                        (
                            this.op(),
                            weight,
                            Box::new(move |value| reply.answer(value)),
                        ),
                    );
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
                let inbox = self.inbox.clone();
                let fetching = net.fetch(
                    request,
                    Box::new(move |fetched| inbox.put(Arrived::Fetched(op, fetched))),
                );
                self.fetching
                    .insert(op, (Box::new(move |value| reply.answer(value)), fetching));
            }
        }
    }

    fn timers(&mut self, call: TimersCall) {
        let TimersCall::SleepUntil { reply, at } = call;
        let Some(timers) = self.timers.clone() else {
            reply.fail(&mut self.connection, OpError::Denied);
            return;
        };
        let op = reply.op();
        let inbox = self.inbox.clone();
        let canceled = timers.at(at, Box::new(move || inbox.put(Arrived::Slept(op))));
        self.sleeping
            .insert(op, (Box::new(move |value| reply.answer(value)), canceled));
    }

    fn audio(&mut self, call: AudioCall) {
        match call {
            AudioCall::OutputNew { resource, format } => {
                let op = resource.op();
                let held = match self.audio.clone() {
                    Some(audio) => {
                        let inbox = self.inbox.clone();
                        let output = audio.open(
                            format,
                            Box::new(move |event| inbox.put(Arrived::Output(op, event))),
                        );
                        HeldOutput::new(output, None)
                    }
                    // Held as a stream that could not open, so its calls say why.
                    None => HeldOutput::new(Box::new(Mute), Some(Err(NOT_GRANTED.to_owned()))),
                };
                self.outputs.insert(op, held);
            }
            AudioCall::OutputOpened { this, reply } => match self.outputs.get_mut(&this.op()) {
                Some(held) => {
                    held.opening = Some((reply.op(), Box::new(move |value| reply.answer(value))));
                    held.answer(&mut self.connection);
                }
                None => reply.fail(&mut self.connection, OpError::Canceled),
            },
            AudioCall::OutputDrained { this, reply } => match self.outputs.get_mut(&this.op()) {
                Some(held) => {
                    held.draining = Some((reply.op(), Box::new(move |value| reply.answer(value))));
                    held.answer(&mut self.connection);
                }
                None => reply.fail(&mut self.connection, OpError::Canceled),
            },
            AudioCall::OutputWrite {
                this,
                reply,
                samples,
            } => match self.outputs.get_mut(&this.op()) {
                Some(held) => {
                    let op = reply.op();
                    self.writing
                        .insert(op, Box::new(move |value| reply.answer(value)));
                    let inbox = self.inbox.clone();
                    held.output.write(
                        samples,
                        Box::new(move |room| inbox.put(Arrived::Written(op, room))),
                    );
                }
                None => reply.fail(&mut self.connection, OpError::Canceled),
            },
            AudioCall::OutputPause {
                this,
                reply,
                paused,
            } => match self.outputs.get_mut(&this.op()) {
                Some(held) => {
                    held.output.pause(paused);
                    let (op, outcome) = reply.answer(&());
                    self.connection.complete(op, outcome);
                }
                None => reply.fail(&mut self.connection, OpError::Canceled),
            },
            AudioCall::OutputClear { this, reply } => match self.outputs.get_mut(&this.op()) {
                Some(held) => {
                    held.output.clear();
                    let (op, outcome) = reply.answer(&());
                    self.connection.complete(op, outcome);
                }
                None => reply.fail(&mut self.connection, OpError::Canceled),
            },
            AudioCall::OutputPlayed { this, reply } => match self.outputs.get_mut(&this.op()) {
                Some(held) => {
                    let played = held.output.played();
                    let (op, outcome) = reply.answer(&played);
                    self.connection.complete(op, outcome);
                }
                None => reply.fail(&mut self.connection, OpError::Canceled),
            },
        }
    }

    fn canceled(&mut self, op: OpId) {
        if self.siblings.serves(op) {
            self.siblings.canceled(op, &mut self.connection);
            return;
        }
        if let Some(held) = self.outputs.remove(&op) {
            for waiting in [
                held.opening.map(|(op, _)| op),
                held.draining.map(|(op, _)| op),
            ]
            .into_iter()
            .flatten()
            {
                self.connection
                    .complete(waiting, Outcome::Err(OpError::Canceled));
            }
            drop(held.output);
            self.connection.complete(op, Outcome::ended());
            return;
        }
        if self.writing.remove(&op).is_some() {
            self.connection
                .complete(op, Outcome::Err(OpError::Canceled));
            return;
        }
        if let Some(held) = self.outputs.values_mut().find(|held| held.waits(op)) {
            if held
                .opening
                .as_ref()
                .is_some_and(|(waiting, _)| *waiting == op)
            {
                held.opening = None;
            } else {
                held.draining = None;
            }
            self.connection
                .complete(op, Outcome::Err(OpError::Canceled));
            return;
        }
        if let Some(held) = self.sockets.remove(&op) {
            for waiting in [held.opening.map(|(op, _)| op), held.next.map(|(op, _)| op)]
                .into_iter()
                .flatten()
            {
                self.connection
                    .complete(waiting, Outcome::Err(OpError::Canceled));
            }
            drop(held.socket);
            self.connection.complete(op, Outcome::ended());
            return;
        }
        if let Some((_, canceled)) = self.sleeping.remove(&op) {
            if let Some(timers) = &self.timers {
                timers.cancel(&canceled);
            }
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
        let Some(timers) = &self.timers else {
            return;
        };
        for (_, canceled) in self.sleeping.values() {
            timers.cancel(canceled);
        }
    }
}
