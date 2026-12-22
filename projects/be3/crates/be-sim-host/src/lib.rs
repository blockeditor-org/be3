//! The deterministic test host's seams (projects/be3/guides/test_host.md, The test host):
//! be-sim's rounds, which the instances a root spawns step in, and be-server in process, polled
//! by those rounds over streams in memory, a temporary directory, and one virtual clock that
//! moves only when the test draws a frame (`Seams`). be-host's root path runs on them in process
//! (`be_host::testing`); `SimHost` runs a bare root on them, stepped inline on the test's thread
//! with no shell, for tests of the trace alone. The apps are staged as be-host stages them, from
//! the bundle `BE_BUNDLE` names.
//!
//! What a root may grant its instances: the network, as streams to the server
//! (be-lib-net's `Native::dialing` `Server::connect`); timers on the virtual clock; the
//! staged apps' type modules; and directories under a temporary directory, one per name, as
//! be-host grants them under its data directory.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use be_host_server::testing::{Options, Server, Transport};
use be_sim::{Polled, Rounds, Run, Schedule, Stepped};
use be_wasm_root_api::{FrameDone, FrameRequest, WindowSize};
use be_wasm_root_host::Root;

/// How far the virtual clock moves for each frame.
pub const FRAME: Duration = Duration::from_millis(16);

/// How many rounds may run between two frames, past which the host fails: a count, so the bound
/// does not depend on how fast the machine runs them.
const ROUNDS: usize = 10_000;

/// The moment the virtual clock starts at, in milliseconds since the epoch: what the server's
/// time of day and the root's wall clock read at the host's first frame. The moment every test
/// reads (beui-core's `TEST_WALL_CLOCK`, 2026-03-02 09:41 UTC), so a host in process paints the
/// times a host in a process of its own does.
pub const STARTS_AT: i64 = 1_772_444_460_000;

/// `STARTS_AT` as the wall clock reads it.
pub const WALL: Duration = Duration::from_millis(STARTS_AT as u64);

/// The window the root draws in: one, of this size, a pixel to a point.
pub const WINDOW: WindowSize = WindowSize {
    width: 1024.0,
    height: 768.0,
    pixels_per_point: 1.0,
};

/// How a test host runs.
#[derive(Clone)]
pub struct Setup {
    /// How each round runs its steps.
    pub run: Run,
    /// Which calls the rounds hold back: the canonical schedule, unless `SEED` names a seed.
    pub schedule: Schedule,
    /// Calls the rounds hold back besides (`Hold`, as a seeded run that failed printed them).
    pub holds: Vec<be_sim::Hold>,
    /// Whether what the rounds hold back lands within the frame that held it (drive's
    /// `holds within-frame`), for a test that counts frames: a seed then reorders only what
    /// lands within each frame, and gives no frame a deadline in rounds.
    pub within_frame: bool,
    /// What the server draws its ids and secrets from.
    pub seed: u64,
    /// The platform's published interfaces the root grants an app whose manifest names them,
    /// as be-host grants them (be-host-blocks' `platform_grant`); none unless set.
    pub platform: Option<be_wasm_root_host::Platform>,
    /// What the block stack's instance the root spawns starts with (`host.stack-start`), as
    /// be-host says it; none unless set.
    pub stack_start: Option<be_wasm_root_api::StackStart>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            run: Run::OneAtATime,
            schedule: seeded().map_or(Schedule::Canonical, Schedule::Seeded),
            holds: Vec::new(),
            within_frame: false,
            seed: 1,
            platform: None,
            stack_start: None,
        }
    }
}

/// The environment variable naming the seed a run's rounds hold calls back by
/// (`Schedule::Seeded`), which `stress --seeds` sets: unset, they run the canonical schedule.
pub const SEED: &str = "BE_SIM_SEED";

/// The seed `SEED` names, if it names one.
fn seeded() -> Option<u64> {
    std::env::var(SEED).ok()?.parse().ok()
}

/// The line a failing test's seams print for each call its rounds held back, which `stress
/// --seeds` reports, followed by the hold as `Hold` writes it.
pub const HELD: &str = "the rounds held: ";

/// What a host runs a root on in a test: the rounds, the server and the network to it, and a
/// directory, deleted with it. A test that fails prints the seed and the holds its rounds made
/// (`HELD`), which a test holds to make them again (`Setup::holds`).
pub struct Seams {
    // Fields drop in order: the server first, then the rounds and the runtime they poll, and
    // the directory last.
    server: Server,
    rounds: Rounds,
    net: be_lib_net::Native,
    /// How many connections to the server the network opened.
    connections: Arc<std::sync::atomic::AtomicUsize>,
    directory: Directory,
}

impl Seams {
    /// Rounds as `setup` says, polling the server, seeded with its seed and starting at
    /// `STARTS_AT`, and a temporary directory.
    pub fn new(setup: &Setup) -> Result<Self, String> {
        // As be-host does as it starts, with the names of the block stack's and the type
        // modules' interfaces too, which the holds and busy reasons name.
        be_host_base::ops::install_method_names(STACKS_INTERFACES.iter().copied());
        let rounds = Rounds::scheduled(setup.run, setup.schedule);
        for hold in &setup.holds {
            be_wasm_guest_host::thread::Pacer::hold(&rounds, hold.clone())?;
        }
        be_wasm_guest_host::thread::Pacer::hold_within_frame(&rounds, setup.within_frame)?;
        rounds.poll(Polled::new());
        let runtime = rounds.polled().handle().clone();
        let server = Server::with(Options {
            starts_at: Some(STARTS_AT),
            transport: Transport::Memory {
                runtime: runtime.clone(),
                polling: rounds.polling(),
                seed: setup.seed,
                ticks: rounds.polled().ticks(),
            },
            ..Options::default()
        });
        let directory =
            Directory(std::env::temp_dir().join(format!("be-sim-host-{}", uuid::Uuid::new_v4())));
        std::fs::create_dir_all(&directory.0)
            .map_err(|error| format!("the host's directory could not be made: {error}"))?;
        let connections = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let dial: be_lib_net::Dial = {
            let server = server.clone();
            let connections = Arc::clone(&connections);
            Arc::new(move || {
                let connected = server.connect();
                if connected.is_some() {
                    connections.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
                connected
            })
        };
        let net = be_lib_net::Native::dialing(dial, runtime);
        Ok(Self {
            server,
            rounds,
            net,
            connections,
            directory,
        })
    }

    /// The rounds, as what paces a root's instances.
    pub fn pacer(&self) -> Arc<dyn be_wasm_guest_host::thread::Pacer> {
        Arc::new(self.rounds.clone())
    }

    /// A network of one device's own to the server, through `link` (`Server::link`), on the
    /// runtime the rounds poll.
    pub fn net_through(&self, link: Arc<be_host_server::testing::Link>) -> be_lib_net::Native {
        let runtime = self.rounds.polled().handle().clone();
        be_lib_net::Native::dialing(Arc::new(move || link.connect()), runtime)
    }

    /// Moves the server's clock, which the rounds poll, on to a time since the host started.
    pub fn advance(&self) -> impl FnMut(Duration) + Send + 'static {
        let rounds = self.rounds.clone();
        move |to| rounds.polled().advance_to(to)
    }

    /// The rounds.
    pub fn rounds(&self) -> &Rounds {
        &self.rounds
    }

    /// The network a root grants its instances: streams in memory to the server.
    pub fn net(&self) -> &be_lib_net::Native {
        &self.net
    }

    /// How many connections to the server the network opened so far.
    pub fn connections(&self) -> usize {
        self.connections.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// The server in process.
    pub fn server(&self) -> &Server {
        &self.server
    }

    /// The temporary directory.
    pub fn directory(&self) -> &Path {
        &self.directory.0
    }

    /// The steps the rounds ran so far, in order.
    pub fn trace(&self) -> Vec<Stepped> {
        self.rounds.trace()
    }
}

/// The bare test host: one root on `Seams`, stepped inline with no shell around it.
pub struct SimHost {
    // Fields drop in order: the root and its instances first, then the seams.
    root: Root,
    seams: Seams,
    /// What the root said through its host (`be3:root`'s `open-page`), in order.
    pages: Vec<String>,
    /// The virtual clock's time since the host started.
    now: Duration,
    /// Where the clock's zero falls on the monotonic clock, which the timers the root grants
    /// read held (`Root::hold_clock`).
    base: Instant,
}

/// The host's own temporary directory, deleted when it goes.
struct Directory(PathBuf);

impl Drop for Seams {
    /// A test that fails says which calls its rounds held back, and by which seed.
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        if let Some(seed) = seeded() {
            eprintln!("be-sim-host: the rounds ran seed {seed} ({SEED}={seed})");
        }
        for hold in self.rounds.holds_made() {
            eprintln!("{HELD}{hold}");
        }
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl SimHost {
    /// Starts the staged app `app` as the root, as be-host's `--root=APP` does.
    pub fn root(app: &str, setup: Setup) -> Result<Self, String> {
        let seams = Seams::new(&setup)?;
        let granted = seams.directory().join("granted");
        std::fs::create_dir_all(&granted)
            .map_err(|error| format!("the host's directory could not be made: {error}"))?;
        let root = be_host_root::start_root(
            app,
            be_host_root::RootStart {
                // A stand-in for the host's device, which takes their work and draws nothing:
                // what the root and its apps paint is asked of them.
                display: Some({
                    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
                    be_wasm_host::Display::ready(device, queue)
                }),
                granted,
                net: Arc::new(seams.net.clone()),
                audio: None,
                platform: setup.platform,
                stack_start: setup.stack_start,
                warm_apps: Vec::new(),
                kept: Vec::new(),
            },
        )?
        .paced(seams.pacer());
        // The clock guests read starts where the monotonic clock WASI reads them counts from, so
        // what they read is the virtual clock's time, not the wall's.
        let base = be_wasm_host::Clock::origin();
        let mut host = Self {
            root,
            seams,
            pages: Vec::new(),
            now: Duration::ZERO,
            base,
        };
        host.root.hold_clock(Some(base));
        // Their wall clock (WASI's `REALTIME`, what commits are stamped with) runs on the held
        // clock too, from `STARTS_AT`, not the system's.
        host.root
            .pin_wall_clock(Some(Duration::from_millis(STARTS_AT as u64)));
        Ok(host)
    }

    /// Moves the virtual clock on by a frame, and draws one: the root steps inline, between
    /// rounds of its instances and the server's polls, until it answers.
    pub fn frame(&mut self) -> Result<FrameDone, String> {
        self.now += FRAME;
        self.root.hold_clock(Some(self.base + self.now));
        self.seams.rounds.polled().advance_to(self.now);
        let nanos = be_host::nanos;
        let wall = WALL + self.now;
        let done = self.root.frame(
            FrameRequest {
                time: nanos(self.now),
                wall_clock: nanos(wall),
                utc_offset: 0,
                preferences: Default::default(),
                windows: vec![be_wasm_root_api::ShownWindow {
                    window: None,
                    size: WINDOW,
                }],
                reports: Vec::new(),
                describe: false,
                held: None,
                presents_late: false,
                clock_stopped: true,
                host_popups: Vec::new(),
            },
            self.base + self.now + FRAME,
        )?;
        self.pages.extend(self.root.take_pages());
        self.run_rounds()?;
        Ok(done)
    }

    /// Runs rounds until none is left to run: what the root's instances do between its frames,
    /// as natively they run on their threads while the host waits for its next frame. What they
    /// produced reaches the root as it steps through the next frame.
    fn run_rounds(&mut self) -> Result<(), String> {
        for _ in 0..ROUNDS {
            let ran = self.seams.rounds.round()?;
            if ran == 0 && !self.seams.rounds.wanted() {
                return Ok(());
            }
        }
        Err(format!(
            "the root's instances still had steps to run after {ROUNDS} rounds between two frames"
        ))
    }

    /// Hands the root `key` pressed and let go, as the window's input.
    pub fn key(&mut self, key: be_lib_ui_types::Key) -> Result<(), String> {
        use be_lib_ui_types::input::{Input, Keystroke};
        let stroke = |pressed| {
            Input::Key(Keystroke {
                key: Some(key),
                pressed,
                ..Keystroke::default()
            })
            .into()
        };
        self.root.input(
            None,
            1.0,
            be_lib_ui_types::input::encode(&[stroke(true), stroke(false)]),
        )
    }

    /// Draws frames until the root said `page` through its host, up to `frames` of them.
    pub fn wait_page(&mut self, page: &str, frames: usize) -> Result<(), String> {
        for _ in 0..frames {
            if self.said(page) {
                return Ok(());
            }
            self.frame()?;
        }
        match self.said(page) {
            true => Ok(()),
            false => {
                let mut stepped = std::collections::BTreeMap::<String, usize>::new();
                for step in self.seams.trace() {
                    *stepped.entry(step.guest).or_default() += 1;
                }
                Err(format!(
                    "the root did not say {page:?} within {frames} frames; it said {:?}, and its instances stepped {stepped:?}",
                    self.pages
                ))
            }
        }
    }

    /// Whether the root said `page` through its host.
    pub fn said(&self, page: &str) -> bool {
        self.pages.iter().any(|said| said == page)
    }

    /// What the root said through its host so far, in order.
    pub fn pages(&self) -> &[String] {
        &self.pages
    }

    /// The seams it runs on.
    pub fn seams(&self) -> &Seams {
        &self.seams
    }

    /// The virtual clock's time since the host started.
    pub fn now(&self) -> Duration {
        self.now
    }
}

/// The methods of the interfaces of the block stack's instance and its type modules, which the
/// root and the stack speak through the host: their names are what a test host's holds and busy
/// reasons name them by, though be-host, serving none of them, knows none.
const STACKS_INTERFACES: [&[be_wasm_ops::Method]; 4] = [
    be_sdk_type_api::host::METHODS,
    be_sdk_type_api::replicas::METHODS,
    be_wasm_stack_api::stack::METHODS,
    be_wasm_stack_api::services::METHODS,
];

/// The methods of every interface the test host names: be-host's own and the stack's.
#[cfg(test)]
fn interfaces() -> Vec<&'static [be_wasm_ops::Method]> {
    let mut interfaces = be_host_base::ops::interfaces();
    interfaces.extend(STACKS_INTERFACES);
    interfaces
}

#[cfg(test)]
mod tests;
