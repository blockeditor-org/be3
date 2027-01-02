//! The host's half of the sandbox API (`be3:sandbox`, projects/be3/crates/be-wasm-sandbox-api): one `Server`
//! per guest that holds it, answering its calls from `be_wasm_host::sandbox` natively and
//! from `web` in the browser, where each instance is a web worker of its own. A server is made of
//! what its guest holds (`Holds`), and grants what the guest spawns the same or less
//! (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md). be-wasm-root-host
//! makes the root guest's, of what the host gives it; every other instance's is made at its own
//! end, of what its spawner granted it (`granted_interface`).

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use be_wasm_capabilities_host::{GivenExtension, Role, within};
use be_wasm_guest_host::{
    Steps, Wake,
    pipe::{Change, Handed, Piped, pipe},
    shipped_path,
};
#[cfg(not(target_arch = "wasm32"))]
use be_wasm_host::{
    capabilities::Regrant,
    sandbox::{self, Compiling, Instance, Module, ModuleId, PURE_IS_GRANTED_NOTHING, Source},
};

use be_wasm_ops::{Connection, Frames, OpError, OpId, Outcome};
use be_wasm_sandbox_api::sandbox::{self as api, embed::Call};

#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
use web as sandbox;
#[cfg(target_arch = "wasm32")]
use web::{Compiling, Instance, Module, ModuleId, PURE_IS_GRANTED_NOTHING, Regrant, Source};
#[cfg(target_arch = "wasm32")]
pub use web::{Shipped, SurfaceBitmap, granted_sandbox};

/// The host's frame clock, which the sleeps of the instances granted timers fire on and their
/// monotonic clock reads (`Server::hold_clock`).
#[cfg(not(target_arch = "wasm32"))]
use be_wasm_host::Clock;
#[cfg(target_arch = "wasm32")]
use web::Clock;

/// Answers a value once it is known: a reply held until then.
type Answer<T> = Box<dyn FnOnce(&T) -> (OpId, Outcome)>;

type Received = Result<Frames, String>;

/// The most pixels along a side of a picture that crosses between the GPU and the host's memory
/// (`Sandbox::offer_pixels`, `Sandbox::read_surface`).
pub const MAX_PICTURE_SIDE: u32 = 384;

/// What the host serves of a grant: its implementation natively, and nothing to say of it on the
/// web, where the instance's worker serves it itself
/// (projects/be3/decisions/a_web_instances_capabilities_are_served_in_its_worker.md).
#[cfg(not(target_arch = "wasm32"))]
mod offered {
    use std::sync::Arc;

    pub type Net = Arc<dyn be_wasm_host::capabilities::Net>;
    pub type Audio = Arc<dyn be_wasm_host::capabilities::Audio>;
    pub type Display = be_wasm_host::Display;

    pub type Process = be_wasm_host::Process;

    pub(super) fn net(net: &Net) -> Net {
        Arc::clone(net)
    }

    pub(super) fn audio(audio: &Audio) -> Audio {
        Arc::clone(audio)
    }
}
#[cfg(target_arch = "wasm32")]
mod offered {
    use std::sync::Arc;

    pub type Net = ();
    pub type Audio = ();
    pub type Display = ();
    /// A page is no command line.
    pub type Process = std::convert::Infallible;

    pub(super) fn net(_: &Arc<dyn be_wasm_capabilities_host::Net>) -> Net {}

    pub(super) fn audio(_: &Arc<dyn be_wasm_capabilities_host::Audio>) -> Audio {}
}
pub use offered::{Audio, Display, Net, Process};

/// What a guest holds, which it may hand the instances it spawns, the same or narrower: the root
/// guest what its host gives it, any other what its spawner granted it.
#[derive(Clone)]
pub struct Holds {
    pub host: Host,
    /// The modules it may name, beside those it compiles.
    pub modules: Modules,
    /// How many instances it may have at once, those they spawn included, with the compiles under
    /// way (`SandboxGrant::instances`).
    pub instances: u32,
    /// The most bytes their memories may hold together (`SandboxGrant::memory`).
    pub memory: u64,
    pub net: Option<Net>,
    pub audio: Option<Audio>,
    /// The clock the instances it grants timers sleep on, and natively the one every instance it
    /// spawns reads (`Server::hold_clock`).
    pub clock: Clock,
    pub timers: bool,
    /// Its own directory, in which those it grants files are: on the web one of the origin private
    /// file system.
    pub files: Option<std::path::PathBuf>,
    /// The host's own process, on a host that is a command line (`Grant::Process`).
    pub process: Option<Process>,
    /// The host's device, which may be given before the host's window has it
    /// (`Display::pending`); on the web, whether an instance draws on a device of its worker's
    /// own into the canvases the page hands it (`Server::show`).
    pub display: Option<Display>,
    pub extensions: Extensions,
}

/// What the host serves every sandbox with, whatever its guest holds.
#[derive(Clone)]
pub struct Host {
    /// The files shipped with the host, by their paths: the modules a guest may name if it holds
    /// them (`Modules::Shipped`), and the libraries any module links.
    pub shipped: Shipped,
    /// Makes the interfaces of the extensions an instance is granted.
    #[cfg(not(target_arch = "wasm32"))]
    pub platform: Platform,
    /// What gives the apps their tapes, if anything does (be-wasm-host's tape.rs).
    #[cfg(not(target_arch = "wasm32"))]
    pub recorder: Option<be_wasm_host::tape::Heard>,
    /// Reaches the page's sound for an instance granted it: natively the grant is the output.
    #[cfg(target_arch = "wasm32")]
    pub sound: web::ReachSound,
    /// Reaches the files workers for an instance granted files.
    #[cfg(target_arch = "wasm32")]
    pub files: be_wasm_guest_host::web::ReachFiles,
}

/// Reads a file shipped with the host by its path (`shipped_path`).
#[cfg(not(target_arch = "wasm32"))]
pub type Shipped = be_wasm_host::sandbox::Open;

/// The modules a guest may spawn by a name.
#[derive(Clone)]
pub enum Modules {
    /// The files shipped with the host, by their paths: the root guest's.
    Shipped,
    /// Those its spawner handed it.
    Handed(BTreeMap<String, Source>),
}

/// The platform's extensions a guest holds.
#[derive(Clone)]
pub enum Extensions {
    /// Whichever the host offers, with their shell-only parts: the root guest's.
    All,
    /// These, each with its shell-only part or not.
    Named(BTreeMap<String, bool>),
}

impl Extensions {
    /// Whether it holds the extension `name`, and if so whether with its shell-only part.
    fn held(&self, name: &str) -> Option<bool> {
        match self {
            Self::All => Some(true),
            Self::Named(held) => held.get(name).copied(),
        }
    }

    fn set(&mut self, name: &str, shell: Option<bool>) {
        if let Self::Named(held) = self {
            match shell {
                Some(shell) => held.insert(name.to_owned(), shell),
                None => held.remove(name),
            };
        }
    }
}

impl Holds {
    /// What a guest granted nothing holds.
    pub fn nothing(host: Host) -> Self {
        Self {
            host,
            modules: Modules::Handed(BTreeMap::new()),
            instances: 0,
            memory: 0,
            net: None,
            audio: None,
            clock: Clock::default(),
            timers: false,
            files: None,
            process: None,
            display: None,
            extensions: Extensions::Named(BTreeMap::new()),
        }
    }

    /// Lets go of the grant `grant` names, and says how the instance hears of it: nothing if it
    /// held none, or why one cannot be taken back while it runs.
    fn let_go(&mut self, grant: &api::GrantName) -> Result<Option<Regrant>, String> {
        Ok(match grant {
            api::GrantName::Net => self.net.take().map(|_| Regrant::Net(None)),
            api::GrantName::Audio => self.audio.take().map(|_| Regrant::Audio(None)),
            api::GrantName::Extension(name) => self.extensions.held(name).map(|_| {
                self.extensions.set(name, None);
                Regrant::Extension(name.clone(), None)
            }),
            api::GrantName::Sandbox => (self.instances > 0).then(|| {
                self.modules = Modules::Handed(BTreeMap::new());
                (self.instances, self.memory) = (0, 0);
                Regrant::Sandbox(None)
            }),
            api::GrantName::Timers
            | api::GrantName::Files
            | api::GrantName::Process
            | api::GrantName::Display => {
                return Err(GRANTED_AS_IT_STARTS.to_owned());
            }
            // Kept by the spawner's `Server`, not here.
            api::GrantName::Sibling(_) => None,
        })
    }
}

/// Makes the interface of an extension for an instance, by the extension's name, a number that
/// names the instance alone in this process, and whether it holds the shell-only part too
/// (`ExtensionGrant::shell`): none where the host offers nothing of it, which the instance then
/// runs without, its calls of it refused as not offered. Asked again for an instance that holds
/// it, it changes only whether the instance holds the shell, and the interface it holds goes on.
#[cfg(not(target_arch = "wasm32"))]
pub type Platform =
    Arc<dyn Fn(&str, u64, bool) -> Option<be_wasm_host::capabilities::MakeInterface> + Send + Sync>;

/// Why timers, files, the process and the display are not granted to an instance that runs, nor
/// taken back: they are its clock, what its WASI has and its device, set up as it starts.
const GRANTED_AS_IT_STARTS: &str =
    "timers, files, the process and the display are granted as an instance starts, and stay";

/// Why what another instance serves is not granted as an instance starts: the two are each told
/// of it as they run.
const GRANTED_AS_IT_RUNS: &str =
    "what another instance serves is granted to one that was spawned (`instance.grant`)";

fn not_held(what: &str) -> String {
    format!("this guest holds no {what} to grant")
}

/// Serves one guest the sandbox. Every module it compiled stays compiled, and every instance it
/// spawned runs, while the server is held.
pub struct Server {
    wake: Wake,
    holds: Holds,
    modules: HashMap<ModuleId, Module>,
    compiling: Vec<(Compiling, Answer<Result<ModuleId, String>>)>,
    instances: BTreeMap<OpId, Served>,
    siblings: Vec<Sibling>,
    /// Whether what the instances serving between passes send waits for the guest's next pass
    /// (`pass_starts`).
    holding: bool,
    /// Whether the guest's host waits for the instances to be done with what they were sent
    /// (`hear_out`).
    #[cfg(not(target_arch = "wasm32"))]
    hears_out: bool,
    /// Whether anyone waits for that now (`tell_who_waits`), which every instance and pipe reads.
    #[cfg(not(target_arch = "wasm32"))]
    waited_for: Arc<std::sync::atomic::AtomicBool>,
    /// What came of the pictures the guest had offered between its instances and read back, until
    /// they are taken (`take_offered`, `take_read`).
    offered: Vec<(u64, Option<[u32; 2]>)>,
    read: Vec<(u64, Option<be_wasm_gpu_host::Pixels>)>,
    /// The pictures its instances' workers have yet to answer.
    #[cfg(target_arch = "wasm32")]
    asked: Vec<web::Asked>,
}

/// What one of its instances serves another (`Grant::Sibling`).
struct Sibling {
    name: String,
    holder: OpId,
    server: OpId,
    piped: Piped,
    /// `Piped::quiet` as the last `poll` began, before it took what the instances reported.
    quiet: Option<[u32; 2]>,
}

impl Sibling {
    /// Whether one of the two may have yet to take in what the other sent, or its spawner what
    /// it did on that.
    fn crosses(&self) -> bool {
        self.quiet.is_none() || self.quiet != self.piped.quiet()
    }
}

struct Served {
    /// The instance, or why it could not start or stopped.
    instance: Result<Instance, String>,
    /// Its name (`config.name`), which the host's reports call it by.
    name: String,
    /// Its number, which names it to the platform (`Platform`).
    #[cfg(not(target_arch = "wasm32"))]
    number: u64,
    /// The most bytes its own memory may hold.
    memory: u64,
    /// Whether it is a pure guest, which is granted nothing.
    pure: bool,
    /// What it holds, granted at spawn or since.
    holds: Holds,
    /// Whether it serves the guest rather than draws for it (`Config::between_passes`): what it
    /// sends the guest takes in only as a pass of the guest's starts while `holding`.
    between_passes: bool,
    /// What the guest sent it since it was last handed that (`Server::deliver`).
    sending: Vec<Vec<u8>>,
    received: Vec<Vec<u8>>,
    next: Option<(OpId, Answer<Received>)>,
    /// The guest's `started`, until it started or stopped.
    started: Option<(OpId, Answer<Result<(), String>>)>,
    /// The guest's `settled` calls, until it settled (`Served::settled`).
    settling: Vec<(OpId, Answer<()>)>,
    /// Its `taken-in` calls, until it took in what each waits for.
    taking: Vec<(OpId, Answer<()>, Taking)>,
}

/// What an instance was sent as its `taken-in` was asked.
struct Taking {
    frames: u64,
    /// By the pipes other instances reach it over: its end of each, and the messages sent to it.
    crossed: Vec<(Piped, usize, u32)>,
}

impl Taking {
    fn done(&self, instance: &Result<Instance, String>) -> bool {
        let Ok(instance) = instance else {
            return true;
        };
        let (_, taken) = instance.taken_in();
        let crossed = |(piped, end, sent): &(Piped, usize, u32)| piped.crossed(*end).1 >= *sent;
        taken >= self.frames && self.crossed.iter().all(crossed)
    }
}

impl Served {
    /// How many instances and how many bytes of memory it takes of its spawner's, its own and
    /// what it may have (`SandboxGrant`), while it runs.
    fn takes(&self) -> (u32, u64) {
        match self.instance {
            Ok(_) => takes(self.memory, &self.holds),
            Err(_) => (0, 0),
        }
    }

    /// What it presented is heard of once the guest was sent every frame of it (`Presents`).
    fn hand_on(&mut self) {
        if self.received.is_empty()
            && let Ok(instance) = &mut self.instance
        {
            instance.handed_on();
        }
    }

    /// What its `started` is answered now: once it started, or why it could not.
    fn started(&self) -> Option<Result<(), String>> {
        match &self.instance {
            Ok(instance) if instance.started() => Some(Ok(())),
            Ok(_) => None,
            Err(failure) => Some(Err(failure.clone())),
        }
    }

    /// Whether its `settled` is answered now: it stopped, or it has nothing left to do with what
    /// it was sent, its self-woken follow-up steps included (`Instance::untaken`). Called once what it sent was
    /// taken into `received` and answered to a waiting `next`; frames left there with no `next`
    /// are not counted, so the guest asks `next` again in the step that took the last.
    fn settled(&self) -> bool {
        self.instance
            .as_ref()
            .map_or(true, |instance| instance.untaken().is_none())
    }
}

impl Server {
    /// Serves the guest that holds `holds`. `wake` is called whenever a compile finishes or an
    /// instance sent frames or stopped, after which the guest's host calls `poll`.
    pub fn new(wake: Wake, holds: Holds) -> Self {
        Self {
            wake,
            holds,
            modules: HashMap::new(),
            compiling: Vec::new(),
            instances: BTreeMap::new(),
            siblings: Vec::new(),
            holding: false,
            #[cfg(not(target_arch = "wasm32"))]
            hears_out: true,
            #[cfg(not(target_arch = "wasm32"))]
            waited_for: Arc::new(true.into()),
            offered: Vec::new(),
            read: Vec::new(),
            #[cfg(target_arch = "wasm32")]
            asked: Vec::new(),
        }
    }

    /// What the host serves it with (`Holds::host`).
    pub fn host(&self) -> &Host {
        &self.holds.host
    }

    /// The directory it keeps files in, if it does (`Holds::files`).
    pub fn directory(&self) -> Option<&std::path::Path> {
        self.holds.files.as_deref()
    }

    /// A pass of the guest's starts: what the instances serving between passes (`Config::between_passes`) sent before
    /// it is answered now, and, while `hold`, what they send from now on waits for the next
    /// pass, so which pass takes it in does not depend on how fast their threads ran. Whether it
    /// answered anything, which the guest takes in only once stepped.
    pub fn pass_starts(&mut self, hold: bool, connection: &mut Connection) -> bool {
        self.holding = false;
        let answered = self.poll(connection);
        self.holding = hold;
        answered
    }

    /// Whether `wake` is called as an instance is done with what it was sent, though it sent
    /// nothing, as it is unless told not to: for a host that waits until the instances are settled
    /// (`unsettled`). Otherwise it is only while the guest waits for one (`Instance::settled`,
    /// `Instance::taken_in`), and for what the guest takes in, so an instance's work that comes to
    /// nothing for the guest costs its host nothing. Heeded from the next `poll`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn hear_out(&mut self, hears: bool) {
        self.hears_out = hears;
    }

    /// Tells the instances whether anyone waits for them to be done.
    #[cfg(not(target_arch = "wasm32"))]
    fn tell_who_waits(&self) {
        let mut served = self.instances.values();
        let hears = self.hears_out
            || served.any(|served| !(served.settling.is_empty() && served.taking.is_empty()));
        self.waited_for
            .store(hears, std::sync::atomic::Ordering::SeqCst);
    }

    /// Holds the clock the instances it spawns read as their monotonic one (on the web, those it
    /// grants timers) and sleep on at `at`, the host's frame clock while it is stopped (drive's `clock stop`), so their sleeps
    /// fire only as the host moves it; `None`, while the host's clock runs, lets it follow the
    /// monotonic clock. On the web each instance's worker follows it as it hears of it.
    pub fn hold_clock(&mut self, at: Option<std::time::Instant>) {
        #[cfg(not(target_arch = "wasm32"))]
        self.holds.clock.hold(at);
        #[cfg(target_arch = "wasm32")]
        if self.holds.clock.hold(at) {
            self.tell_clock();
        }
    }

    /// Tells the instances granted timers where their clock is held now.
    #[cfg(target_arch = "wasm32")]
    fn tell_clock(&mut self) {
        for served in self.instances.values_mut() {
            served.holds.clock = self.holds.clock.clone();
            if let (Ok(instance), true) = (&served.instance, served.holds.timers) {
                instance.hold_clock(&self.holds.clock);
            }
        }
    }

    /// Has the wall clock of the instances it spawns follow `wall`, the host's wall
    /// clock while a test pins it, else the system's (`be_wasm_host::Clock::pin_wall`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn pin_wall_clock(&mut self, wall: Option<std::time::Duration>) {
        self.holds.clock.pin_wall(wall);
    }

    /// When each sleep of the instances it granted timers falls due on its clock, soonest first:
    /// while the host holds it, those only the host moving it fires.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn pending_sleeps(&self) -> Vec<std::time::Instant> {
        self.holds.clock.pending()
    }

    /// When each sleep of the instances that serve the guest between its passes
    /// (`Config::between_passes`) falls due, soonest first, as `pending_sleeps`: what they have
    /// next to do on the clock.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn pending_sleeps_between_passes(&self) -> Vec<std::time::Instant> {
        let mut names: Vec<&str> = self
            .instances
            .values()
            .filter(|served| served.between_passes)
            .map(|served| served.name.as_str())
            .collect();
        names.sort_unstable();
        names.dedup();
        let mut due: Vec<_> = names
            .into_iter()
            .flat_map(|name| self.holds.clock.pending_of(name))
            .collect();
        due.sort_unstable();
        due
    }

    /// Shows on the page's canvas `id` what the instance the guest spawned with the op
    /// `instance` presents to its surface `surface`: its worker sends a picture of each present
    /// with the frames that carry it (`take_pictures`). An instance granted no display shows
    /// nothing.
    #[cfg(target_arch = "wasm32")]
    pub fn show(&self, instance: OpId, id: u32, surface: u32) -> Result<(), String> {
        match self.instances.get(&instance).map(|served| &served.instance) {
            Some(Ok(instance)) => instance.show(id, surface),
            Some(Err(failure)) => Err(failure.clone()),
            None => Err("no instance has that op".to_owned()),
        }
    }

    /// The pictures of what the instances presented to the surfaces the page shows (`show`),
    /// with the op of the instance of each, that came with the frames taken since the last
    /// call: what the guest has been sent of their presents.
    #[cfg(target_arch = "wasm32")]
    pub fn take_pictures(&mut self) -> Vec<(OpId, SurfaceBitmap)> {
        let mut pictures = Vec::new();
        for (op, served) in &mut self.instances {
            if let Ok(instance) = &mut served.instance {
                pictures.extend(
                    instance
                        .take_pictures()
                        .into_iter()
                        .map(|picture| (*op, picture)),
                );
            }
        }
        pictures
    }

    /// Stops showing anything on the canvas `id` of the instance with the op `instance`.
    #[cfg(target_arch = "wasm32")]
    pub fn forget(&self, instance: OpId, id: u32) {
        if let Some(Ok(instance)) = self.instances.get(&instance).map(|served| &served.instance) {
            instance.forget(id);
        }
    }

    /// Whether the instance the guest spawned with the op `instance` runs and still holds its
    /// surface `surface`, which a canvas was handed for (`show`): it has not let go of it since.
    #[cfg(target_arch = "wasm32")]
    pub fn holds(&self, instance: OpId, surface: u32) -> bool {
        matches!(
            self.instances.get(&instance).map(|served| &served.instance),
            Some(Ok(instance)) if instance.holds(surface)
        )
    }

    /// What the surface `surface` of the instance the guest spawned with the op `instance` (its
    /// `instance` resource) shows: the texture it presented last, on the host's device.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn surface(&self, instance: OpId, surface: u32) -> Option<&be_wasm_host::PresentedTexture> {
        self.instances
            .get(&instance)?
            .instance
            .as_ref()
            .ok()?
            .surface(surface)
    }

    /// Whether what that surface shows is not its instance's latest (be-wasm-host's
    /// `Instance::is_behind`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn is_behind(&self, instance: OpId, surface: u32) -> bool {
        let served = self.instances.get(&instance);
        let instance = served.and_then(|served| served.instance.as_ref().ok());
        instance.is_some_and(|instance| instance.is_behind(surface))
    }

    /// The instance with the op `op`, while it runs, if it was granted a display: one without has
    /// no pictures to give or take, and a web worker without never answers for one.
    fn drawing(&self, op: OpId) -> Option<&Instance> {
        let served = self.instances.get(&op)?;
        let instance = served.instance.as_ref().ok()?;
        served.holds.display.is_some().then_some(instance)
    }

    /// Offers the instance with the op `to` a copy of what the surface `surface` of the instance
    /// with the op `from` shows now, as the image `image`, which `to`'s gpu imports by that id
    /// until it is withdrawn (`withdraw`): a picture of a preview the guest shows its placer
    /// (projects/be3/guides/apps/children.md, Under a root). `take_offered` answers it by `id`,
    /// with the picture's size in pixels, or None when there is nothing to copy: no display, no
    /// such surface, or no such instance to take it.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn offer_surface(&mut self, id: u64, from: OpId, surface: u32, to: OpId, image: u64) {
        let offered = (|| {
            let (device, queue) = &self.holds.display.as_ref()?.device()?;
            let shown = self.drawing(from)?.surface(surface)?;
            let target = self.drawing(to)?;
            // What the surface painted, at its texture's top left: the texture may be larger.
            let copy = be_wasm_gpu_host::copy_texture(device, queue, &shown.texture, shown.size);
            let size = copy.size();
            target.offer(image, copy);
            Some([size.width, size.height])
        })();
        self.offered.push((id, offered));
    }

    /// Offers the instance with the op `to` a picture of `width` by `height` pixels, `rgba` in
    /// rows of RGBA, sRGB, as the image `image`. Answers whether it was offered: not without a
    /// display or such an instance, nor for a picture more than `MAX_PICTURE_SIDE` pixels along a
    /// side.
    pub fn offer_pixels(&self, to: OpId, image: u64, rgba: &[u8], width: u32, height: u32) -> bool {
        let Some(target) = self.drawing(to) else {
            return false;
        };
        if width == 0
            || height == 0
            || width.max(height) > MAX_PICTURE_SIDE
            || rgba.len() != (width as usize) * (height as usize) * 4
        {
            return false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some((device, queue)) = self
                .holds
                .display
                .as_ref()
                .and_then(be_wasm_host::Display::device)
            else {
                return false;
            };
            let picture = be_wasm_gpu_host::picture_of(&device, &queue, rgba, (width, height));
            target.offer(image, picture);
            true
        }
        #[cfg(target_arch = "wasm32")]
        {
            target.offer_pixels(image, rgba, width, height)
        }
    }

    /// Reads what the surface `surface` of the instance with the op `from` shows now in the
    /// `width` by `height` pixels at its top left (what was painted on it, which may be smaller
    /// than the surface) back from the GPU: the one place a picture leaves it, to be kept.
    /// `take_read` answers it by `id`. It waits for the copy, a few hundred pixels across. None
    /// without a display, such a surface, or a format it reads, or for a painting over
    /// `MAX_PICTURE_SIDE` along a side, which is refused, not cut down.
    pub fn read_surface(&mut self, id: u64, from: OpId, surface: u32, width: u32, height: u32) {
        let drawing = match width.max(height) <= MAX_PICTURE_SIDE {
            true => self.drawing(from),
            false => None,
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let read = drawing.and_then(|instance| {
                let (device, queue) = &self.holds.display.as_ref()?.device()?;
                let shown = &instance.surface(surface)?.texture;
                let (sender, receiver) = std::sync::mpsc::channel();
                let copy = be_wasm_gpu_host::read_picture(
                    device,
                    queue,
                    shown,
                    (width, height),
                    move |read| {
                        let _ = sender.send(read);
                    },
                );
                let copied = wgpu::PollType::Wait {
                    submission_index: Some(copy?),
                    timeout: None,
                };
                device.poll(copied).ok()?;
                receiver.recv().ok()?
            });
            self.read.push((id, read));
        }
        // The page never waits for the worker that reads it.
        #[cfg(target_arch = "wasm32")]
        match drawing.and_then(|instance| {
            instance.read_picture(surface, width, height, Arc::clone(&self.wake))
        }) {
            Some(answer) => self.asked.push(web::Asked {
                from,
                answer,
                asks: web::Asks::Read { id },
            }),
            None => self.read.push((id, None)),
        }
    }

    /// Withdraws the image `image` offered to the instance with the op `to` (`offer_surface`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn withdraw(&mut self, to: OpId, image: u64) {
        if let Some(Ok(target)) = self.instances.get(&to).map(|served| &served.instance) {
            target.withdraw(image);
        }
    }

    /// As natively, but the instance's worker takes the picture, a bitmap on the GPU, which the
    /// page hands `to`'s worker once it comes.
    #[cfg(target_arch = "wasm32")]
    pub fn offer_surface(&mut self, id: u64, from: OpId, surface: u32, to: OpId, image: u64) {
        let asked = self
            .drawing(to)
            .and_then(|_| self.drawing(from))
            .and_then(|instance| instance.take_picture(surface, Arc::clone(&self.wake)));
        match asked {
            Some(answer) => self.asked.push(web::Asked {
                from,
                answer,
                asks: web::Asks::Offer { id, to, image },
            }),
            None => self.offered.push((id, None)),
        }
    }

    /// Withdraws the image `image` offered to the instance with the op `to`, or being offered
    /// (`offer_surface`).
    #[cfg(target_arch = "wasm32")]
    pub fn withdraw(&mut self, to: OpId, image: u64) {
        for asked in &mut self.asked {
            if let web::Asks::Offer {
                id,
                to: placer,
                image: offering,
            } = asked.asks
                && (placer, offering) == (to, image)
            {
                self.offered.push((id, None));
                asked.asks = web::Asks::Withdrawn;
            }
        }
        if let Some(Ok(target)) = self.instances.get(&to).map(|served| &served.instance) {
            target.withdraw(image);
        }
    }

    /// Takes the pictures the instances' workers answered since: hands each offered on to the
    /// instance it is for, and says none of those whose instance stopped before it answered.
    #[cfg(target_arch = "wasm32")]
    fn settle_pictures(&mut self) {
        for asked in std::mem::take(&mut self.asked) {
            let answer = asked.answer.take();
            if answer.is_none() && self.drawing(asked.from).is_some() {
                self.asked.push(asked);
                continue;
            }
            let picture = answer.as_ref().and_then(web::picture);
            match asked.asks {
                web::Asks::Offer { id, to, image } => {
                    let offered = picture
                        .map(|picture| (picture, [picture.width(), picture.height()]))
                        .filter(|(picture, _)| {
                            self.drawing(to)
                                .is_some_and(|instance| instance.offer_bitmap(image, picture))
                        })
                        .map(|(_, size)| size);
                    self.offered.push((id, offered));
                }
                web::Asks::Read { id } => {
                    self.read.push((id, answer.as_ref().and_then(web::pixels)));
                }
                web::Asks::Withdrawn => {}
            }
            // Its pixels are held until it is closed, which one handed over is already.
            if let Some(picture) = picture {
                picture.close();
            }
        }
    }

    /// What came of the pictures it was asked to offer (`offer_surface`) since the last call, by
    /// their ids.
    pub fn take_offered(&mut self) -> Vec<(u64, Option<[u32; 2]>)> {
        std::mem::take(&mut self.offered)
    }

    /// The pictures it was asked to read back (`read_surface`) that came since the last call, by
    /// their ids, each as rows of RGBA with its width and height.
    pub fn take_read(&mut self) -> Vec<(u64, Option<be_wasm_gpu_host::Pixels>)> {
        std::mem::take(&mut self.read)
    }

    /// Keeps the textures of the surfaces the instances the guest spawned let go of that
    /// `keeps` holds (by the instance's op and the surface), and lets go of the rest
    /// (be-wasm-host's `Instance::retain`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn retain(&mut self, keeps: impl Fn(OpId, u32) -> bool) {
        for (op, served) in &mut self.instances {
            if let Ok(instance) = &mut served.instance {
                instance.retain(|surface| keeps(*op, surface));
            }
        }
    }

    /// The surfaces of each instance show what it presented with the frames the guest was sent
    /// (be-wasm-host's `Instance::show_heard`), which it was stepped with now.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn show_heard(&mut self) {
        for served in self.instances.values_mut() {
            if let Ok(instance) = &mut served.instance {
                instance.show_heard();
            }
        }
    }

    /// The name (`config.name`) of the instance the guest spawned with the op `instance`, while it
    /// runs: none for one that could not start or stopped, or one the guest let go of.
    pub fn name_of(&self, instance: OpId) -> Option<&str> {
        let served = self.instances.get(&instance)?;
        served.instance.as_ref().ok()?;
        Some(&served.name)
    }

    /// The names of its running instances, each once, in order.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .instances
            .keys()
            .filter_map(|instance| self.name_of(*instance).map(str::to_owned))
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// Tells `each` the steps every instance finished since last asked that finished any, by its
    /// name (`Instance::take_stepped`): be-host asks after each frame, so it allocates nothing.
    pub fn each_steps(&mut self, mut each: impl FnMut(&str, Steps)) {
        for served in self.instances.values_mut() {
            let Ok(instance) = &mut served.instance else {
                continue;
            };
            let steps = instance.take_stepped();
            if steps != Steps::default() {
                each(&served.name, steps);
            }
        }
    }

    /// Whether the guest may have `instances` more at once and `memory` more bytes in their
    /// memories, beside what those it has take (`Served::takes`) but `but`, and its compiles under
    /// way, as each takes a thread of its own. The modules it compiled are not bounded: they stay
    /// until it stops, as all plugins are trusted for now.
    fn room(&self, (instances, memory): (u32, u64), but: Option<OpId>) -> Result<(), String> {
        let compiling = u32::try_from(self.compiling.len()).unwrap_or(u32::MAX);
        let (taken, held) = self
            .instances
            .iter()
            .filter(|(op, _)| Some(**op) != but)
            .map(|(_, served)| served.takes())
            .fold((compiling, 0_u64), |(count, bytes), (more, held)| {
                (count.saturating_add(more), bytes.saturating_add(held))
            });
        if taken.saturating_add(instances) > self.holds.instances {
            return Err(format!(
                "this guest may have {} instances and compiles at once, and this would be {}",
                self.holds.instances,
                taken.saturating_add(instances)
            ));
        }
        if held.saturating_add(memory) > self.holds.memory {
            return Err(format!(
                "this guest's instances may hold {} bytes of memory together, and this would let \
                 them hold {}",
                self.holds.memory,
                held.saturating_add(memory)
            ));
        }
        Ok(())
    }

    /// The module `module` names, if this guest holds it.
    fn module(&self, module: api::Module) -> Result<Source, String> {
        match (module, &self.holds.modules) {
            (api::Module::Compiled(id), _) => self
                .modules
                .get(&id)
                .cloned()
                .map(Source::Compiled)
                .ok_or_else(|| "this guest compiled no module with that id".to_owned()),
            (api::Module::Named(path), Modules::Shipped) => {
                shipped_path(&path).map(|()| Source::Shipped(path))
            }
            (api::Module::Named(name), Modules::Handed(modules)) => modules
                .get(&name)
                .cloned()
                .ok_or_else(|| format!("this guest was handed no module named {name:?}")),
        }
    }

    /// Adds `grant` to what an instance holds, if this guest holds it itself: the same or
    /// narrower.
    fn hand(&self, grant: &api::Grant, holds: &mut Holds) -> Result<(), String> {
        let own = &self.holds;
        match grant {
            api::Grant::Net => {
                holds.net = Some(own.net.clone().ok_or_else(|| not_held("network"))?);
            }
            api::Grant::Audio => {
                holds.audio = Some(own.audio.clone().ok_or_else(|| not_held("sound"))?);
            }
            api::Grant::Timers => {
                if !own.timers {
                    return Err(not_held("timers"));
                }
                holds.timers = true;
            }
            api::Grant::Display => {
                holds.display = Some(own.display.clone().ok_or_else(|| not_held("display"))?);
            }
            api::Grant::Files(name) => holds.files = Some(self.files(name)?),
            api::Grant::Process => {
                holds.process = Some(own.process.clone().ok_or_else(|| not_held("process"))?);
            }
            api::Grant::Extension(extension) => {
                let shell = own
                    .extensions
                    .held(&extension.name)
                    .ok_or_else(|| not_held(&extension.name))?;
                if extension.shell && !shell {
                    return Err(not_held(&format!("shell of {}", extension.name)));
                }
                holds.extensions.set(&extension.name, Some(extension.shell));
            }
            api::Grant::Sandbox(sandbox) => {
                holds.modules = Modules::Handed(
                    sandbox
                        .modules
                        .iter()
                        .map(|named| Ok((named.name.clone(), self.module(named.module.clone())?)))
                        .collect::<Result<_, String>>()?,
                );
                holds.instances = sandbox.instances;
                holds.memory = sandbox.memory;
            }
            api::Grant::Sibling(_) => return Err(GRANTED_AS_IT_RUNS.to_owned()),
        }
        Ok(())
    }

    /// Grants the running instance `op` `grant` (`instance.grant`), if this guest may: what it may
    /// grant at spawn, but what an instance is given only as it starts.
    fn grant(&mut self, op: OpId, grant: &api::Grant) -> Result<(), String> {
        if let api::Grant::Sibling(sibling) = grant {
            return self.connect(op, sibling);
        }
        if matches!(
            grant,
            api::Grant::Timers | api::Grant::Files(_) | api::Grant::Process | api::Grant::Display
        ) {
            return Err(GRANTED_AS_IT_STARTS.to_owned());
        }
        let served = self.runs(op)?;
        if served.pure {
            return Err(PURE_IS_GRANTED_NOTHING.to_owned());
        }
        let mut holds = served.holds.clone();
        self.hand(grant, &mut holds)?;
        self.room(takes(served.memory, &holds), Some(op))?;
        let regrant = match grant {
            api::Grant::Net => Regrant::Net(holds.net.clone()),
            api::Grant::Audio => Regrant::Audio(holds.audio.clone()),
            api::Grant::Extension(extension) => {
                Regrant::Extension(extension.name.clone(), Some(self.give(served, extension)))
            }
            _ => Regrant::Sandbox(Some(hand_on(&holds))),
        };
        self.regrant(op, holds, regrant);
        Ok(())
    }

    /// Takes back from the running instance `op` the grant `grant` names (`instance.revoke`), if
    /// it holds it.
    fn revoke(&mut self, op: OpId, grant: &api::GrantName) -> Result<(), String> {
        if let api::GrantName::Sibling(name) = grant {
            self.part(|held| held.holder == op && held.name == *name);
            return Ok(());
        }
        let mut holds = self.runs(op)?.holds.clone();
        if let Some(regrant) = holds.let_go(grant)? {
            self.regrant(op, holds, regrant);
        }
        Ok(())
    }

    /// The instance `op`, if it runs, or why it does not.
    fn runs(&self, op: OpId) -> Result<&Served, String> {
        let served = self.instances.get(&op).ok_or("no such instance")?;
        match &served.instance {
            Ok(_) => Ok(served),
            Err(failure) => Err(failure.clone()),
        }
    }

    /// The instance `op` holds `holds` from now on, and hears of `regrant`.
    fn regrant(&mut self, op: OpId, holds: Holds, regrant: Regrant) {
        if let Some(served) = self.instances.get_mut(&op) {
            served.holds = holds;
            if let Ok(instance) = &mut served.instance {
                instance.regrant(regrant);
            }
        }
    }

    /// Has the instance `holder` hold what another serves it, as `sibling` names the two.
    fn connect(&mut self, holder: OpId, sibling: &api::SiblingGrant) -> Result<(), String> {
        let server = sibling.server;
        if holder == server {
            return Err("an instance serves another, not itself".to_owned());
        }
        for op in [holder, server] {
            let served = self.runs(op)?;
            if served.pure {
                return Err(PURE_IS_GRANTED_NOTHING.to_owned());
            }
            if self
                .siblings
                .iter()
                .any(|held| held.name == sibling.name && [held.holder, held.server].contains(&op))
            {
                return Err(format!(
                    "{} holds or serves {:?} already",
                    served.name, sibling.name
                ));
            }
        }
        let (holds, serves, piped) = pipe(&self.pipe_wake())?;
        self.tell_sibling(server, &sibling.name, Role::Serves, Change::Given(serves));
        self.tell_sibling(holder, &sibling.name, Role::Holds, Change::Given(holds));
        self.siblings.push(Sibling {
            name: sibling.name.clone(),
            holder,
            server,
            piped,
            quiet: None,
        });
        Ok(())
    }

    /// What a pipe between two instances calls as either is done with some of what crossed it: the
    /// guest hears of none of that, so it is `wake` only while someone waits for the instances to
    /// be done (`tell_who_waits`).
    #[cfg(not(target_arch = "wasm32"))]
    fn pipe_wake(&self) -> Wake {
        let (wake, waited_for) = (Arc::clone(&self.wake), Arc::clone(&self.waited_for));
        Arc::new(move || {
            if waited_for.load(std::sync::atomic::Ordering::SeqCst) {
                wake();
            }
        })
    }

    #[cfg(target_arch = "wasm32")]
    fn pipe_wake(&self) -> Wake {
        Arc::clone(&self.wake)
    }

    /// Takes back at both ends what `parts` picks of what its instances serve each other.
    fn part(&mut self, parts: impl Fn(&Sibling) -> bool) {
        for sibling in self
            .siblings
            .extract_if(.., |sibling| parts(sibling))
            .collect::<Vec<_>>()
        {
            let (sent, _) = sibling.piped.crossed(1);
            for (op, role) in [
                (sibling.holder, Role::Holds),
                (sibling.server, Role::Serves),
            ] {
                self.tell_sibling(op, &sibling.name, role, Change::TakenBack { sent });
            }
        }
    }

    /// Takes back what an instance that stopped, or that the guest let go of, held of another or
    /// served it.
    fn part_stopped(&mut self) {
        let runs =
            |op: &OpId| matches!(self.instances.get(op), Some(served) if served.instance.is_ok());
        let stopped: Vec<OpId> = self
            .siblings
            .iter()
            .flat_map(|sibling| [sibling.holder, sibling.server])
            .filter(|op| !runs(op))
            .collect();
        if !stopped.is_empty() {
            self.part(|sibling| {
                stopped.contains(&sibling.holder) || stopped.contains(&sibling.server)
            });
        }
    }

    fn tell_sibling(&mut self, op: OpId, name: &str, role: Role, change: Change<Handed>) {
        if let Some(served) = self.instances.get_mut(&op)
            && let Ok(instance) = &mut served.instance
        {
            instance.regrant(Regrant::Sibling(name.to_owned(), role, change));
        }
    }

    /// `extension`, given to the running instance `served`: one it holds already goes on, and only
    /// whether it holds the shell changes, which the host's interface follows.
    #[cfg(not(target_arch = "wasm32"))]
    fn give(&self, served: &Served, extension: &api::ExtensionGrant) -> GivenExtension {
        let interface = (self.holds.host.platform)(&extension.name, served.number, extension.shell);
        GivenExtension {
            shell: extension.shell,
            interface: match served.holds.extensions.held(&extension.name) {
                Some(_) => None,
                None => interface,
            },
        }
    }

    /// The web host offers no platform extension yet: the instance holds it, and nothing of it is
    /// offered.
    #[cfg(target_arch = "wasm32")]
    fn give(&self, _: &Served, extension: &api::ExtensionGrant) -> GivenExtension {
        GivenExtension {
            shell: extension.shell,
            interface: None,
        }
    }

    /// What the guest itself holds changed, as its spawner granted it `change` or took it back:
    /// what it no longer holds is taken from each instance it gave it to, whose own sandbox hears
    /// it in turn.
    fn regranted(&mut self, change: &be_wasm_capabilities_host::Regrant) {
        use be_wasm_capabilities_host::Regrant;
        let take = |server: &mut Self, grant: api::GrantName| {
            let ops: Vec<OpId> = server.instances.keys().copied().collect();
            for op in ops {
                let _ = server.revoke(op, &grant);
            }
        };
        match change {
            Regrant::Net(net) => {
                self.holds.net = net.as_ref().map(offered::net);
                if net.is_none() {
                    take(self, api::GrantName::Net);
                }
            }
            Regrant::Audio(audio) => {
                self.holds.audio = audio.as_ref().map(offered::audio);
                if audio.is_none() {
                    take(self, api::GrantName::Audio);
                }
            }
            // The guest's own sandbox, which is this one: made anew, or gone. What another
            // instance serves the guest, or it one, it has no way to hand on.
            Regrant::Sandbox(_) | Regrant::Sibling(..) => {}
            Regrant::Extension(name, given) => {
                let shell = given.as_ref().map(|given| given.shell);
                self.holds.extensions.set(name, shell);
                match shell {
                    None => take(self, api::GrantName::Extension(name.clone())),
                    Some(true) => {}
                    Some(false) => {
                        let without_shell = api::Grant::Extension(api::ExtensionGrant {
                            name: name.clone(),
                            shell: false,
                        });
                        let shells: Vec<OpId> = self
                            .instances
                            .iter()
                            .filter(|(_, served)| served.holds.extensions.held(name) == Some(true))
                            .map(|(op, _)| *op)
                            .collect();
                        for op in shells {
                            let _ = self.grant(op, &without_shell);
                        }
                    }
                }
            }
        }
    }

    /// Whether `op` is one of its: an instance it made, or a call it holds to answer.
    pub fn serves(&self, op: OpId) -> bool {
        self.instances.contains_key(&op)
            || self.instances.values().any(|served| {
                served
                    .next
                    .as_ref()
                    .is_some_and(|(waiting, _)| *waiting == op)
                    || served
                        .started
                        .as_ref()
                        .is_some_and(|(waiting, _)| *waiting == op)
                    || served.settling.iter().any(|(waiting, _)| *waiting == op)
                    || served.taking.iter().any(|(waiting, ..)| *waiting == op)
            })
    }

    /// The directory kept for the files grant `name`, made if need be. The name is one plain
    /// component of a path, so the directory is always one directly in the guest's own: no
    /// separator, `.` or `..`, root or drive prefix (`C:`, which `join` would put in place of the
    /// guest's directory on Windows). On the web it is a directory of the origin private file
    /// system, which the instance's files worker makes.
    fn files(&self, name: &str) -> Result<std::path::PathBuf, String> {
        let own = self.holds.files.as_ref().ok_or_else(|| not_held("files"))?;
        let mut components = std::path::Path::new(name).components();
        let plain = matches!(
            (components.next(), components.next()),
            (Some(std::path::Component::Normal(only)), None) if only == name
        );
        if !plain {
            return Err(format!("{name:?} is not a plain directory name"));
        }
        let directory = own.join(name);
        #[cfg(not(target_arch = "wasm32"))]
        std::fs::create_dir_all(&directory)
            .map_err(|error| format!("could not make {}: {error}", directory.display()))?;
        Ok(directory)
    }

    /// Takes one of the guest's calls, then answers whatever finished since as `poll` does,
    /// answering whether it answered anything, which the guest takes in only once stepped: the
    /// call itself, or a `next` asked of an instance that sent frames
    /// while the guest was not waiting, which no later `poll` answers. What a `send` carries waits
    /// for the next `poll`, which its host calls once it served all the guest's step asked
    /// (`deliver`).
    pub fn call(&mut self, call: Call, connection: &mut Connection) -> bool {
        let before = connection.outbound_len();
        if !matches!(call, Call::InstanceSend { .. }) {
            self.deliver();
        }
        match call {
            Call::Compile { reply, bytes } => match self.room((1, 0), None) {
                Err(why) => {
                    let refused: Result<ModuleId, String> = Err(why);
                    reply.send(connection, &refused);
                }
                Ok(()) => {
                    let compiling = sandbox::compile(bytes, Arc::clone(&self.wake));
                    self.compiling
                        .push((compiling, Box::new(move |value| reply.answer(value))));
                }
            },
            Call::InstanceNew {
                resource,
                module,
                config,
            } => {
                let op = resource.op();
                let served = self.spawn(op, module, config);
                self.instances.insert(op, served);
            }
            Call::InstanceSend { this, frames, .. } => {
                if let Some(served) = self.instances.get_mut(&this.op()) {
                    served.sending.extend(frames.0);
                }
                return false;
            }
            Call::InstanceStarted { this, reply } => match self.instances.get_mut(&this.op()) {
                Some(served) => {
                    let op = reply.op();
                    served.started = Some((op, Box::new(move |value| reply.answer(value))));
                }
                None => reply.fail(connection, OpError::Canceled),
            },
            Call::InstanceNext { this, reply } => match self.instances.get_mut(&this.op()) {
                Some(served) => {
                    let op = reply.op();
                    served.next = Some((op, Box::new(move |value| reply.answer(value))));
                }
                None => reply.fail(connection, OpError::Canceled),
            },
            Call::InstanceGrant { this, reply, grant } => {
                let granted = self.grant(this.op(), &grant);
                reply.send(connection, &granted);
            }
            Call::InstanceRevoke { this, reply, grant } => {
                let revoked = self.revoke(this.op(), &grant);
                reply.send(connection, &revoked);
            }
            Call::InstanceSettled { this, reply } => match self.instances.get_mut(&this.op()) {
                Some(served) => {
                    let op = reply.op();
                    served
                        .settling
                        .push((op, Box::new(move |value| reply.answer(value))));
                }
                None => reply.fail(connection, OpError::Canceled),
            },
            Call::InstanceTakenIn { this, reply } => {
                let of = |sibling: &Sibling| {
                    let ends = [sibling.holder, sibling.server];
                    ends.iter().position(|op| *op == this.op())
                };
                let crossed = self.siblings.iter().filter_map(|sibling| {
                    let end = of(sibling)?;
                    let (sent, _) = sibling.piped.crossed(end);
                    Some((sibling.piped.clone(), end, sent))
                });
                let crossed = crossed.collect();
                match self.instances.get_mut(&this.op()) {
                    Some(served) => {
                        let sent = served.instance.as_ref().map(Instance::taken_in);
                        let taking = Taking {
                            frames: sent.map_or(0, |(sent, _)| sent),
                            crossed,
                        };
                        let op = reply.op();
                        let answer = Box::new(move |value: &()| reply.answer(value));
                        served.taking.push((op, answer, taking));
                    }
                    None => reply.fail(connection, OpError::Canceled),
                }
            }
        }
        self.poll(connection);
        connection.outbound_len() > before
    }

    /// An instance of `module`, whose op is `op`, or why it could not start.
    fn spawn(
        &self,
        #[cfg_attr(target_arch = "wasm32", allow(unused_variables))] op: OpId,
        module: api::Module,
        config: api::Config,
    ) -> Served {
        #[cfg(not(target_arch = "wasm32"))]
        let number = {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        };
        let mut holds = Holds {
            // Its sleeps are counted as its own (`pending_sleeps_between_passes`).
            clock: self.holds.clock.owned_by(&config.name),
            ..Holds::nothing(Host {
                // Those it spawns are workers, which its answers from the network may reach.
                #[cfg(not(target_arch = "wasm32"))]
                recorder: None,
                ..self.holds.host.clone()
            })
        };
        let granted = config
            .grants
            .iter()
            .try_for_each(|grant| self.hand(grant, &mut holds));
        let instance = granted
            .and_then(|()| self.room(takes(config.memory_limit, &holds), None))
            .and_then(|()| self.module(module))
            .and_then(|source| {
                let extensions = match &holds.extensions {
                    Extensions::Named(held) => held.iter(),
                    Extensions::All => {
                        unreachable!("an instance holds the extensions it was granted")
                    }
                };
                #[cfg(not(target_arch = "wasm32"))]
                let extensions = extensions
                    .filter_map(|(name, shell)| {
                        let interface = (self.holds.host.platform)(name, number, *shell)?;
                        Some((name.clone(), interface))
                    })
                    .collect();
                // The web host offers no platform extension yet.
                #[cfg(target_arch = "wasm32")]
                let extensions = extensions.map(|(name, _)| name.clone()).collect();
                sandbox::spawn(
                    source,
                    sandbox::Config {
                        name: config.name.clone(),
                        memory_limit: usize::try_from(config.memory_limit).unwrap_or(usize::MAX),
                        display: holds.display.clone(),
                        #[cfg(not(target_arch = "wasm32"))]
                        clock: holds.clock.clone(),
                        grants: sandbox::Grants {
                            net: holds.net.clone(),
                            #[cfg(not(target_arch = "wasm32"))]
                            timers: holds.timers,
                            #[cfg(target_arch = "wasm32")]
                            timers: holds.timers.then(|| holds.clock.clone()),
                            audio: holds.audio.clone(),
                            files: holds.files.clone(),
                            #[cfg(not(target_arch = "wasm32"))]
                            process: holds.process.clone(),
                            sandbox: (holds.instances > 0).then(|| hand_on(&holds)),
                            extensions,
                        },
                        pure: config.pure,
                        #[cfg(not(target_arch = "wasm32"))]
                        shipped: Arc::clone(&self.holds.host.shipped),
                        #[cfg(not(target_arch = "wasm32"))]
                        recorder: self
                            .holds
                            .host
                            .recorder
                            .as_ref()
                            .map(|heard| heard.spawned(op)),
                        #[cfg(not(target_arch = "wasm32"))]
                        waited_for: Arc::clone(&self.waited_for),
                        #[cfg(target_arch = "wasm32")]
                        host: self.holds.host.clone(),
                    },
                    Arc::clone(&self.wake),
                )
            });
        Served {
            instance,
            name: config.name,
            #[cfg(not(target_arch = "wasm32"))]
            number,
            memory: config.memory_limit,
            pure: config.pure.is_some(),
            holds,
            between_passes: config.between_passes,
            sending: Vec::new(),
            received: Vec::new(),
            next: None,
            started: None,
            settling: Vec::new(),
            taking: Vec::new(),
        }
    }

    /// The sandbox is taken back from the guest (`instance.revoke`): every instance it spawned
    /// stops, its waits answered why, its resource ended `denied`, and every compile under way is
    /// answered why.
    fn taken_back(&mut self, connection: &mut Connection) {
        const WHY: &str = "the sandbox was taken back";
        for (_, answer) in std::mem::take(&mut self.compiling) {
            let (op, outcome) = answer(&Err(WHY.to_owned()));
            connection.complete(op, outcome);
        }
        for (op, served) in std::mem::take(&mut self.instances) {
            if let Some((_, next)) = served.next {
                let (op, outcome) = next(&Err(WHY.to_owned()));
                connection.complete(op, outcome);
            }
            if let Some((_, started)) = served.started {
                let (op, outcome) = started(&Err(WHY.to_owned()));
                connection.complete(op, outcome);
            }
            let taking = served.taking.into_iter().map(|(op, taken, _)| (op, taken));
            for (_, settled) in served.settling.into_iter().chain(taking) {
                let (op, outcome) = settled(&());
                connection.complete(op, outcome);
            }
            connection.complete(op, Outcome::Err(OpError::Denied));
        }
        self.siblings.clear();
    }

    /// An op the guest canceled: an instance it dropped stops, and a `next` it no longer waits for
    /// is answered as canceled. Answers whether the op was the sandbox's. An instance that stops
    /// is handed what the guest sent it first; any other op leaves that waiting (`deliver`).
    pub fn canceled(&mut self, op: OpId, connection: &mut Connection) -> bool {
        if self.instances.contains_key(&op) {
            self.deliver();
        }
        if let Some(served) = self.instances.remove(&op) {
            if let Some((next, _)) = served.next {
                connection.complete(next, Outcome::Err(OpError::Canceled));
            }
            if let Some((started, _)) = served.started {
                connection.complete(started, Outcome::Err(OpError::Canceled));
            }
            let taking = served.taking.into_iter().map(|(op, taken, _)| (op, taken));
            for (settled, _) in served.settling.into_iter().chain(taking) {
                connection.complete(settled, Outcome::Err(OpError::Canceled));
            }
            connection.complete(op, Outcome::ended());
            self.part_stopped();
            return true;
        }
        for served in self.instances.values_mut() {
            if served
                .next
                .as_ref()
                .is_some_and(|(waiting, _)| *waiting == op)
            {
                served.next = None;
                connection.complete(op, Outcome::Err(OpError::Canceled));
                return true;
            }
            if served
                .started
                .as_ref()
                .is_some_and(|(waiting, _)| *waiting == op)
            {
                served.started = None;
                connection.complete(op, Outcome::Err(OpError::Canceled));
                return true;
            }
            if let Some(at) = served
                .settling
                .iter()
                .position(|(waiting, _)| *waiting == op)
            {
                drop(served.settling.remove(at));
                connection.complete(op, Outcome::Err(OpError::Canceled));
                return true;
            }
            if let Some(at) = served
                .taking
                .iter()
                .position(|(waiting, ..)| *waiting == op)
            {
                drop(served.taking.remove(at));
                connection.complete(op, Outcome::Err(OpError::Canceled));
                return true;
            }
        }
        false
    }

    /// Whether nothing it serves has work left: no compile is under way, every instance has
    /// nothing left to do with what it was sent (`Instance::settled`), and none holds frames for
    /// the guest while it waits for them. Frames the guest is not waiting for are its to take
    /// when it asks, not work in flight.
    pub fn settled(&self) -> bool {
        self.unsettled().is_none()
    }

    /// Waits up to `timeout` for every compile under way to finish, which it answers once
    /// polled: a compile runs on a thread of its own, outside a test's rounds, so a host that
    /// steps its guests in rounds waits for it rather than racing it. False if one did not.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn finish_compiles(&self, timeout: std::time::Duration) -> bool {
        self.compiling
            .iter()
            .all(|(compile, _)| compile.wait(timeout).is_some())
    }

    /// Why it is not settled (`settled`), if it is not.
    pub fn unsettled(&self) -> Option<&'static str> {
        if !self.compiling.is_empty() {
            return Some("a compile is under way");
        }
        #[cfg(target_arch = "wasm32")]
        if !self.asked.is_empty() {
            return Some("an app has yet to answer a picture of it");
        }
        if self.siblings.iter().any(Sibling::crosses) {
            return Some("frames wait between two of its instances");
        }
        if self.holds_back() {
            return Some("an instance's frames wait for the guest that asked for them");
        }
        self.instances
            .values()
            .find_map(|served| served.instance.as_ref().ok().and_then(Instance::unsettled))
    }

    /// Whether frames the guest asked for wait for its next pass (`pass_starts`).
    pub fn holds_back(&self) -> bool {
        self.instances
            .values()
            .any(|served| served.next.is_some() && !served.received.is_empty())
    }

    /// The awaited ops open between the guest and the instances it serves (`Instance::awaited`),
    /// each saying who waits on whom, by its instance's name, and its method: work one owes the
    /// other. The instances named `held`, which a driver holds back, count as settled
    /// (`drive hold`), so theirs are left out. Those open between two instances
    /// (`Grant::Sibling`) are among them.
    pub fn awaited(&self, held: Option<&str>) -> Vec<String> {
        let name = |op| {
            let served: Option<&Served> = self.instances.get(op);
            served.map_or("", |served| served.name.as_str())
        };
        let between = self
            .siblings
            .iter()
            .map(|sibling| (name(&sibling.holder), name(&sibling.server), sibling))
            .filter(|(holder, server, _)| ![Some(*holder), Some(*server)].contains(&held))
            .flat_map(|(holder, server, sibling)| {
                sibling
                    .piped
                    .awaited()
                    .into_iter()
                    .map(move |method| format!("{holder} awaits {server}'s answer to {method}"))
            });
        self.instances
            .values()
            .filter(|served| Some(served.name.as_str()) != held)
            .flat_map(|served| {
                let name = &served.name;
                served
                    .instance
                    .as_ref()
                    .map(Instance::awaited)
                    .unwrap_or_default()
                    .into_iter()
                    .map(move |(by, method)| match by {
                        be_wasm_ops::Side::Guest => {
                            format!("{name} awaits its spawner's answer to {method}")
                        }
                        be_wasm_ops::Side::Host => {
                            format!("the spawner awaits {name}'s answer to {method}")
                        }
                    })
            })
            .chain(between)
            .collect()
    }

    /// The instances it serves whose steps have not finished (`Instance::steps_finished`), by name.
    /// Natively only: the page never waits for an instance.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn unfinished_steps(&mut self) -> Vec<String> {
        self.instances
            .values_mut()
            .filter_map(|served| {
                let unfinished = served
                    .instance
                    .as_mut()
                    .is_ok_and(|instance| !instance.steps_finished());
                unfinished.then(|| served.name.clone())
            })
            .collect()
    }

    /// Whether an instance it serves is still stepping or sent the guest frames it has yet to
    /// take in: what a host that steps the guest again in the same frame waits for, so an
    /// instance's answer to what the guest sent it reaches the guest in that frame. Natively
    /// only, as `unfinished_steps`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn owes_guest(&mut self) -> bool {
        for served in self.instances.values_mut() {
            if let Ok(instance) = &mut served.instance {
                match instance.receive() {
                    Ok(frames) => served.received.extend(frames),
                    Err(failure) => served.instance = Err(failure),
                }
            }
        }
        self.instances
            .values()
            .any(|served| !served.received.is_empty())
            || !self.unfinished_steps().is_empty()
    }

    /// Hands each instance what the guest sent it, all that one step of the guest's sent it at
    /// once: handed each `send` as it came, an instance steps for the first and again for the
    /// rest, as an app told its new size a moment before it is asked to draw at it would.
    fn deliver(&mut self) {
        for served in self.instances.values_mut() {
            let sending = std::mem::take(&mut served.sending);
            if !sending.is_empty()
                && let Ok(instance) = &mut served.instance
                && let Err(failure) = instance.send(sending)
            {
                served.instance = Err(failure);
            }
        }
    }

    /// Hands the instances what the guest sent them, and answers whatever finished since:
    /// compiles, and the frames instances sent or why they stopped. Whether it answered anything,
    /// which the guest takes in only once stepped.
    pub fn poll(&mut self, connection: &mut Connection) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        self.tell_who_waits();
        self.deliver();
        #[cfg(target_arch = "wasm32")]
        self.settle_pictures();
        let mut answered = false;
        let mut compiling = Vec::with_capacity(self.compiling.len());
        for (compile, answer) in std::mem::take(&mut self.compiling) {
            let Some(done) = compile.done() else {
                compiling.push((compile, answer));
                continue;
            };
            let id = done.map(|module| {
                let id = module.id();
                self.modules.insert(id, module);
                id
            });
            let (op, outcome) = answer(&id);
            connection.complete(op, outcome);
            answered = true;
        }
        self.compiling = compiling;
        for sibling in &mut self.siblings {
            sibling.quiet = sibling.piped.quiet();
        }
        for served in self.instances.values_mut() {
            if let Ok(instance) = &mut served.instance {
                match instance.receive() {
                    Ok(frames) => served.received.extend(frames),
                    Err(failure) => served.instance = Err(failure),
                }
            }
            // A step that presents may send no frame: nothing is waited for then.
            served.hand_on();
            if served.started.is_some()
                && let Some(started) = served.started()
                && let Some((_, answer)) = served.started.take()
            {
                let (op, outcome) = answer(&started);
                connection.complete(op, outcome);
                answered = true;
            }
            let held = self.holding && served.between_passes;
            let answer = match &served.instance {
                _ if served.next.is_none() || held => continue,
                _ if !served.received.is_empty() => Ok(Frames(within(&mut served.received))),
                Err(failure) => Err(failure.clone()),
                Ok(_) => continue,
            };
            served.hand_on();
            if let Some((_, next)) = served.next.take() {
                let (op, outcome) = next(&answer);
                connection.complete(op, outcome);
                answered = true;
            }
        }
        self.part_stopped();
        let siblings = &self.siblings;
        for (op, served) in &mut self.instances {
            let instance = &served.instance;
            let taken = served
                .taking
                .extract_if(.., |(.., taking)| taking.done(instance));
            for (_, taken, _) in taken {
                let (op, outcome) = taken(&());
                connection.complete(op, outcome);
                answered = true;
            }
            let busy = siblings
                .iter()
                .any(|sibling| [sibling.holder, sibling.server].contains(op) && sibling.crosses());
            if served.settling.is_empty() || busy || !served.settled() {
                continue;
            }
            for (_, settled) in std::mem::take(&mut served.settling) {
                let (op, outcome) = settled(&());
                connection.complete(op, outcome);
                answered = true;
            }
        }
        answered
    }
}

/// How many instances and how many bytes of memory an instance whose own memory may hold `memory`
/// bytes takes of its spawner's, holding `holds`.
fn takes(memory: u64, holds: &Holds) -> (u32, u64) {
    (
        holds.instances.saturating_add(1),
        holds.memory.saturating_add(memory),
    )
}

/// The sandbox of an instance that holds `holds`, as its host hands it on: the interface itself
/// natively, and on the web what its worker makes one of (`granted_sandbox`).
#[cfg(not(target_arch = "wasm32"))]
use granted_interface as hand_on;
#[cfg(target_arch = "wasm32")]
fn hand_on(holds: &Holds) -> Holds {
    holds.clone()
}

/// The sandbox an instance is granted (`Grant::Sandbox`), of what it holds, answered at the
/// instance's own end as its capabilities are: on its thread natively, in its worker on the web
/// (be-wasm-capabilities-shim).
pub fn granted_interface(holds: &Holds) -> be_wasm_capabilities_host::MakeInterface {
    let holds = holds.clone();
    Arc::new(move |wake| {
        Box::new(Granted {
            server: Server::new(wake, holds.clone()),
        }) as Box<dyn be_wasm_capabilities_host::Interface>
    })
}

/// The sandbox served an instance at its own end (`Grant::Sandbox`), as its capabilities are.
struct Granted {
    server: Server,
}

impl be_wasm_capabilities_host::Interface for Granted {
    fn accepts(&self, started: &be_wasm_ops::Started) -> bool {
        Call::accepts(started)
    }

    fn serves(&self, op: OpId) -> bool {
        self.server.serves(op)
    }

    fn call(&mut self, started: be_wasm_ops::Started, connection: &mut Connection) {
        if let Some(call) = Call::accept(connection, started) {
            self.server.call(call, connection);
        }
    }

    fn canceled(&mut self, op: OpId, connection: &mut Connection) {
        self.server.canceled(op, connection);
    }

    fn poll(&mut self, connection: &mut Connection) {
        self.server.poll(connection);
    }

    fn unsettled(&self) -> Option<&'static str> {
        self.server.unsettled()
    }

    fn holds(&self) -> usize {
        self.server.instances.len()
    }

    fn regranted(&mut self, regrant: &be_wasm_capabilities_host::Regrant) {
        self.server.regranted(regrant);
    }

    #[cfg(target_arch = "wasm32")]
    fn clock_held(&mut self, at: Option<f64>) {
        self.server.holds.clock = Clock::held_at(at);
        self.server.tell_clock();
    }

    fn revoked(&mut self, connection: &mut Connection) {
        self.server.taken_back(connection);
    }
}

#[cfg(test)]
mod tests;
