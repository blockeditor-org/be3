//! be-host's root path run in process for a test (projects/be3/guides/test_host.md,
//! The test host): `be_host::testing`'s `RootShell`, each on a thread of its own, its instances in
//! be-sim's rounds and its server in memory (be-sim-host's `Seams`), which drive's commands reach
//! without a socket. A test's devices share one world: the rounds and the server. They are
//! stepped in turn: while a command runs on one, each frame it runs is followed by a frame of
//! every other that wants one, as each would run on its own in a process of its own. What a test
//! does to them is the same every run.

use std::{
    cell::RefCell,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex, PoisonError, Weak, mpsc},
    time::Duration,
};

use be_host::testing::{SafeArea, WindowSize};
use be_host_root::BE_ROOT;
use be_lib_ui_types::WindowId;
use be_lib_window_system::app::App as _;
use be_lib_window_system::event::Event;
use be_lib_window_system::links::Unopened;
use be_lib_window_system::opened::{Opened, OpenedWith};
use be_wasm_guest_host::thread::{Hold, Pacer as _};
use beui_layer_drive::Reply;

use crate::{
    Options,
    secrets::{Secret, Secrets},
};

/// How many frames a command may run in process per second a test would give it over drive's
/// socket: a frame runs only once what it waits on in process is done, so a wait that runs out
/// of them waits on what never comes.
const FRAMES_PER_SECOND: u64 = 120;

/// The window, as `SIZE` gives it to a host in a process of its own.
const WINDOW: WindowSize = WindowSize {
    size: beui::vec2(1100.0, 720.0),
    scale: 1.0,
};
/// A phone's, which fills its screen.
const PHONE: WindowSize = WindowSize {
    size: beui::vec2(390.0, 844.0),
    scale: 1.0,
};
/// What its status bar and its gesture bar cover.
const PHONE_BARS: SafeArea = SafeArea {
    left: 0.0,
    top: 24.0,
    right: 0.0,
    bottom: 24.0,
    keyboard: 0.0,
};
/// A phone's on its side, its camera's cutout at the left.
const PHONE_ON_ITS_SIDE: WindowSize = WindowSize {
    size: beui::vec2(844.0, 390.0),
    scale: 1.0,
};
/// What its cutout and its gesture bar cover.
const CUTOUT_BARS: SafeArea = SafeArea {
    left: 40.0,
    top: 0.0,
    right: 0.0,
    bottom: 24.0,
    keyboard: 0.0,
};
/// How a phone is held.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Held {
    Upright,
    OnItsSide,
}
/// An e-paper tablet's window, as `EPAPER_SIZE` gives it, which fills its screen.
const EPAPER: WindowSize = WindowSize {
    size: beui::vec2(936.0, 1248.0),
    scale: 1.5,
};

/// The screen's size in points, as drive gives a headless host (be-tool-drive's `SCREEN`).
const SCREEN: (f32, f32) = (1440.0, 900.0);

/// How many frames another device runs at most for each frame of a command: those it asks
/// for, as it would on its own.
const BESIDE: usize = 1;

/// What a test's hosts in process share: the rounds their instances step in and the server in
/// memory they reach, and the hosts, which step in turn.
pub(crate) struct World {
    seams: be_sim_host::Seams,
    hosts: Arc<Mutex<Vec<Weak<Worker>>>>,
    /// How many hosts it started, which names each one's directory.
    started: std::cell::Cell<usize>,
}

thread_local! {
    /// The world of each server a test made (`server`), by its directory: a device of an
    /// account on it joins that world.
    static WORLDS: RefCell<Vec<(PathBuf, Rc<World>)>> = const { RefCell::new(Vec::new()) };
}

impl World {
    fn new(seed: Option<u64>) -> Result<Rc<Self>, String> {
        let mut setup = be_sim_host::Setup::default();
        if let Some(seed) = seed {
            setup.schedule = be_sim::Schedule::Seeded(seed);
        }
        Ok(Rc::new(Self {
            seams: be_sim_host::Seams::new(&setup)?,
            hosts: Arc::default(),
            started: std::cell::Cell::new(0),
        }))
    }

    /// A test's server: in memory, in a world of its own that its devices join.
    pub(crate) fn server() -> be_host_server::testing::Server {
        let world = Self::new(None)
            .unwrap_or_else(|error| panic!("the test's world did not start: {error}"));
        let server = world.seams.server().clone();
        WORLDS.with_borrow_mut(|worlds| {
            worlds.push((server.directory().to_owned(), world));
        });
        server
    }

    /// The world `server` is in.
    pub(crate) fn of(server: &be_host_server::testing::Server) -> Option<Rc<Self>> {
        WORLDS.with_borrow(|worlds| {
            worlds
                .iter()
                .find(|(directory, _)| directory == server.directory())
                .map(|(_, world)| Rc::clone(world))
        })
    }

    fn directory(&self) -> PathBuf {
        let number = self.started.get() + 1;
        self.started.set(number);
        self.seams.directory().join(format!("host-{number}"))
    }

    /// Runs a frame of every host in it that wants one, then a round of the rounds, which polls
    /// the server: what a raw peer of the test's waits on while nothing else runs.
    pub(crate) fn step(&self) -> Result<(), String> {
        step_others(&self.hosts, None);
        be_wasm_guest_host::thread::Pacer::step_round(&*self.seams.pacer())?;
        Ok(())
    }

    /// Runs `future` on the runtime the rounds poll, stepping the world (`step`) until it ends,
    /// `steps` times at most: what a raw peer of the test's does.
    pub(crate) fn block_on<T: Send + 'static>(
        &self,
        future: impl std::future::Future<Output = T> + Send + 'static,
        steps: usize,
    ) -> Result<T, String> {
        let (done, mut ended) = tokio::sync::oneshot::channel();
        self.seams.rounds().polled().handle().spawn(async move {
            let _ = done.send(future.await);
        });
        for _ in 0..steps {
            match ended.try_recv() {
                Ok(ended) => return Ok(ended),
                Err(tokio::sync::oneshot::error::TryRecvError::Empty) => self.step()?,
                Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {
                    return Err("it panicked".to_owned());
                }
            }
        }
        Err(format!("it did not end in {steps} steps"))
    }
}

/// What a host keeps its reports with, once it started.
type Kept = Arc<Mutex<Option<Arc<dyn be_host_root::keeper::Keeper>>>>;

/// A be-host in process, in a world.
pub(crate) struct InProcess {
    // The worker goes first, then the world, which others may share.
    worker: Arc<Worker>,
    world: Rc<World>,
    /// Its own network to the server, for a device (`Server::link`).
    link: Option<Arc<be_host_server::testing::Link>>,
    /// What it keeps its reports with (`Options::reports`), each time it starts another.
    keeper: Option<Kept>,
    data_dir: PathBuf,
    /// Hears its guests' secrets (`Options::secrets`), over a restart too.
    secrets: Option<Secrets>,
    /// How many frames a command may run before it is given up (`set_timeout`).
    frames: usize,
}

impl InProcess {
    /// Starts be-host's root path with the dev workspace open, as `--dev-workspace` with no
    /// server's address does, in a world of its own, drawn as `options` says.
    pub(crate) fn start(options: &Options) -> Result<Self, String> {
        let world = World::new(options.seed)?;
        let arguments = be_host_root::Arguments {
            given: vec!["--dev-workspace".to_owned()],
            secret: None,
        };
        let net = world.seams.net().clone();
        Self::open(world, net, None, BE_ROOT, arguments, options)
    }

    /// Starts be-host's root path with no workspace, on no account, in a world of its own, its
    /// root the module `app`, drawn as `options` says.
    pub(crate) fn root(app: &str, options: &Options) -> Result<Self, String> {
        let world = World::new(options.seed)?;
        let net = world.seams.net().clone();
        Self::open(world, net, None, app, Default::default(), options)
    }

    /// Starts a device of `account` on its server, in the server's world, signed in with a
    /// token of its own over a network of its own, as `options` says.
    pub(crate) fn device(
        account: &be_host_server::testing::Account,
        options: &Options,
    ) -> Result<Self, String> {
        let world = World::of(&account.server)
            .ok_or("the account's server was not made in process: make it with server()")?;
        let arguments = be_host_root::Arguments {
            given: vec![format!("--dev-workspace={}", account.server.url())],
            secret: Some(account.server.token(account.id)),
        };
        let link = account.server.link();
        let net = world.seams.net_through(Arc::clone(&link));
        Self::open(world, net, Some(link), BE_ROOT, arguments, options)
    }

    fn open(
        world: Rc<World>,
        net: be_lib_net::Native,
        link: Option<Arc<be_host_server::testing::Link>>,
        app: &str,
        arguments: be_host_root::Arguments,
        options: &Options,
    ) -> Result<Self, String> {
        let data_dir = world.directory();
        if options.reports {
            let reports = be_host_recorder::Reports::open(&data_dir);
            reports.record(true);
            reports.finish();
        }
        let secrets = options.secrets.then(Secrets::default);
        let keeper = options.reports.then(Kept::default);
        let opening = Opening {
            hears: secrets.clone(),
            keeper: keeper.clone(),
            copies: options.copies,
            data_dir: data_dir.clone(),
            net,
            pacer: world.seams.pacer(),
            advance: Arc::new(Mutex::new(Box::new(world.seams.advance()))),
            app: app.to_owned(),
            arguments,
            gpu: options.gpu,
            epaper: options.epaper,
            over: options.space.map(str::to_owned),
            share_sheet: false,
            phone: None,
            touched: false,
            recorded: None,
            before: None,
            others: Arc::clone(&world.hosts),
        };
        let worker = Worker::start(opening)?;
        let mut hosts = world.hosts.lock().unwrap_or_else(PoisonError::into_inner);
        hosts.retain(|host| host.strong_count() > 0);
        hosts.push(Arc::downgrade(&worker));
        drop(hosts);
        Ok(Self {
            worker,
            world,
            link,
            keeper,
            data_dir,
            secrets,
            frames: frames(be_tool_drive::TIMEOUT),
        })
    }

    /// The hosts its network reaches besides the server's.
    pub(crate) fn web(&self) -> &be_sim_host::Web {
        self.world.seams.web()
    }

    /// Its own network to the server: none for a host started on no test server.
    pub(crate) fn link(&self) -> Option<&be_host_server::testing::Link> {
        self.link.as_deref()
    }

    /// How many bytes each guest in its world sent so far, by name and method (`Rounds::sent`).
    pub(crate) fn sent(
        &self,
    ) -> std::collections::BTreeMap<(String, Option<be_wasm_ops::MethodId>), u64> {
        self.world.seams.rounds().sent()
    }

    /// Each guest it loaded since it started and its recording so far (`Options::reports`).
    pub(crate) fn recordings(&self) -> Vec<(String, Vec<u8>)> {
        if let Some(kept) = &self.keeper
            && let Some(keeper) = &*kept.lock().unwrap_or_else(PoisonError::into_inner)
        {
            keeper.finish();
        }
        recordings(&self.data_dir().join("reports/logs"))
    }

    /// Where it keeps everything.
    pub(crate) fn data_dir(&self) -> PathBuf {
        self.data_dir.clone()
    }

    /// The frames that said they are secret since this was last asked (`Options::secrets`).
    pub(crate) fn secrets(&self) -> Vec<Secret> {
        self.secrets.as_ref().map_or_else(Vec::new, Secrets::take)
    }

    /// Holds back the next call of `method` the guests named `guest` start, and all they send
    /// after it, for longer than any test runs (`Pacer::hold`).
    pub(crate) fn hang(&self, guest: &str, method: &str) -> Result<(), String> {
        let call = self.world.seams.rounds().calls(guest, method) + 1;
        let forever = Hold::FOREVER.to_string();
        let words = ["hold", guest, method, &call.to_string(), &forever];
        self.request(&["--no-settle"].into_iter().chain(words).collect::<Vec<_>>())
            .map(drop)
    }

    pub(crate) fn set_timeout(&mut self, timeout: Duration) {
        self.frames = frames(timeout);
    }

    pub(crate) fn request(&self, words: &[&str]) -> Result<Reply, String> {
        self.request_frames(words, self.frames)
    }

    pub(crate) fn request_within(
        &self,
        words: &[&str],
        timeout: Duration,
    ) -> Result<Reply, String> {
        self.request_frames(words, frames(timeout))
    }

    fn request_frames(&self, words: &[&str], frames: usize) -> Result<Reply, String> {
        let words = words.iter().map(|word| (*word).to_owned()).collect();
        match self.worker.ask(Job::Request(words, frames))? {
            Answer::Reply(reply) => reply,
            Answer::Done(_) | Answer::Exited(_) => Err("the host answered no reply".to_owned()),
        }
    }

    /// Closes it and opens it again on the same data, as a person quitting it and opening it
    /// again.
    pub(crate) fn restart(&mut self) -> Result<(), String> {
        self.done(Job::Restart(self.frames))
    }

    /// Has it take its system to be short of memory, or not, whatever it is.
    pub(crate) fn press_memory(&mut self, pressed: bool) -> Result<(), String> {
        self.done(Job::PressMemory(pressed))
    }

    pub(crate) fn start_screen_lock(&mut self) -> Result<(), String> {
        self.done(Job::StartScreenLock)
    }

    pub(crate) fn lock(&mut self) -> Result<(), String> {
        self.done(Job::Lock)
    }

    pub(crate) fn stop(&mut self) -> Result<(), String> {
        self.done(Job::Stop)
    }

    pub(crate) fn type_and_close(&mut self, text: &str) -> Result<(), String> {
        self.done(Job::TypeAndClose(text.to_owned()))
    }

    pub(crate) fn type_leave_and_end(&mut self, text: &str) -> Result<(), String> {
        self.done(Job::TypeLeaveAndEnd(text.to_owned()))
    }

    /// Ends it with no word, and starts it again on the data it kept.
    pub(crate) fn end_and_start(&mut self) -> Result<(), String> {
        self.done(Job::EndAndStart)
    }

    /// Ends it by a panic in its frame, and starts it again on the data it kept.
    pub(crate) fn panic_and_start(&mut self) -> Result<(), String> {
        self.done(Job::PanicAndStart)
    }

    pub(crate) fn start_again(&mut self) -> Result<(), String> {
        self.done(Job::StartAgain(self.frames))
    }

    /// Gives its window a share sheet from its next start on: the root asks for one as it starts.
    pub(crate) fn give_share_sheet(&mut self) -> Result<(), String> {
        self.done(Job::GiveShareSheet)
    }

    /// Gives it a phone's window from its next start on.
    pub(crate) fn put_on_phone(&mut self, held: Held) -> Result<(), String> {
        self.done(Job::PutOnPhone(held))
    }

    /// Has it pointed at by finger, with no mouse, from now on.
    pub(crate) fn be_touched(&mut self) -> Result<(), String> {
        self.done(Job::BeTouched)
    }

    /// Has its window open no link, answering `why`, or open each again.
    pub(crate) fn open_no_link(&mut self, why: Option<Unopened>) -> Result<(), String> {
        self.done(Job::OpenNoLink(why))
    }

    /// Opens it with `with`, as the system does while it runs.
    pub(crate) fn open_with(&mut self, with: OpenedWith) -> Result<(), String> {
        self.done(Job::OpenWith(with))
    }

    /// Has its next start recorded into `dir`, and has the first call of a method in it that a
    /// guest starts (`hung`) hang, as `hang` says.
    pub(crate) fn record_start(
        &mut self,
        dir: PathBuf,
        hung: Option<(String, String)>,
    ) -> Result<(), String> {
        let rounds = self.world.seams.rounds().clone();
        let before = Box::new(move || match hung {
            None => Ok(()),
            Some((guest, method)) => rounds.hold(Hold {
                call: rounds.calls(&guest, &method) + 1,
                guest,
                method,
                rounds: Hold::FOREVER,
            }),
        });
        self.done(Job::RecordStart(dir, before))
    }

    /// Has it do `before` once it closed, before it starts again.
    pub(crate) fn before_next_start(&self, before: Before) -> Result<(), String> {
        self.done(Job::BeforeNextStart(before))
    }

    /// Asks it to close, and fails unless it does.
    pub(crate) fn close(self) -> Result<(), String> {
        self.done(Job::Close(self.frames))
    }

    /// Waits for it to exit on its own, and answers why its root stopped, as a process's log
    /// says it, or nothing.
    pub(crate) fn exits(self) -> Result<String, String> {
        match self.worker.ask(Job::Exits(self.frames))? {
            Answer::Exited(exited) => exited,
            _ => Err("the host answered something other than its exit".to_owned()),
        }
    }

    fn done(&self, job: Job) -> Result<(), String> {
        match self.worker.ask(job)? {
            Answer::Done(done) => done,
            Answer::Reply(_) | Answer::Exited(_) => {
                Err("the host answered something other than done".to_owned())
            }
        }
    }

    /// What it logged that a failed test reports: in process its log is the test's own output.
    pub(crate) fn log_report(&self) -> String {
        String::new()
    }
}

/// Runs a frame of each host in `hosts` but the one on the thread `not` that wants one.
fn step_others(hosts: &Mutex<Vec<Weak<Worker>>>, not: Option<std::thread::ThreadId>) {
    let others: Vec<Arc<Worker>> = hosts
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter_map(Weak::upgrade)
        .filter(|worker| Some(worker.thread_id) != not)
        .collect();
    for other in others {
        // One whose thread stopped says so when the test next asks it.
        let _ = other.ask(Job::Frames(BESIDE));
    }
}

/// The name of each guest of the last run whose recordings are in `logs`, and its recording, in
/// the order they were loaded. A file is of a run, a guest and its part, or a large frame of all the
/// run's guests (`1-0-0`, `1-large-0a`).
fn recordings(logs: &Path) -> Vec<(String, Vec<u8>)> {
    let mut of = std::collections::BTreeMap::<u64, std::collections::BTreeMap<u64, Vec<_>>>::new();
    let mut larges = Vec::new();
    for file in std::fs::read_dir(logs).into_iter().flatten().flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        let mut parts = name.split('-');
        let mut part = || parts.next().map(str::parse::<u64>);
        let (Some(Ok(run)), Some(guest), Some(at)) = (part(), part(), part()) else {
            continue;
        };
        let held = std::fs::read(file.path()).unwrap_or_default();
        match (guest, at) {
            (Ok(guest), Ok(at)) => {
                let guest = of.entry(run).or_default().entry(guest).or_default();
                guest.push((at, (name, held)));
            }
            _ => larges.push((run, (name, held))),
        }
    }
    let Some((run, guests)) = of.pop_last() else {
        return Vec::new();
    };
    larges.retain(|(of, _)| *of == run);
    let whole = guests.into_values().map(|mut files: Vec<_>| {
        files.sort_by_key(|(at, _)| *at);
        let files = files.into_iter().map(|(_, file)| file);
        let larges = larges.iter().map(|(_, file)| file.clone());
        be_host_recorder::unpack(larges.chain(files)).recording
    });
    whole
        .filter_map(|whole| Some((be_host_recorder::Header::read(&whole).ok()?.name, whole)))
        .collect()
}

/// What a host's thread opens it with, again as it restarts.
struct Opening {
    data_dir: PathBuf,
    net: be_lib_net::Native,
    /// What hears its guests' secrets, in place of recording them.
    hears: Option<Secrets>,
    /// Where what it keeps its reports with is left, if it can record (`Options::reports`).
    keeper: Option<Kept>,
    pacer: Arc<dyn be_wasm_guest_host::thread::Pacer>,
    advance: Arc<Mutex<Box<dyn FnMut(Duration) + Send>>>,
    /// The module the root is.
    app: String,
    /// The dev workspace it opens; none for no account.
    arguments: be_host_root::Arguments,
    /// The root that shows its windows in space (`Options::space`).
    over: Option<String>,
    /// Whether its guests' memories are copied as `OFTEN` says (`Options::copies`).
    copies: bool,
    /// Whether its window is drawn (`Options::gpu`).
    gpu: bool,
    /// Whether it is an e-paper tablet (`Options::epaper`).
    epaper: bool,
    /// Whether its window has a share sheet (`InProcess::give_share_sheet`).
    share_sheet: bool,
    /// How the phone is held whose its window is (`InProcess::put_on_phone`).
    phone: Option<Held>,
    /// Whether it is pointed at by finger in whatever window (`InProcess::be_touched`).
    touched: bool,
    /// Where its next start is recorded (`InProcess::record_start`).
    recorded: Option<PathBuf>,
    /// What its next start does first.
    before: Option<Before>,
    others: Arc<Mutex<Vec<Weak<Worker>>>>,
}

/// Each time a guest was given a little, whether it rests or not.
const OFTEN: be_host_recorder::Limits = be_host_recorder::Limits {
    due: 4 << 10,
    rests: Duration::ZERO,
    must: 4 << 10,
    long: u64::MAX,
    before: Duration::ZERO,
};

impl Opening {
    fn open(&mut self) -> Result<be_host::testing::InProcess, String> {
        if let Some(before) = self.before.take() {
            before()?;
        }
        let advance = Arc::clone(&self.advance);
        let mut host = be_host::testing::root(be_host::testing::Seams {
            app: self.app.clone(),
            over: self.over.clone(),
            data_dir: self.data_dir.clone(),
            net: self.net.clone(),
            keeper: match (&self.hears, &self.keeper) {
                (Some(hears), _) => Some(Arc::new(hears.clone())),
                (None, Some(kept)) => {
                    let keeper = match self.copies {
                        false => be_host_recorder::Reports::open(&self.data_dir),
                        true => be_host_recorder::Reports::within(&self.data_dir, OFTEN),
                    };
                    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                    Some(Arc::clone(kept.insert(keeper)))
                }
                (None, None) => None,
            },
            pacer: Arc::clone(&self.pacer),
            advance: Box::new(move |to| {
                // Commit times in this process follow the host's pinned wall clock: the server
                // the test runs here stamps and keeps history by it.
                let wall = be_sim_host::WALL + to;
                be_block_commit::pin_now(Some(i64::try_from(wall.as_millis()).unwrap_or(i64::MAX)));
                (advance.lock().unwrap_or_else(PoisonError::into_inner))(to);
            }),
            wall: be_sim_host::WALL,
            window: match (self.epaper, self.phone) {
                (true, _) => EPAPER,
                (false, Some(Held::Upright)) => PHONE,
                (false, Some(Held::OnItsSide)) => PHONE_ON_ITS_SIDE,
                (false, None) => WINDOW,
            },
            safe_area: match self.phone {
                Some(Held::Upright) => PHONE_BARS,
                Some(Held::OnItsSide) => CUTOUT_BARS,
                None => SafeArea::default(),
            },
            screen: (!self.epaper).then(|| beui::vec2(SCREEN.0, SCREEN.1)),
            touched: self.phone.is_some() || self.touched,
            epaper: self.epaper,
            share_sheet: self.share_sheet,
            recorded: self.recorded.take(),
            gpu: self.gpu,
            arguments: self.arguments.clone(),
        })?;
        // While a command runs on it, every other host runs the frames it wants beside it.
        let others = Arc::clone(&self.others);
        let me = std::thread::current().id();
        host.between_frames(Box::new(move || {
            step_others(&others, Some(me));
        }));
        Ok(host)
    }
}

/// What a host does just before it starts, once the one before closed.
type Before = Box<dyn FnOnce() -> Result<(), String> + Send>;

enum Job {
    Request(Vec<String>, usize),
    /// Runs the frames it wants, up to as many.
    Frames(usize),
    Restart(usize),
    /// Takes the system to be short of memory, or not (`be_host::testing::press_memory`).
    PressMemory(bool),
    /// Gives the session a screen lock (`be_host::testing::InProcess::start_screen_lock`).
    StartScreenLock,
    /// Locks the session (`be_host::testing::InProcess::lock`).
    Lock,
    /// Stops it as the system does (`be_host::testing::InProcess::stop`).
    Stop,
    /// Types into it and asks it to close at once
    /// (`be_host::testing::InProcess::type_and_close`).
    TypeAndClose(String),
    /// Types into it and puts it in the background at once
    /// (`be_host::testing::InProcess::type_and_leave`), ends it there, and starts it again.
    TypeLeaveAndEnd(String),
    /// Ends it with no word, and starts it again.
    EndAndStart,
    /// Has its next frame panic, which ends it, and starts it again.
    PanicAndStart,
    /// Waits for it to exit on its own, and starts it again.
    StartAgain(usize),
    /// Opens with a share sheet from its next start on.
    GiveShareSheet,
    /// Opens in a phone's window from its next start on.
    PutOnPhone(Held),
    /// Is pointed at by finger from now on.
    BeTouched,
    OpenNoLink(Option<Unopened>),
    OpenWith(OpenedWith),
    /// Records its next start into a directory, and does something once the host before it closed.
    RecordStart(PathBuf, Before),
    /// Does something once it closed, before its next start.
    BeforeNextStart(Before),
    Close(usize),
    Exits(usize),
}

enum Answer {
    Reply(Result<Reply, String>),
    Done(Result<(), String>),
    /// Why its root stopped, once it exited.
    Exited(Result<String, String>),
}

/// A host's thread, which runs it as the jobs it is handed say: one at a time, from the test's
/// thread or another host's, never two at once.
struct Worker {
    asking: Mutex<(mpsc::Sender<Job>, mpsc::Receiver<Answer>)>,
    thread_id: std::thread::ThreadId,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Worker {
    fn start(opening: Opening) -> Result<Arc<Self>, String> {
        let (jobs, taken) = mpsc::channel::<Job>();
        let (answer, answers) = mpsc::channel();
        let (started, starting) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("be-host in process".to_owned())
            .spawn(move || run(opening, taken, answer, started))
            .map_err(|error| format!("the host's thread did not start: {error}"))?;
        starting
            .recv()
            .map_err(|_| "the host's thread stopped as it started".to_owned())??;
        Ok(Arc::new(Self {
            asking: Mutex::new((jobs, answers)),
            thread_id: thread.thread().id(),
            thread: Mutex::new(Some(thread)),
        }))
    }

    fn ask(&self, job: Job) -> Result<Answer, String> {
        let asking = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        asking
            .0
            .send(job)
            .map_err(|_| "the host's thread stopped".to_owned())?;
        asking
            .1
            .recv()
            .map_err(|_| "the host's thread stopped: it panicked".to_owned())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // Its channel closing ends its thread, which drops the host.
        let (closed, _) = mpsc::channel();
        self.asking.lock().unwrap_or_else(PoisonError::into_inner).0 = closed;
        let thread = self
            .thread
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(thread) = thread
            && thread.join().is_err()
            && !std::thread::panicking()
        {
            panic!("the host's thread panicked");
        }
    }
}

fn run(
    mut opening: Opening,
    jobs: mpsc::Receiver<Job>,
    answers: mpsc::Sender<Answer>,
    started: mpsc::Sender<Result<(), String>>,
) {
    let mut host = match opening.open() {
        Ok(host) => Some(host),
        Err(why) => {
            let _ = started.send(Err(why));
            return;
        }
    };
    let _ = started.send(Ok(()));
    for job in jobs {
        let answer = match job {
            Job::Request(words, frames) => Answer::Reply(match &mut host {
                Some(host) => {
                    let words: Vec<&str> = words.iter().map(String::as_str).collect();
                    host.request(&words, frames)
                }
                None => Err("the host is not running".to_owned()),
            }),
            Job::Frames(most) => {
                if let Some(host) = &mut host
                    && !host.closed()
                {
                    host.run_wanted_frames(most);
                }
                Answer::Done(Ok(()))
            }
            Job::PressMemory(pressed) => {
                be_host::testing::press_memory(Some(pressed));
                Answer::Done(Ok(()))
            }
            Job::StartScreenLock => Answer::Done(match &mut host {
                Some(host) => {
                    host.start_screen_lock();
                    Ok(())
                }
                None => Err("the host is not running".to_owned()),
            }),
            Job::Lock => Answer::Done(match &mut host {
                Some(host) => {
                    host.lock();
                    Ok(())
                }
                None => Err("the host is not running".to_owned()),
            }),
            Job::GiveShareSheet => {
                opening.share_sheet = true;
                Answer::Done(Ok(()))
            }
            Job::PutOnPhone(held) => {
                opening.phone = Some(held);
                Answer::Done(Ok(()))
            }
            Job::BeTouched => {
                opening.touched = true;
                if let Some(window) = host.as_mut().and_then(|host| host.simulation()) {
                    window.be_touched();
                }
                Answer::Done(Ok(()))
            }
            Job::OpenNoLink(why) => {
                Answer::Done(match host.as_mut().and_then(|host| host.simulation()) {
                    Some(window) => {
                        window.unopened = why;
                        Ok(())
                    }
                    None => Err("the host is not running".to_owned()),
                })
            }
            Job::OpenWith(with) => Answer::Done(match &mut host {
                Some(host) => {
                    let opened = Opened {
                        window: Some(WindowId::MAIN),
                        with: vec![with],
                    };
                    host.runner().event(Event::Opened(opened));
                    Ok(())
                }
                None => Err("the host is not running".to_owned()),
            }),
            Job::RecordStart(dir, before) => {
                opening.recorded = Some(dir);
                opening.before = Some(before);
                Answer::Done(Ok(()))
            }
            Job::BeforeNextStart(before) => {
                opening.before = Some(before);
                Answer::Done(Ok(()))
            }
            Job::Restart(frames) => Answer::Done(match host.take() {
                Some(mut closing) => closing.close(frames).and_then(|()| {
                    drop(closing);
                    host = Some(opening.open()?);
                    Ok(())
                }),
                None => Err("the host is not running".to_owned()),
            }),
            Job::Stop => Answer::Done(match &mut host {
                Some(host) => {
                    host.stop();
                    Ok(())
                }
                None => Err("the host is not running".to_owned()),
            }),
            Job::TypeAndClose(text) => Answer::Done(match &mut host {
                Some(host) => host.type_and_close(&text),
                None => Err("the host is not running".to_owned()),
            }),
            Job::TypeLeaveAndEnd(text) => Answer::Done(match host.take() {
                Some(mut left) => {
                    left.type_and_leave(&text);
                    drop(left);
                    opening.open().map(|opened| host = Some(opened))
                }
                None => Err("the host is not running".to_owned()),
            }),
            Job::EndAndStart => Answer::Done(match host.take() {
                Some(ended) => {
                    drop(ended);
                    opening.open().map(|opened| host = Some(opened))
                }
                None => Err("the host is not running".to_owned()),
            }),
            Job::PanicAndStart => Answer::Done(match host.take() {
                Some(mut panics) => {
                    // Its frame calls it, on this thread.
                    let steps = |step| {
                        let mut advance =
                            (opening.advance.lock()).unwrap_or_else(PoisonError::into_inner);
                        std::mem::replace(&mut *advance, step)
                    };
                    let steps_on = steps(Box::new(|_| panic!("a frame of the host's panics")));
                    let ran =
                        catch_unwind(AssertUnwindSafe(|| panics.request(&["pause", "16"], 1)));
                    drop(panics);
                    drop(steps(steps_on));
                    match ran {
                        Ok(_) => Err("its frame did not panic".to_owned()),
                        Err(_) => opening.open().map(|opened| host = Some(opened)),
                    }
                }
                None => Err("the host is not running".to_owned()),
            }),
            Job::StartAgain(frames) => Answer::Done(match host.take() {
                Some(mut exiting) => exiting.exits(frames).and_then(|()| {
                    drop(exiting);
                    host = Some(opening.open()?);
                    Ok(())
                }),
                None => Err("the host is not running".to_owned()),
            }),
            Job::Close(frames) => Answer::Done(match host.take() {
                Some(mut closing) => closing.check_marked().and_then(|()| closing.close(frames)),
                None => Err("the host is not running".to_owned()),
            }),
            Job::Exits(frames) => Answer::Exited(match host.take() {
                Some(mut exiting) => exiting
                    .exits(frames)
                    .map(|()| exiting.why_stopped().unwrap_or_default()),
                None => Err("the host is not running".to_owned()),
            }),
        };
        if answers.send(answer).is_err() {
            return;
        }
    }
}

fn frames(timeout: Duration) -> usize {
    usize::try_from(timeout.as_secs().max(1) * FRAMES_PER_SECOND).unwrap_or(usize::MAX)
}
