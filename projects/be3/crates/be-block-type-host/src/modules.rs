use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    convert::Infallible,
    sync::{Arc, atomic::AtomicBool},
    time::{Duration, Instant},
};

use be_block_client::{ClientError, Clock, Peer};
use be_block_store::ObjectStore;
use be_lib_failure_budget::{Failed, FailureBudget};

use be_lib_parts::WrittenPart;
use be_sdk_type_api::ByteRange;
use be_sdk_type_api::Change;
use be_sdk_type_api::ClientId;
use be_sdk_type_api::Description;
use be_sdk_type_api::Failure;
use be_sdk_type_api::Loaded;
use be_sdk_type_api::Outlets;
use be_sdk_type_api::Plain;
use be_sdk_type_api::PlainFile;
use be_sdk_type_api::SessionTag;
use be_sdk_type_api::TypeInfo;
use be_sdk_type_api::Written;
use be_sdk_type_api::host::embed::Call;
use be_sdk_type_api::ops::Backlog;
use be_sdk_type_api::ops::Connection;
use be_sdk_type_api::ops::Incoming;
use be_sdk_type_api::ops::OpError;
use be_sdk_type_api::ops::OpId;
use be_sdk_type_api::ops::Outcome;
use be_sdk_type_api::ops::Side;
use be_sdk_type_api::replicas::embed as replicas;
use be_sdk_type_api::{Reply, Ticket};
use be_wasm_guest_abi::Guest;
use be_wasm_guest_host::{Channel, InProcess, Wake, Worker};
use be_wasm_schema::Decode;
use tokio::sync::Notify;
use uuid::Uuid;

#[derive(Clone, Debug)]
pub struct Kind {
    pub content_type: Uuid,
    pub frozen: bool,
    pub plain: Plain,
    /// Loads only its first part (`be_block_content::Loads::FirstPart`): `Kind::load`.
    pub first_part: bool,
    pub merges_parts: bool,
    /// Keeps a signed log beside its content (`type-info.log`): an export carries it.
    pub log: bool,
    /// Its content may be a secret (`type-info.secrets`).
    pub secrets: bool,
    pub blank: Vec<u8>,
    pub described: Description,
    /// The owner-only settings kind the type counts what is unread from (`type-info.reads`).
    pub reads: Option<Uuid>,
}

impl Kind {
    /// A commit's stored form as the type loads it, to hand a stateless request: only its
    /// first part for a type that loads only that, which reads the rest with `read-part`.
    pub async fn load<S: ObjectStore>(
        &self,
        peer: &Peer<S>,
        manifest: &be_lib_parts::Manifest,
    ) -> Result<Loaded, ClientError> {
        Ok(Loaded::of(match self.first_part {
            true => peer.load_first_part(manifest).await?,
            false => peer.load_manifest(manifest).await?,
        }))
    }
}

static REGISTRY: std::sync::Mutex<BTreeMap<Uuid, Kind>> = std::sync::Mutex::new(BTreeMap::new());

pub fn kind_of(content_type: Uuid) -> Option<Kind> {
    REGISTRY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&content_type)
        .cloned()
}

static DECLARED: std::sync::Mutex<BTreeSet<Uuid>> = std::sync::Mutex::new(BTreeSet::new());

/// Moves on each time `REGISTRY` or `DECLARED` changes (`known`).
static KNOWN_REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many times what is known changed: `known` answers something new only once this moved.
pub fn known_revision() -> u64 {
    KNOWN_REVISION.load(std::sync::atomic::Ordering::Acquire)
}

/// Every content type known here: each declared one, with its kind once a module described it.
pub fn known() -> Vec<(Uuid, Option<Kind>)> {
    let registry = REGISTRY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let declared = DECLARED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let mut known: BTreeMap<Uuid, Option<Kind>> = declared
        .into_iter()
        .map(|content_type| (content_type, None))
        .collect();
    known.extend(
        registry
            .into_iter()
            .map(|(content_type, kind)| (content_type, Some(kind))),
    );
    known.into_iter().collect()
}

fn known_changed() {
    KNOWN_REVISION.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
}

pub fn is_known(content_type: Uuid) -> bool {
    DECLARED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .contains(&content_type)
        || REGISTRY
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains_key(&content_type)
}

pub fn register(kind: Kind) {
    REGISTRY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(kind.content_type, kind);
    known_changed();
}

pub type Boxed = Box<dyn Channel<Presented = Infallible>>;

pub type Started = Result<Boxed, String>;

pub type Start = Box<dyn Fn(Wake, Arc<AtomicBool>) -> Started>;

pub struct Source {
    pub name: String,
    pub declared: Option<Vec<Uuid>>,
    pub start: Start,
}

impl Source {
    pub fn declaring(mut self, types: Vec<Uuid>) -> Self {
        self.declared = Some(types);
        self
    }
}

/// Fresh randomness for a type module started in a host of its own, which it draws all its
/// randomness from (projects/be3/guides/app_libraries.md, Pure guests): its uuids and std's hash keys.
fn seed() -> [u8; 32] {
    let mut seed = [0; 32];
    seed[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    seed[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    seed
}

pub fn in_process<G: Guest + 'static>(name: impl Into<String>) -> Source {
    let name = name.into();
    Source {
        name: name.clone(),
        declared: None,
        start: Box::new(move |wake, waiting| {
            Ok(Box::new(InProcess::<G>::start(wake, waiting)) as Boxed)
        }),
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn wasm(
    name: impl Into<String>,
    load: impl Fn(&be_wasm_host::Host) -> Result<be_wasm_host::App, String> + Clone + Send + 'static,
) -> Source {
    let name = name.into();
    Source {
        name: name.clone(),
        declared: None,
        start: Box::new(move |wake, waiting| {
            let load = load.clone();
            let host = be_wasm_host::Host::pure()?.with_seed(seed());
            let channel = host.spawn(name.clone(), move |host| load(host), wake, waiting)?;
            Ok(Box::new(channel) as Boxed)
        }),
    }
}

#[cfg(be_guest)]
mod sandboxed;
#[cfg(be_guest)]
pub use sandboxed::sandboxed;

struct Module {
    source: Source,
    worker: Option<Worker<Boxed>>,
    connection: Connection,
    clock: Outlets<()>,
    ticked: Option<u64>,
    sleeping: Option<(u64, Reply<()>)>,
    /// When the module's soonest timer that keeps a block in step comes due (`in-step-at`).
    in_step: Option<u64>,
    started: Option<Ticket<Vec<TypeInfo>>>,
    launched: bool,
    hello: bool,
    failure: Option<String>,
    generation: u64,
    failures: FailureBudget,
}

impl Module {
    /// Brings the module to `now`: yields the clock if it moved, and ends a sleep until a
    /// moment it has reached, whether or not the clock moved since, as under a held clock it may
    /// never move again. A module runs its timers as the clock reaches it (`tick`), not as its
    /// sleep ends, so a due sleep ends with the clock yielded again, moved or not.
    fn advance(&mut self, now: u64) {
        let due = self.sleeping.as_ref().is_some_and(|(at, _)| *at <= now);
        if due || self.ticked.is_none_or(|ticked| ticked < now) {
            self.ticked = Some(self.ticked.map_or(now, |ticked| ticked.max(now)));
            let _ = self.clock.send(&mut self.connection, &now, |_| true);
        }
        if due && let Some((_, reply)) = self.sleeping.take() {
            reply.send(&mut self.connection, &());
        }
    }
}

#[derive(Debug)]
pub enum Heard {
    Hello(Vec<TypeInfo>),
    Call {
        op: OpId,
        parent: Option<OpId>,
        call: Call,
    },
    Completed {
        op: OpId,
        outcome: Outcome,
    },
    Canceled {
        op: OpId,
    },
}

/// How the modules stand (`Modules::stands`).
pub struct Stands {
    settled: bool,
    held_due: Option<Instant>,
    wake_at: Option<Duration>,
}

impl Stands {
    /// Whether they stand otherwise than they did `before`, or are to be looked at sooner.
    pub fn sooner_or_other(&self, before: &Self) -> bool {
        self.settled != before.settled
            || self.held_due != before.held_due
            || self
                .wake_at
                .is_some_and(|at| before.wake_at.is_none_or(|before| at < before))
    }
}

pub struct Modules {
    modules: Vec<Module>,
    notify: Arc<Notify>,
    backlog: VecDeque<(usize, Heard)>,
    restarted: Vec<usize>,
    /// Why each module that stopped for good stopped, for the host to tell the person.
    stopped: Vec<String>,
    routes: HashMap<Uuid, usize>,
    /// The types a module described, each with the tag of its blocks' sessions.
    described: HashMap<Uuid, SessionTag>,
    clock: Clock,
    held: Option<Instant>,
    /// Told whenever a module's hello registers kinds, on whichever path it started on (asked
    /// for, launched eagerly, restarted): blocks of a type the host can now read may stop being
    /// stale.
    kinds_changed: fn(),
}

/// A module that stops this many times within the window is not started again: it is started
/// again after each of the eight before.
pub(crate) const FAILURES_BEFORE_STOPPING: usize = 9;
const RESTART_WINDOW: Duration = Duration::from_secs(60);

pub(crate) const CLAIMED_BYTES: usize = 64 * 1024;

fn unknown(content_type: Uuid) -> String {
    format!("no type module has the block type {content_type}")
}

fn failed(content_type: Uuid, failure: Failure) -> String {
    match failure {
        Failure::UnknownType => unknown(content_type),
        Failure::Malformed(error) => error,
    }
}

/// What a module refused a stateless request's `read-part` of a part outside it is told.
pub const OUTSIDE_REQUEST: &str = "a stateless request reads only the parts of what it was handed";

/// The parts a stateless request may read with `read-part`: those of the `loaded` content it
/// was handed, or for one handed a block's journal (`replay`), those sealed under that block's
/// keys, so a module reads nothing of a block, or of another, that it was not asked about. Any
/// stateless request that hands a module content loaded by parts, or a journal, asks with one
/// (`Modules::ask_reading`, `Replicas::ask_reading`), which also keeps what was served: the
/// parts read, and the first read that failed.
#[derive(Debug, Default)]
pub struct Scope {
    allowed: HashSet<be_lib_parts::PartRef>,
    /// The block whose parts it may read besides `allowed`.
    block: Option<Uuid>,
    read: Vec<be_lib_parts::PartRef>,
    failed: Option<ClientError>,
}

impl Scope {
    pub fn of<'a>(handed: impl IntoIterator<Item = &'a Loaded>) -> Self {
        Self {
            allowed: handed
                .into_iter()
                .flat_map(|loaded| &loaded.parts)
                .map(|part| part.part.into())
                .collect(),
            ..Self::default()
        }
    }

    /// `part` too, one of the block's its journal names.
    pub fn allow(&mut self, part: be_lib_parts::PartRef) {
        self.allowed.insert(part);
    }

    /// The parts sealed under `block`'s keys: those its journal names.
    pub fn of_block(block: Uuid) -> Self {
        Self {
            block: Some(block),
            ..Self::default()
        }
    }

    pub fn allows(&self, part: be_lib_parts::PartRef) -> bool {
        self.allowed.contains(&part)
    }

    /// Checks a read `take` left to check (`Under::Check`): it is read, and kept as read, only
    /// when the part is sealed under the scope's block's keys; otherwise `Checked::Outside`,
    /// to refuse (`PartRead::refuse`).
    pub async fn check<S: ObjectStore>(
        &mut self,
        peer: &Peer<S>,
        Unchecked(read): Unchecked,
    ) -> Checked {
        let reaches = match self.block {
            Some(block) => peer.is_part_of(read.part, block).await,
            None => Ok(false),
        };
        match reaches {
            Ok(true) => {
                self.read.push(read.part);
                let result = read.read(peer).await;
                Checked::Read(read, result)
            }
            Ok(false) => Checked::Outside(read),
            Err(error) => Checked::Read(read, Err(error)),
        }
    }

    /// The handed parts whose hash is one of `hashes`.
    pub fn with_hashes(&self, hashes: &[[u8; 32]]) -> Vec<be_lib_parts::PartRef> {
        self.allowed
            .iter()
            .copied()
            .filter(|part| hashes.contains(part.hash().as_bytes()))
            .collect()
    }

    /// Whether every part `written` reuses is one of these, so an answer cannot have this
    /// block's commit take a part of another.
    pub fn admits(&self, written: &Written) -> bool {
        written.parts.iter().all(|part| match part {
            WrittenPart::Reused(part) => self.allows((*part).into()),
            WrittenPart::Bytes(_) | WrittenPart::Node(_) => true,
        })
    }

    /// The parts the module read under the request, in the order it asked.
    pub fn read(&self) -> &[be_lib_parts::PartRef] {
        &self.read
    }

    /// The first read that failed (offline, a key this device lacks): the request's answer
    /// then says nothing about the content.
    pub fn take_failure(&mut self) -> Option<ClientError> {
        self.failed.take()
    }

    /// A call the module made under the request: a read of one of its parts to serve, or
    /// nothing once it is answered here (a read outside it is refused, and so is any other
    /// call). An `error` comes back for the host to report.
    pub fn take(&mut self, connection: &mut Connection, op: OpId, call: Call) -> Under {
        match call {
            Call::ReadPart { reply, part, range } => match (self.allows(part), self.block) {
                (true, _) => {
                    self.read.push(part);
                    Under::Read(PartRead { reply, part, range })
                }
                // Granted only once `Scope::check` finds it sealed under the block's keys.
                (false, Some(_)) => Under::Check(Unchecked(PartRead { reply, part, range })),
                (false, None) => {
                    reply.send(connection, &Err(OUTSIDE_REQUEST.to_owned()));
                    Under::Answered
                }
            },
            Call::Error { message, .. } => {
                connection.complete(op, Outcome::Err(OpError::Canceled));
                Under::Error(message)
            }
            _ => {
                connection.complete(op, Outcome::Err(OpError::Canceled));
                Under::Answered
            }
        }
    }

    /// Answers a read this scope allowed, keeping its failure.
    pub fn answer(
        &mut self,
        connection: &mut Connection,
        read: PartRead,
        result: Result<Vec<u8>, ClientError>,
    ) {
        let sent = result.as_ref().map_err(ToString::to_string).cloned();
        read.reply.send(connection, &sent);
        if let Err(error) = result {
            self.failed.get_or_insert(error);
        }
    }
}

pub enum Under {
    /// A read of a part the scope was handed, to serve.
    Read(PartRead),
    /// A read of another part, which only `Scope::check` may serve.
    Check(Unchecked),
    Error(String),
    Answered,
}

/// A `read-part` of a part a scope was not handed: it has no `read`, so nothing serves it
/// but `Scope::check`, or refuses it (`Unchecked::refuse`).
pub struct Unchecked(PartRead);

impl Unchecked {
    /// Answers that the part is outside the request.
    pub fn refuse(self, connection: &mut Connection) {
        self.0.refuse(connection);
    }
}

/// What `Scope::check` found of a read: read (or failing to be), or outside the scope.
pub enum Checked {
    Read(PartRead, Result<Vec<u8>, ClientError>),
    Outside(PartRead),
}

/// A `read-part` a scope allows, for the host to read and answer (`Scope::answer`).
pub struct PartRead {
    reply: Reply<Result<Vec<u8>, String>>,
    pub part: be_lib_parts::PartRef,
    pub range: ByteRange,
}

impl PartRead {
    pub async fn read<S: ObjectStore>(&self, peer: &Peer<S>) -> Result<Vec<u8>, ClientError> {
        peer.read_part(self.part, self.range.offset, self.range.length)
            .await
    }

    /// Answers that the part is outside the request.
    pub fn refuse(self, connection: &mut Connection) {
        self.reply
            .send(connection, &Err(OUTSIDE_REQUEST.to_owned()));
    }
}

pub struct Claim {
    name: String,
    first: Vec<u8>,
    directory: bool,
    fallback: bool,
}

impl Claim {
    pub fn call(self, connection: &mut Connection) -> Ticket<Option<Uuid>> {
        replicas::claims(
            connection,
            self.name,
            self.first,
            self.directory,
            self.fallback,
        )
    }
}

impl Modules {
    /// Modules whose registered kinds no host hears of (a tool, a test).
    pub fn new(sources: Vec<Source>, clock: Clock) -> Self {
        Self::with_kinds_changed(sources, clock, || {})
    }

    /// Modules that tell `kinds_changed` of each kind they register, set before any of them
    /// launches.
    pub fn with_kinds_changed(sources: Vec<Source>, clock: Clock, kinds_changed: fn()) -> Self {
        let mut modules = Self {
            modules: sources
                .into_iter()
                .map(|source| Module {
                    source,
                    worker: None,
                    connection: Connection::new(Side::Host),
                    clock: Outlets::default(),
                    ticked: None,
                    sleeping: None,
                    in_step: None,
                    started: None,
                    launched: false,
                    hello: false,
                    failure: None,
                    generation: 0,
                    failures: FailureBudget::new(FAILURES_BEFORE_STOPPING, RESTART_WINDOW),
                })
                .collect(),
            notify: Arc::new(Notify::new()),
            backlog: VecDeque::new(),
            restarted: Vec::new(),
            stopped: Vec::new(),
            routes: HashMap::new(),
            described: HashMap::new(),
            clock,
            held: None,
            kinds_changed,
        };
        for module in 0..modules.modules.len() {
            match modules.modules[module].source.declared.clone() {
                Some(declared) => {
                    for content_type in declared {
                        modules.routes.entry(content_type).or_insert(module);
                        DECLARED
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .insert(content_type);
                        known_changed();
                    }
                }
                None => modules.launch(module),
            }
        }
        modules
    }

    pub fn launch_all(&mut self) {
        for module in 0..self.modules.len() {
            self.wake(module);
        }
    }

    fn wake(&mut self, module: usize) {
        if !self.modules[module].launched {
            self.launch(module);
        }
    }

    pub async fn load(&mut self, module: usize) {
        self.wake(module);
        self.until(|modules| {
            let held = &modules.modules[module];
            held.hello || held.worker.is_none()
        })
        .await;
    }

    fn launch(&mut self, module: usize) {
        let notify = Arc::clone(&self.notify);
        let wake: Wake = Arc::new(move || notify.notify_one());
        let waiting = Arc::new(AtomicBool::new(false));
        let held = &mut self.modules[module];
        held.launched = true;
        held.generation += 1;
        held.hello = false;
        held.ticked = None;
        held.clock = Outlets::default();
        held.sleeping = None;
        held.in_step = None;
        held.connection = Connection::new(Side::Host);
        match (held.source.start)(wake, Arc::clone(&waiting)) {
            Ok(channel) => {
                held.failure = None;
                held.worker = Some(Worker::new(channel, waiting));
                held.started = Some(replicas::start(&mut held.connection));
                self.flush(module);
            }
            Err(error) => {
                eprintln!(
                    "the type module {} did not start: {error}",
                    held.source.name
                );
                held.failure = Some(error);
                held.worker = None;
            }
        }
    }

    fn fail(&mut self, module: usize, failure: String) {
        let held = &mut self.modules[module];
        eprintln!("the type module {} stopped: {failure}", held.source.name);
        held.worker = None;
        held.failure = Some(failure);
    }

    fn flush(&mut self, module: usize) {
        let held = &mut self.modules[module];
        let frames = held.connection.take_outbound();
        let Some(worker) = held.worker.as_mut() else {
            return;
        };
        if frames.is_empty() {
            return;
        }
        if let Some(failure) = worker.queue(frames) {
            self.fail(module, failure);
            self.restart(module);
        }
    }

    pub fn module_of(&self, content_type: Uuid) -> Option<usize> {
        self.routes.get(&content_type).copied()
    }

    /// What `content_type` is, as its module declares it, starting the module first.
    pub async fn kind(&mut self, content_type: Uuid) -> Option<Kind> {
        if let Some(module) = self.module_of(content_type) {
            self.load(module).await;
        }
        kind_of(content_type)
    }

    pub fn settled(&self) -> bool {
        self.unsettled().is_empty()
    }

    /// Why the modules are not settled, one reason each: empty once they are.
    pub fn unsettled(&self) -> Vec<String> {
        let mut reasons: Vec<String> = self
            .modules
            .iter()
            .filter_map(|module| {
                let why = module.worker.as_ref()?.unsettled()?;
                Some(format!("{}: {why}", module.source.name))
            })
            .collect();
        if !self.backlog.is_empty() {
            reasons.push("what the modules said meanwhile waits to be taken".to_owned());
        }
        reasons
    }

    /// Whether a wait on one module (`until`, `ask_all`, `ask_reading`) kept what the modules
    /// said meanwhile for later (`backlog`), or restarted one: the wake that told of it went to
    /// that wait, so whoever pumps the modules must take it without waiting for another
    /// (`Replicas::woken`), or it sits there, unsettled, until a module next speaks.
    pub fn kept(&self) -> bool {
        !self.backlog.is_empty() || !self.restarted.is_empty() || !self.stopped.is_empty()
    }

    /// Takes in what the modules sent, keeping for later what of it is the host's to act on
    /// (`kept`).
    pub fn keep_heard(&mut self) {
        self.backlog = self.collect().into();
    }

    /// How the modules stand, for whoever waits for that to change.
    pub fn stands(&mut self) -> Stands {
        Stands {
            settled: self.settled(),
            held_due: self.held_due(),
            wake_at: self.wake_at(),
        }
    }

    /// The tag of the sessions of blocks of `content_type`, once its module described it.
    pub fn tag(&self, content_type: Uuid) -> Option<SessionTag> {
        self.described.get(&content_type).copied()
    }

    /// Takes the formats of every type described for those `named`, as a later build's may be.
    #[cfg(test)]
    pub(crate) fn take_formats_for(&mut self, named: &str) {
        for tag in self.described.values_mut() {
            *tag = SessionTag(*be_lib_parts::Hash::of(named.as_bytes()).as_bytes());
        }
    }

    /// The module's source's name: its app's id, which what the module writes in a block's
    /// signed log is signed as (`be_block_client::Said::hash`).
    pub fn name(&self, module: usize) -> &str {
        &self.modules[module].source.name
    }

    pub fn generation(&self, module: usize) -> u64 {
        self.modules[module].generation
    }

    /// Resolves once a module has something for the host. Under a pacer (a test's rounds,
    /// `be_wasm_guest_host::thread::paced`), the host steps between rounds: waiting runs one, and
    /// resolves at once unless nothing ran and nothing is left to run.
    pub fn notified(&self) -> impl Future<Output = ()> + 'static {
        let notify = Arc::clone(&self.notify);
        #[cfg(not(target_arch = "wasm32"))]
        let pacer = be_wasm_guest_host::thread::pacer();
        async move {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(pacer) = pacer
                && pacer.step_round().unwrap_or_else(|why| panic!("{why}"))
            {
                return;
            }
            notify.notified().await
        }
    }

    pub async fn ready(&mut self) {
        self.until(|modules| {
            modules
                .modules
                .iter()
                .all(|module| module.hello || module.worker.is_none())
        })
        .await;
    }

    async fn until(&mut self, done: impl Fn(&Self) -> bool) {
        let mut kept = Vec::new();
        loop {
            let collected = self.collect();
            let heard = !collected.is_empty();
            for (module, heard) in collected {
                if let Heard::Hello(types) = heard {
                    self.hello(module, types).await;
                } else {
                    kept.push((module, heard));
                }
            }
            if done(self) {
                kept.extend(self.backlog.drain(..));
                self.backlog = kept.into();
                return;
            }
            if !heard {
                self.notified().await;
            }
        }
    }

    pub async fn hello(&mut self, module: usize, types: Vec<TypeInfo>) {
        self.modules[module].hello = true;
        let types: Vec<TypeInfo> = types
            .into_iter()
            .filter(|info| self.provides(module, info.content_type))
            .filter(|info| {
                self.routes
                    .get(&info.content_type)
                    .is_none_or(|routed| *routed == module)
            })
            .filter(|info| !self.described.contains_key(&info.content_type))
            .collect();
        let registered = !types.is_empty();
        for info in types {
            self.routes.insert(info.content_type, module);
            self.described.insert(info.content_type, info.tag);
            register(Kind {
                content_type: info.content_type,
                frozen: info.frozen,
                plain: info.plain,
                first_part: info.first_part,
                merges_parts: info.merges_parts,
                log: info.log,
                secrets: info.secrets,
                blank: info.blank,
                described: info.blank_description,
                reads: info.reads,
            });
        }
        if registered {
            (self.kinds_changed)();
        }
    }

    fn provides(&self, module: usize, content_type: Uuid) -> bool {
        let declares = |held: &Module| {
            held.source
                .declared
                .as_ref()
                .map(|declared| declared.contains(&content_type))
        };
        match declares(&self.modules[module]) {
            Some(declared) => declared,
            None => !self
                .modules
                .iter()
                .enumerate()
                .any(|(other, held)| other != module && declares(held) == Some(true)),
        }
    }

    pub fn call<R>(&mut self, module: usize, call: impl FnOnce(&mut Connection) -> R) -> Option<R> {
        self.wake(module);
        self.modules[module].worker.as_ref()?;
        let now = self.now();
        self.modules[module].advance(now);
        let result = call(&mut self.modules[module].connection);
        self.flush(module);
        Some(result)
    }

    pub fn millis_at(&self, at: Instant) -> u64 {
        self.clock.at(at).as_millis() as u64
    }

    pub fn tick_at(&mut self, module: usize, at: Instant) {
        if self.modules[module].worker.is_none() {
            return;
        }
        let now = self.millis_at(at);
        self.modules[module].advance(now);
        self.flush(module);
    }

    /// Starts the module of `content_type` again, as a stopped one is: its replicas reopen on
    /// the host's next `pump`.
    #[cfg(test)]
    pub(crate) fn restart_type(&mut self, content_type: Uuid) {
        if let Some(module) = self.module_of(content_type) {
            self.modules[module].worker = None;
            self.restart(module);
        }
    }

    fn restart(&mut self, module: usize) {
        self.backlog.retain(|(from, _)| *from != module);
        let now = Duration::from_millis(self.now());
        let held = &mut self.modules[module];
        if held.failures.fail(now) == Failed::Stop {
            let stopped = format!(
                "The type module {} stopped {FAILURES_BEFORE_STOPPING} times in a minute and is not started again, so blocks of its types cannot be opened until be-host restarts.",
                held.source.name
            );
            eprintln!("{stopped}");
            self.stopped.push(stopped);
            return;
        }
        self.launch(module);
        if self.modules[module].worker.is_some() {
            self.restarted.push(module);
        }
    }

    pub fn take_restarted(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.restarted)
    }

    /// Whether `module` stopped for good, or never started.
    pub fn has_stopped(&self, module: usize) -> bool {
        self.modules[module].launched && self.modules[module].worker.is_none()
    }

    /// Why each module that stopped for good since this was last asked stopped.
    pub fn take_stopped(&mut self) -> Vec<String> {
        std::mem::take(&mut self.stopped)
    }

    pub fn hold_clock(&mut self, at: Option<Instant>) {
        self.held = at;
    }

    pub fn now(&self) -> u64 {
        self.held
            .map_or_else(|| self.clock.now(), |at| self.clock.at(at))
            .as_millis() as u64
    }

    pub fn clock(&self) -> &Clock {
        &self.clock
    }

    /// While the clock is held, the instant on the holder's clock at which the soonest module
    /// timer that keeps a block in step comes due (`in-step-at`: a seal after a quiet spell, a
    /// retry's backoff): held, it never comes unless the holder moves its clock there.
    pub fn held_due(&self) -> Option<Instant> {
        let held = self.held?;
        // The modules' times are this clock's (`now`), so the held instant reads on it too.
        let now = self.clock.at(held);
        self.modules
            .iter()
            .filter_map(|module| module.in_step)
            .map(Duration::from_millis)
            .min()
            .map(|due| held + due.saturating_sub(now))
    }

    pub fn wake_at(&mut self) -> Option<Duration> {
        let now = self.clock.now();
        let mut soonest: Option<Duration> = None;
        let mut hung = Vec::new();
        for (index, module) in self.modules.iter_mut().enumerate() {
            if let Some((wake, _)) = &module.sleeping {
                let due = Duration::from_millis(*wake);
                soonest = Some(soonest.map_or(due, |held| held.min(due)));
            }
            if let Some(worker) = module.worker.as_mut() {
                match worker.hung(now) {
                    Ok(Some(left)) => {
                        soonest = Some(soonest.map_or(now + left, |held| held.min(now + left)));
                    }
                    Ok(None) => {}
                    Err(failure) => hung.push((index, failure)),
                }
            }
        }
        for (module, failure) in hung {
            self.fail(module, failure);
            self.restart(module);
            soonest = Some(now);
        }
        soonest
    }

    pub fn tick_due(&mut self) {
        let now = self.now();
        for module in 0..self.modules.len() {
            if self.modules[module]
                .sleeping
                .as_ref()
                .is_some_and(|(at, _)| *at <= now)
            {
                self.call(module, |_| ());
            }
        }
    }

    /// What the modules said since, after what was kept of it.
    fn collect(&mut self) -> Vec<(usize, Heard)> {
        let clock_now = self.now();
        let mut heard: Vec<(usize, Heard)> = self.backlog.drain(..).collect();
        for module in 0..self.modules.len() {
            let Some(worker) = self.modules[module].worker.as_mut() else {
                continue;
            };
            let failure = worker.poll();
            let received = worker.take_received();
            let held = &mut self.modules[module];
            for frame in received {
                if let Err(error) = held.connection.receive(&frame) {
                    eprintln!(
                        "the type module {} sent a frame that did not decode: {error}",
                        held.source.name
                    );
                }
            }
            while let Some(event) = held.connection.next_event() {
                match event {
                    Incoming::Started(started) => {
                        let (op, parent) = (started.op, started.parent);
                        match Call::accept(&mut held.connection, started) {
                            Some(Call::Clock { stream }) => {
                                let now = clock_now;
                                held.ticked = Some(now);
                                held.clock = Outlets::default();
                                held.clock.insert(stream, (), Backlog::Latest);
                                let _ = held.clock.send(&mut held.connection, &now, |_| true);
                            }
                            Some(Call::SleepUntil { reply, at }) => {
                                if let Some((_, before)) = held.sleeping.replace((at, reply)) {
                                    before.fail(&mut held.connection, OpError::Canceled);
                                }
                            }
                            Some(Call::InStepAt { at, .. }) => {
                                held.in_step = at;
                            }
                            Some(call) => heard.push((module, Heard::Call { op, parent, call })),
                            None => {}
                        }
                    }
                    Incoming::Completed { op, outcome } => {
                        match held.started.filter(|started| started.op() == op) {
                            Some(started) => {
                                held.started = None;
                                let types = started.decode(outcome).unwrap_or_default();
                                heard.push((module, Heard::Hello(types)));
                            }
                            None => heard.push((module, Heard::Completed { op, outcome })),
                        }
                    }
                    Incoming::Canceled { op } => {
                        if held
                            .sleeping
                            .as_ref()
                            .is_some_and(|(_, reply)| reply.op() == op)
                            && let Some((_, reply)) = held.sleeping.take()
                        {
                            reply.fail(&mut held.connection, OpError::Canceled);
                        } else if held
                            .clock
                            .end(&mut held.connection, op, Some(OpError::Canceled))
                            .is_none()
                        {
                            heard.push((module, Heard::Canceled { op }));
                        }
                    }
                    Incoming::Credited { op } => {
                        held.clock.credited(&mut held.connection, op);
                    }
                    Incoming::Yielded { .. } => {}
                }
            }
            self.flush(module);
            if let Some(failure) = failure {
                self.fail(module, failure);
                self.restart(module);
            }
        }
        heard
    }

    pub fn take(&mut self) -> Vec<(usize, Heard)> {
        self.collect()
    }

    pub async fn ask_all<T: for<'any> Decode<'any>>(
        &mut self,
        module: usize,
        calls: Vec<impl FnOnce(&mut Connection) -> be_sdk_type_api::Ticket<T>>,
    ) -> Vec<Result<T, OpError>> {
        let generation = self.modules[module].generation;
        let tickets: Vec<be_sdk_type_api::Ticket<T>> = match self.call(module, |connection| {
            calls
                .into_iter()
                .map(|call| call(connection))
                .collect::<Vec<_>>()
        }) {
            Some(tickets) => tickets,
            None => return Vec::new(),
        };
        let mut answers: HashMap<OpId, Outcome> = HashMap::new();
        while answers.len() < tickets.len() {
            let held = &self.modules[module];
            if held.worker.is_none() || held.generation != generation {
                break;
            }
            let mut answered = false;
            for (from, heard) in self.collect() {
                match heard {
                    Heard::Completed { op, outcome }
                        if from == module && tickets.iter().any(|ticket| ticket.op() == op) =>
                    {
                        answers.insert(op, outcome);
                        answered = true;
                    }
                    heard => self.backlog.push_back((from, heard)),
                }
            }
            if !answered && answers.len() < tickets.len() {
                self.notified().await;
            }
        }
        tickets
            .into_iter()
            .map(|ticket| match answers.remove(&ticket.op()) {
                Some(outcome) => ticket.decode(outcome),
                None => Err(OpError::Canceled),
            })
            .collect()
    }

    pub async fn ask<T: for<'any> Decode<'any>>(
        &mut self,
        module: usize,
        call: impl FnOnce(&mut Connection) -> be_sdk_type_api::Ticket<T>,
    ) -> Result<T, OpError> {
        self.ask_all(module, vec![call])
            .await
            .pop()
            .unwrap_or(Err(OpError::Canceled))
    }

    /// `ask`, serving the `read-part`s the module makes under the request from `peer`, of the
    /// parts `scope` allows; `scope` then holds what was read and the first read that failed.
    pub async fn ask_reading<S: ObjectStore, T: for<'any> Decode<'any>>(
        &mut self,
        module: usize,
        peer: &Peer<S>,
        scope: &mut Scope,
        call: impl FnOnce(&mut Connection) -> be_sdk_type_api::Ticket<T>,
    ) -> Result<T, OpError> {
        let generation = self.modules[module].generation;
        let Some(ticket) = self.call(module, call) else {
            return Err(OpError::Canceled);
        };
        // The calls made under the request, and under those (a resource's methods have the
        // resource as their parent): `scope.take` refuses a resource's constructor, so its
        // methods are refused here too, or the module would wait on them.
        let mut under = HashSet::new();
        loop {
            let held = &self.modules[module];
            if held.worker.is_none() || held.generation != generation {
                return Err(OpError::Canceled);
            }
            let mut answer = None;
            let mut reads = Vec::new();
            for (from, heard) in self.collect() {
                match heard {
                    Heard::Completed { op, outcome } if from == module && op == ticket.op() => {
                        answer = Some(outcome);
                    }
                    Heard::Call {
                        op,
                        parent: Some(parent),
                        call,
                    } if from == module && parent == ticket.op() => {
                        under.insert(op);
                        let held = &mut self.modules[module];
                        match scope.take(&mut held.connection, op, call) {
                            Under::Read(read) => reads.push(Ok(read)),
                            Under::Check(read) => reads.push(Err(read)),
                            Under::Error(message) => {
                                eprintln!("the type module {}: {message}", held.source.name);
                            }
                            Under::Answered => {}
                        }
                        self.flush(module);
                    }
                    Heard::Call {
                        op,
                        parent: Some(parent),
                        ..
                    } if from == module && under.contains(&parent) => {
                        under.insert(op);
                        self.modules[module]
                            .connection
                            .complete(op, Outcome::Err(OpError::Canceled));
                        self.flush(module);
                    }
                    Heard::Canceled { op } if from == module && under.contains(&op) => {}
                    heard => self.backlog.push_back((from, heard)),
                }
            }
            if let Some(outcome) = answer {
                return ticket.decode(outcome);
            }
            let served = !reads.is_empty();
            for read in reads {
                let (read, result) = match read {
                    Ok(read) => {
                        let result = read.read(peer).await;
                        (read, result)
                    }
                    Err(unchecked) => match scope.check(peer, unchecked).await {
                        Checked::Read(read, result) => (read, result),
                        Checked::Outside(read) => {
                            self.call(module, |connection| read.refuse(connection));
                            continue;
                        }
                    },
                };
                self.call(module, |connection| scope.answer(connection, read, result));
            }
            if !served {
                self.notified().await;
            }
        }
    }

    async fn ask_type<T: for<'any> Decode<'any>>(
        &mut self,
        content_type: Uuid,
        call: impl FnOnce(&mut Connection) -> Ticket<Result<T, Failure>>,
    ) -> Result<T, String> {
        let Some(module) = self.module_of(content_type) else {
            return Err(unknown(content_type));
        };
        match self.ask(module, call).await {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(failure)) => Err(failed(content_type, failure)),
            Err(error) => Err(format!("the type module answered: {error}")),
        }
    }

    /// A block's content as a reader outside its session sees it: its head with the journal
    /// replayed on top by the type, when this build wrote the journal on that head; otherwise
    /// the head alone. The type reads the parts the journal names from `peer`. Fails where the
    /// journal does not open, rather than answer content that lacks what it holds.
    pub async fn readable<S: ObjectStore>(
        &mut self,
        peer: &Peer<S>,
        read: be_block_client::BlockRead,
    ) -> Result<Option<Vec<u8>>, ClientError> {
        let be_block_client::BlockRead {
            summary,
            stored,
            journal,
        } = read;
        let bytes = stored.map(|stored| stored.bytes);
        let Some(journal) = journal?
            .filter(|journal| journal.base.commit == summary.head && !journal.entries.is_empty())
        else {
            return Ok(bytes);
        };
        let content_type = summary.content_type;
        let Some(module) = self.module_of(content_type) else {
            return Ok(bytes);
        };
        self.load(module).await;
        if self
            .tag(content_type)
            .is_none_or(|tag| *journal.tag.as_bytes() != tag.0)
        {
            return Ok(bytes);
        }
        let head = bytes.clone().map(|bytes| Loaded {
            bytes,
            parts: Vec::new(),
        });
        let (held, organization) = (journal.base.sequence, peer.organization());
        let mut scope = Scope::of_block(summary.id);
        let answer = self
            .ask_reading(module, peer, &mut scope, |connection| {
                let commits = Vec::new();
                replicas::replay(
                    connection,
                    content_type,
                    head,
                    journal,
                    held,
                    commits,
                    organization,
                )
            })
            .await;
        Ok(match (answer, scope.take_failure()) {
            // Bytes leave out a part an entry names by its ref alone.
            (Ok(Ok(replayed)), None)
                if !replayed
                    .parts
                    .iter()
                    .any(|part| matches!(part, WrittenPart::Reused(_))) =>
            {
                Some(replayed.bytes)
            }
            _ => bytes,
        })
    }

    pub async fn merge3(
        &mut self,
        content_type: Uuid,
        base: Option<Vec<u8>>,
        ours: Option<Vec<u8>>,
        theirs: Option<Vec<u8>>,
    ) -> Result<(Vec<u8>, bool), String> {
        self.ask_type(content_type, |connection| {
            replicas::merge3(connection, content_type, base, ours, theirs)
        })
        .await
        .map(|merged| (merged.bytes, merged.conflicts > 0))
    }

    /// `merge3` for a type that merges by parts (`Kind::merges_parts`): the module reads the
    /// parts it needs from `peer`, only of these sides, and its answer may reuse only theirs.
    pub async fn merge_parts<S: ObjectStore>(
        &mut self,
        peer: &Peer<S>,
        content_type: Uuid,
        [base, ours, theirs]: [Option<Loaded>; 3],
        organization: Uuid,
    ) -> Result<(Written, bool), String> {
        let Some(module) = self.module_of(content_type) else {
            return Err(unknown(content_type));
        };
        let mut scope = Scope::of([&base, &ours, &theirs].into_iter().flatten());
        let answer = self
            .ask_reading(module, peer, &mut scope, |connection| {
                replicas::merge_parts(connection, content_type, base, ours, theirs, organization)
            })
            .await;
        if let Some(failed) = scope.take_failure() {
            return Err(failed.to_string());
        }
        match answer {
            Ok(Ok(merged)) if !scope.admits(&merged.content) => {
                Err("the type's merge reused a part of none of its sides".to_owned())
            }
            Ok(Ok(merged)) => Ok((merged.content, merged.conflicts > 0)),
            Ok(Err(failure)) => Err(failed(content_type, failure)),
            Err(error) => Err(format!("the type module answered: {error}")),
        }
    }

    pub async fn to_files(
        &mut self,
        blocks: Vec<(Uuid, Vec<u8>)>,
    ) -> Vec<Result<Option<PlainFile>, String>> {
        let mut answers: Vec<Result<Option<PlainFile>, String>> = Vec::with_capacity(blocks.len());
        let mut asked: HashMap<usize, Vec<(usize, Uuid, Vec<u8>)>> = HashMap::new();
        for (index, (content_type, bytes)) in blocks.into_iter().enumerate() {
            answers.push(Err(unknown(content_type)));
            if let Some(module) = self.module_of(content_type) {
                asked
                    .entry(module)
                    .or_default()
                    .push((index, content_type, bytes));
            }
        }
        for (module, blocks) in asked {
            let indices: Vec<(usize, Uuid)> = blocks
                .iter()
                .map(|(index, content_type, _)| (*index, *content_type))
                .collect();
            let calls = blocks
                .into_iter()
                .map(|(_, content_type, bytes)| {
                    move |connection: &mut Connection| {
                        replicas::to_file(connection, content_type, bytes)
                    }
                })
                .collect();
            for ((index, content_type), reply) in
                indices.into_iter().zip(self.ask_all(module, calls).await)
            {
                answers[index] = match reply {
                    Ok(Ok(file)) => Ok(file),
                    Ok(Err(failure)) => Err(failed(content_type, failure)),
                    Err(error) => Err(format!("the type module answered: {error}")),
                };
            }
        }
        answers
    }

    pub fn claim_requests(&self, name: &str, first: &[u8], directory: bool) -> Vec<(usize, Claim)> {
        let first = &first[..first.len().min(CLAIMED_BYTES)];
        [false, true]
            .into_iter()
            .flat_map(|fallback| {
                (0..self.modules.len()).map(move |module| {
                    let claim = Claim {
                        name: name.to_owned(),
                        first: first.to_vec(),
                        directory,
                        fallback,
                    };
                    (module, claim)
                })
            })
            .collect()
    }

    pub async fn claims(&mut self, name: &str, first: &[u8], directory: bool) -> Option<Uuid> {
        for (module, claim) in self.claim_requests(name, first, directory) {
            if let Ok(Some(content_type)) =
                self.ask(module, |connection| claim.call(connection)).await
            {
                return Some(content_type);
            }
        }
        None
    }

    pub async fn apply(
        &mut self,
        content_type: Uuid,
        bytes: Option<Vec<u8>>,
        client: ClientId,
        change: Change,
    ) -> Result<Option<Vec<u8>>, String> {
        self.ask_type(content_type, |connection| {
            replicas::apply(connection, content_type, bytes, client, change)
        })
        .await
    }

    pub async fn describe(
        &mut self,
        content_type: Uuid,
        bytes: &[u8],
        organization: Uuid,
    ) -> Result<Description, String> {
        let bytes = bytes.to_vec();
        self.ask_type(content_type, |connection| {
            replicas::describe(connection, content_type, bytes, organization)
        })
        .await
    }
}

pub fn plain_of(content_type: Uuid) -> Plain {
    kind_of(content_type).map_or(Plain::None, |kind| kind.plain)
}

pub async fn started(sources: Vec<Source>, clock: Clock) -> Modules {
    let mut modules = Modules::new(sources, clock);
    modules.launch_all();
    modules.ready().await;
    modules
}

#[cfg(test)]
mod tests;
