//! The host's half of the sandbox API (`be3:sandbox`, projects/be3/crates/be-wasm-sandbox-api): one `Server`
//! per guest that is granted it, answering its calls from `be_wasm_host::sandbox` natively and
//! from `web` in the browser, where each instance is a web worker of its own
//! (projects/be3/plans/host_as_platform_adapter.md, The sandbox API). Staged apps come from a loader the host
//! plugs in (be-host's `staged_app`), since finding them is the host's and lies above
//! be-wasm. be-wasm-root-host serves the root guest one (`Server::new`,
//! projects/be3/plans/host_as_platform_adapter.md, The root guest), and each instance the root
//! granted the sandbox is served one at its own end (`granted_interface`), which may spawn modules
//! it compiled from bytes and the staged modules its grant names (`Spawnable`): the block stack the
//! type modules, an app its workers (projects/be3/guides/adding_an_app.md, Workers).

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use be_wasm_guest_host::Wake;
#[cfg(not(target_arch = "wasm32"))]
pub use be_wasm_host::sandbox::Staged;
#[cfg(not(target_arch = "wasm32"))]
use be_wasm_host::sandbox::{self, Compiling, Instance, Module, ModuleId, Source};

use be_wasm_ops::{Connection, OpError, OpId, Outcome};
use be_wasm_sandbox_api::{embed::sandbox::Call, sandbox as api};

#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
use web as sandbox;
#[cfg(target_arch = "wasm32")]
use web::{Compiling, Instance, Module, ModuleId, Source};
#[cfg(target_arch = "wasm32")]
pub use web::{Staged, SurfaceBitmap, granted_sandbox};

/// The host's frame clock, which the sleeps of the instances granted timers fire on and their
/// monotonic clock reads (`Server::hold_clock`).
#[cfg(not(target_arch = "wasm32"))]
use be_wasm_host::Clock;
#[cfg(target_arch = "wasm32")]
use web::Clock;

/// Answers a value once it is known: a reply held until then.
type Answer<T> = Box<dyn FnOnce(&T) -> (OpId, Outcome)>;

type Frames = Result<Vec<Vec<u8>>, String>;

/// Finds a module a staged app stages, by the app's id and the module's name, or says why there
/// is none to spawn. It is `Send`, so a `Server` may move to the thread of the guest it serves.
pub type Loader = Box<dyn Fn(&str, &str) -> Result<Staged, String> + Send>;

/// The most bytes the memory of an instance may hold that an instance granted the sandbox spawned,
/// whatever it asks for.
pub const WORKER_MEMORY_LIMIT: u64 = 1 << 30;

/// The most workers and modules it compiled an instance granted the sandbox may run at once, with
/// the compiles it has under way. The type modules the block stack runs are not counted: there is
/// one for each block type, which it does not choose.
pub const WORKERS: usize = 16;

/// Why an instance granted the sandbox may not grant what it spawns anything: only the root guest
/// may so far (projects/be3/plans/host_as_platform_adapter.md, The sandbox API).
pub const GRANTS_NOTHING: &str = "an instance granted the sandbox may grant its instances nothing";

/// Why an instance granted the sandbox may not spawn a staged module of an app it names.
pub const OWN_WORKERS_ONLY: &str = "an instance granted the sandbox spawns no other app's modules";

/// The most pixels along a side of a picture offered from pixels (`Sandbox::offer_pixels`): a
/// block's thumbnail's (be-block's `THUMBNAIL_PIXELS`).
pub const MAX_PICTURE_SIDE: u32 = 384;

/// A picture off the GPU: rows of RGBA, and its width and height.
pub type Pixels = (Vec<u8>, u32, u32);

/// What a host lets the root guest grant the instances it spawns (`Server::set_capabilities`).
#[derive(Clone, Default)]
pub struct Capabilities {
    /// The network, natively as the host reaches it.
    #[cfg(not(target_arch = "wasm32"))]
    pub net: Option<std::sync::Arc<dyn be_wasm_host::capabilities::Net>>,
    /// Whether the root may grant the network, on the web the browser's as each instance's
    /// worker reaches it.
    #[cfg(target_arch = "wasm32")]
    pub net: bool,
    /// The device's sound output natively, which the root grants its apps (`grant.audio`); where
    /// there is none, their streams say they cannot open.
    #[cfg(not(target_arch = "wasm32"))]
    pub audio: Option<std::sync::Arc<dyn be_wasm_host::capabilities::Audio>>,
    /// Where the directories granted as files are kept, one per name: under the host's data
    /// directory, or on the web a directory of the origin private file system.
    pub files: Option<std::path::PathBuf>,
    /// The staged apps' type modules by the app's id, which the root guest may spawn, and an
    /// instance it grants the sandbox for them (`sandbox-grant.type-modules`, the block stack).
    pub type_modules: StagedModules,
    /// Each staged app's workers by the app's id, which that app's instance may spawn once the
    /// root grants it the sandbox for them (`sandbox-grant.workers`).
    pub workers: Arc<BTreeMap<String, StagedModules>>,
    /// Makes the interface of the platform's extension an app is granted (`grant.extension`), as
    /// its guest granted it: the host offering something of it.
    #[cfg(not(target_arch = "wasm32"))]
    pub platform: Option<Platform>,
}

/// Makes the interface of the extension `extension` for the instance `instance` (its handle, as
/// the root names it), its shell-only part too while the last argument says the instance holds
/// the shell (`extension-grant.shell`), or says why it may not have it. The guest decided what
/// the instance is granted, from its app's manifest; the host serves it. None where the host
/// offers nothing of it, which the instance is then granted nothing of. Asked again for an instance that holds it, it changes only whether
/// the instance holds the shell, and the interface it holds goes on.
#[cfg(not(target_arch = "wasm32"))]
pub type Platform = Arc<
    dyn Fn(&str, u64, bool) -> Result<Option<be_wasm_host::capabilities::MakeInterface>, String>
        + Send
        + Sync,
>;

/// The name an interface granted an instance is held and taken back by: the sandbox's, or an
/// extension's (`Regrant::Interface`).
#[cfg(not(target_arch = "wasm32"))]
fn interface_name(grant: &api::Grant) -> Option<String> {
    match grant {
        api::Grant::Sandbox(_) => Some("sandbox".to_owned()),
        api::Grant::Extension(extension) => Some(format!("extension {}", extension.name)),
        _ => None,
    }
}

/// Why timers and files are not granted to an instance that runs, nor taken back: they are its
/// clock and its WASI preopens, set up as it starts.
const GRANTED_AS_IT_STARTS: &str = "timers and files are granted as an instance starts, and stay";

/// Staged modules by name: type modules by their app's id, or an app's workers by the names its
/// manifest gives them.
pub type StagedModules = Arc<BTreeMap<String, Staged>>;

/// The staged modules an instance granted the sandbox may spawn, beside those it compiles: on the
/// web also handed to the instance's worker, which serves the sandbox there (`web::Grants`).
#[derive(Clone, Default)]
pub struct Spawnable {
    pub type_modules: StagedModules,
    /// Its own app's workers.
    pub workers: StagedModules,
}

/// Serves one guest the sandbox. Every module it compiled stays compiled, and every instance it
/// spawned runs, while the server is held.
pub struct Server {
    wake: Wake,
    apps: Loader,
    /// Whether it serves an instance the root granted the sandbox (`Server::granted`), which
    /// grants what it spawns nothing and is held to `WORKERS` and `WORKER_MEMORY_LIMIT`.
    granted: bool,
    modules: HashMap<ModuleId, Module>,
    compiling: Vec<(Compiling, Answer<Result<ModuleId, String>>)>,
    instances: BTreeMap<OpId, Served>,
    /// The device the staged apps it spawns draw on: the host's, given only to the root guest,
    /// which may spawn them before the host's window has it (`Display::pending`).
    #[cfg(not(target_arch = "wasm32"))]
    display: Option<be_wasm_host::Display>,
    /// Whether the staged apps it spawns draw, each on a device of its worker's own into the
    /// canvases the page hands it (`show`): the root guest's alone.
    #[cfg(target_arch = "wasm32")]
    display: bool,
    /// What the guest may grant the instances it spawns: nothing unless the host says.
    capabilities: Capabilities,
    /// The clock the instances it grants timers sleep on (`hold_clock`): none for a granted
    /// sandbox's, which grants nothing.
    clock: Option<Clock>,
    /// Whether what those instances send waits for the guest's next pass (`pass_starts`).
    holding: bool,
    /// What came of the pictures the guest had offered between its instances and read back, until
    /// they are taken (`take_offered`, `take_read`).
    offered: Vec<(u64, Option<[u32; 2]>)>,
    read: Vec<(u64, Option<Pixels>)>,
    /// The pictures its instances' workers have yet to answer.
    #[cfg(target_arch = "wasm32")]
    asked: Vec<web::Asked>,
}

struct Served {
    /// The instance, or why it could not start or stopped.
    instance: Result<Instance, String>,
    /// The id of the staged app it runs, for one spawned from a staged app's module.
    app: Option<String>,
    /// Whether it runs a type module, which `WORKERS` does not count.
    type_module: bool,
    /// The extensions it holds, by name, granted at spawn or since.
    #[cfg(not(target_arch = "wasm32"))]
    extensions: std::collections::BTreeSet<String>,
    /// Whether it serves the guest rather than draws for it (`config.between-passes`): what it
    /// sends the guest takes in only as a pass of the guest's starts while `holding`.
    between_passes: bool,
    received: Vec<Vec<u8>>,
    next: Option<(OpId, Answer<Frames>)>,
    /// The guest's `started`, until it started or stopped.
    started: Option<(OpId, Answer<Result<(), String>>)>,
    /// The guest's `settled` calls, until it settled (`Served::settled`).
    settling: Vec<(OpId, Answer<()>)>,
}

impl Served {
    /// What its `started` is answered now: once it started, or why it could not.
    fn started(&self) -> Option<Result<(), String>> {
        match &self.instance {
            Ok(instance) if instance.started() => Some(Ok(())),
            Ok(_) => None,
            Err(failure) => Some(Err(failure.clone())),
        }
    }

    /// Whether its `settled` is answered now: it stopped, or it has nothing left to do, its
    /// self-woken follow-up steps included (`Instance::unsettled`). Called once what it sent was
    /// taken into `received` and answered to a waiting `next`; frames left there with no `next`
    /// are not counted, so the guest asks `next` again in the step that took the last.
    fn settled(&self) -> bool {
        self.instance
            .as_ref()
            .map_or(true, |instance| instance.unsettled().is_none())
    }
}

impl Server {
    /// `wake` is called whenever a compile finishes or an instance sent frames or stopped, after
    /// which the guest's host calls `poll`. `apps` finds the staged apps the guest spawns by id.
    pub fn new(wake: Wake, apps: Loader) -> Self {
        Self {
            wake,
            apps,
            granted: false,
            modules: HashMap::new(),
            compiling: Vec::new(),
            instances: BTreeMap::new(),
            #[cfg(not(target_arch = "wasm32"))]
            display: None,
            #[cfg(target_arch = "wasm32")]
            display: false,
            capabilities: Capabilities::default(),
            clock: Some(Clock::default()),
            holding: false,
            offered: Vec::new(),
            read: Vec::new(),
            #[cfg(target_arch = "wasm32")]
            asked: Vec::new(),
        }
    }

    /// Has the instances it grants timers sleep on and read `clock`, which its spawner shares
    /// (the root guest's own, `be_wasm_root_host::Root::start`), rather than one of its own.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_clock(mut self, clock: Clock) -> Self {
        self.clock = Some(clock);
        self
    }

    /// A pass of the guest's starts: what the instances serving between passes (`config.between-passes`) sent before
    /// it is answered now, and, while `hold`, what they send from now on waits for the next
    /// pass, so which pass takes it in does not depend on how fast their threads ran. Whether it
    /// answered anything, which the guest takes in only once stepped.
    pub fn pass_starts(&mut self, hold: bool, connection: &mut Connection) -> bool {
        self.holding = false;
        let answered = self.poll(connection);
        self.holding = hold;
        answered
    }

    /// Serves an instance the root granted the sandbox: it spawns the modules it compiled and the
    /// staged modules `spawnable` holds, each with a memory of at most `WORKER_MEMORY_LIMIT` and
    /// at most `WORKERS` at once beside the type modules, and grants them nothing. What a module
    /// it compiled says to it is whatever the two agree on (projects/be3/crates/be-wasm-guest-asking).
    pub fn granted(wake: Wake, spawnable: Spawnable) -> Self {
        let Spawnable {
            type_modules,
            workers,
        } = spawnable;
        Self {
            granted: true,
            capabilities: Capabilities {
                type_modules,
                ..Capabilities::default()
            },
            clock: None,
            ..Self::new(
                wake,
                Box::new(move |app, module| {
                    if !app.is_empty() {
                        return Err(OWN_WORKERS_ONLY.to_owned());
                    }
                    workers
                        .get(module)
                        .cloned()
                        .ok_or_else(|| format!("the app stages no worker named {module:?}"))
                }),
            )
        }
    }

    /// Lets the guest grant the instances it spawns `capabilities`: the root guest's alone, since
    /// a granted sandbox's server refuses every grant.
    pub fn set_capabilities(&mut self, capabilities: Capabilities) {
        self.capabilities = capabilities;
    }

    /// Holds the clock the instances it grants timers sleep on and read as their monotonic one at
    /// `at`, the host's frame clock while it is stopped (drive's `clock stop`), so their sleeps
    /// fire only as the host moves it; `None`, while the host's clock runs, lets it follow the
    /// monotonic clock. On the web each instance's worker follows it as it hears of it.
    pub fn hold_clock(&mut self, at: Option<std::time::Instant>) {
        let Some(clock) = &mut self.clock else {
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        clock.hold(at);
        #[cfg(target_arch = "wasm32")]
        if clock.hold(at) {
            for served in self.instances.values() {
                if let Ok(instance) = &served.instance {
                    instance.hold_clock(clock);
                }
            }
        }
    }

    /// The clock the instances it grants timers sleep on, which only a granted sandbox's server,
    /// granting nothing, lacks.
    fn timers(&self) -> Result<&Clock, String> {
        self.clock.as_ref().ok_or_else(|| GRANTS_NOTHING.to_owned())
    }

    /// Has the wall clock of the instances it grants timers follow `wall`, the host's wall
    /// clock while a test pins it, else the system's (`be_wasm_host::Clock::pin_wall`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn pin_wall_clock(&mut self, wall: Option<std::time::Duration>) {
        if let Some(clock) = &self.clock {
            clock.pin_wall(wall);
        }
    }

    /// When each sleep of the instances it granted timers falls due on its clock, soonest first:
    /// while the host holds it, those only the host moving it fires.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn pending_sleeps(&self) -> Vec<std::time::Instant> {
        self.clock.as_ref().map_or_else(Vec::new, Clock::pending)
    }

    /// When each sleep of the instances that serve the guest between its passes
    /// (`config.between-passes`) falls due, soonest first, as `pending_sleeps`: what they have
    /// next to do on the clock.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn pending_sleeps_between_passes(&self) -> Vec<std::time::Instant> {
        let Some(clock) = &self.clock else {
            return Vec::new();
        };
        let mut apps: Vec<&str> = self
            .instances
            .values()
            .filter(|served| served.between_passes)
            .filter_map(|served| served.app.as_deref())
            .collect();
        apps.sort_unstable();
        apps.dedup();
        let mut due: Vec<_> = apps
            .into_iter()
            .flat_map(|app| clock.pending_of(app))
            .collect();
        due.sort_unstable();
        due
    }

    /// Gives the staged apps the guest spawns the host's device to draw on, as the root guest's
    /// children: what they present stays on it, and the guest names it only by the instance and
    /// the surface (`surface`). What an app spawns never gets one.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_display(mut self, display: be_wasm_host::Display) -> Self {
        self.display = Some(display);
        self
    }

    /// Lets the staged apps the guest spawns draw, each in its worker on a device of its own,
    /// into the canvases the page hands it (`show`), as the root guest's children: the guest
    /// names what they present only by the instance and the surface. What an app spawns never
    /// draws.
    #[cfg(target_arch = "wasm32")]
    pub fn with_display(mut self) -> Self {
        self.display = true;
        self
    }

    /// Shows on the page's canvas `id` what the instance the guest spawned with the op
    /// `instance` presents to its surface `surface`: its worker sends a picture of each present
    /// with the frames that carry it (`take_pictures`). An instance that is not a staged app
    /// with a display shows nothing.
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

    /// Offers the instance with the op `to` a copy of what the surface `surface` of the instance
    /// with the op `from` shows now, as the image `image`, which `to`'s gpu imports by that id
    /// until it is withdrawn (`withdraw`): a picture of a preview the guest shows its placer
    /// (projects/be3/guides/apps/children.md, Under a root). `take_offered` answers it by `id`,
    /// with the picture's size in pixels, or None when there is nothing to copy: no display, no
    /// such surface, or no such instance to take it.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn offer_surface(&mut self, id: u64, from: OpId, surface: u32, to: OpId, image: u64) {
        let offered = (|| {
            let (device, queue) = &self.display.as_ref()?.device()?;
            let shown = self.surface(from, surface)?;
            let target = self.instances.get(&to)?.instance.as_ref().ok()?;
            // What the surface painted, at its texture's top left: the texture may be larger.
            let copy = be_wasm_host::copy_texture(device, queue, &shown.texture, shown.size);
            let size = copy.size();
            target.offer(image, copy);
            Some([size.width, size.height])
        })();
        self.offered.push((id, offered));
    }

    /// Offers the instance with the op `to` a picture of `width` by `height` pixels, `rgba` in
    /// rows of RGBA, sRGB, as the image `image` (a block's kept thumbnail). Answers whether it
    /// was offered: not without a display or such an instance, nor for a picture more than
    /// `MAX_PICTURE_SIDE` pixels along a side.
    pub fn offer_pixels(&self, to: OpId, image: u64, rgba: &[u8], width: u32, height: u32) -> bool {
        let Some(Ok(target)) = self.instances.get(&to).map(|served| &served.instance) else {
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
                .display
                .as_ref()
                .and_then(be_wasm_host::Display::device)
            else {
                return false;
            };
            let picture = be_wasm_host::picture_of(&device, &queue, rgba, (width, height));
            target.offer(image, picture);
            true
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.display && target.offer_pixels(image, rgba, width, height)
        }
    }

    /// Reads what the surface `surface` of the instance with the op `from` shows now in the
    /// `width` by `height` pixels at its top left (what was painted on it, which may be smaller
    /// than the surface) back from the GPU: the one place a picture leaves it, to be kept (a
    /// block's thumbnail). `take_read` answers it by `id`. It waits for the copy, a few hundred
    /// pixels across. None without a display, such a surface, or a format it reads, or for a
    /// painting over `MAX_PICTURE_SIDE` along a side, which is refused, not cut down.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_surface(&mut self, id: u64, from: OpId, surface: u32, width: u32, height: u32) {
        let read = (|| {
            let (device, queue) = &self.display.as_ref()?.device()?;
            let shown = &self.surface(from, surface)?.texture;
            if width.max(height) > MAX_PICTURE_SIDE {
                return None;
            }
            let (sender, receiver) = std::sync::mpsc::channel();
            be_wasm_host::read_picture(device, queue, shown, (width, height), move |read| {
                let _ = sender.send(read);
            });
            device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
            receiver.recv().ok()?
        })();
        self.read.push((id, read));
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
        let runs = |op| matches!(self.instances.get(&op), Some(served) if served.instance.is_ok());
        let asked = match self.instances.get(&from).map(|served| &served.instance) {
            Some(Ok(instance)) if self.display && runs(to) => {
                instance.take_picture(surface, Arc::clone(&self.wake))
            }
            _ => None,
        };
        match asked {
            Some(answer) => self.asked.push(web::Asked {
                from,
                answer,
                asks: web::Asks::Offer { id, to, image },
            }),
            None => self.offered.push((id, None)),
        }
    }

    /// As natively, but the instance's worker reads it, which the page never waits for.
    #[cfg(target_arch = "wasm32")]
    pub fn read_surface(&mut self, id: u64, from: OpId, surface: u32, width: u32, height: u32) {
        let asked = match self.instances.get(&from).map(|served| &served.instance) {
            Some(Ok(instance)) if self.display && width.max(height) <= MAX_PICTURE_SIDE => {
                instance.read_picture(surface, width, height, Arc::clone(&self.wake))
            }
            _ => None,
        };
        match asked {
            Some(answer) => self.asked.push(web::Asked {
                from,
                answer,
                asks: web::Asks::Read { id },
            }),
            None => self.read.push((id, None)),
        }
    }

    /// Withdraws the image `image` offered to the instance with the op `to`, or being offered
    /// (`offer_surface`).
    #[cfg(target_arch = "wasm32")]
    pub fn withdraw(&mut self, to: OpId, image: u64) {
        let offered = &mut self.offered;
        self.asked.retain(|asked| match asked.asks {
            web::Asks::Offer {
                id,
                to: placer,
                image: offering,
            } if (placer, offering) == (to, image) => {
                offered.push((id, None));
                false
            }
            _ => true,
        });
        if let Some(Ok(target)) = self.instances.get(&to).map(|served| &served.instance) {
            target.withdraw(image);
        }
    }

    /// Takes the pictures the instances' workers answered since: hands each offered on to the
    /// instance it is for, and says none of those whose instance stopped before it answered.
    #[cfg(target_arch = "wasm32")]
    fn settle_pictures(&mut self) {
        for asked in std::mem::take(&mut self.asked) {
            let instance = |op| match self.instances.get(&op).map(|served| &served.instance) {
                Some(Ok(instance)) => Some(instance),
                _ => None,
            };
            let answer = asked.answer.take();
            if answer.is_none() && instance(asked.from).is_some() {
                self.asked.push(asked);
                continue;
            }
            match asked.asks {
                web::Asks::Offer { id, to, image } => {
                    let offered = answer
                        .and_then(|bitmap| instance(to)?.offer_bitmap(image, &bitmap));
                    self.offered.push((id, offered));
                }
                web::Asks::Read { id } => {
                    self.read.push((id, answer.as_ref().and_then(web::pixels)));
                }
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
    pub fn take_read(&mut self) -> Vec<(u64, Option<Pixels>)> {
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

    /// The id of the staged app the instance the guest spawned with the op `instance` runs,
    /// while it runs: none for one spawned from a module the guest compiled, one that could not
    /// start or stopped, or one the guest let go of.
    pub fn app_of(&self, instance: OpId) -> Option<&str> {
        let served = self.instances.get(&instance)?;
        served.instance.as_ref().ok()?;
        served.app.as_deref()
    }

    /// The staged apps its running instances run, each once, in order.
    pub fn apps(&self) -> Vec<String> {
        let mut apps: Vec<String> = self
            .instances
            .keys()
            .filter_map(|instance| self.app_of(*instance).map(str::to_owned))
            .collect();
        apps.sort();
        apps.dedup();
        apps
    }

    /// How many steps each staged app's instances finished since last asked, and the longest
    /// one's wall time, by app (`Instance::take_stepped`): the frames `drive frames` counts for
    /// each app, as be-host's runtimes count their own.
    pub fn take_steps(&mut self) -> Vec<(String, u64, std::time::Duration)> {
        let mut steps: BTreeMap<String, (u64, std::time::Duration)> = BTreeMap::new();
        for served in self.instances.values_mut() {
            let (Some(app), Ok(instance)) = (&served.app, &mut served.instance) else {
                continue;
            };
            let (count, longest) = instance.take_stepped();
            if count == 0 {
                continue;
            }
            let held = steps.entry(app.clone()).or_default();
            held.0 += count;
            held.1 = held.1.max(longest);
        }
        steps
            .into_iter()
            .map(|(app, (count, longest))| (app, count, longest))
            .collect()
    }

    /// Whether an instance granted the sandbox, if this server serves one, may run one more worker
    /// or module it compiled. Its compiles under way count too, as each takes a thread of its own.
    /// The modules it compiled are not bounded: they stay until it stops, as all plugins are
    /// trusted for now.
    fn room(&self) -> Result<(), String> {
        if !self.granted {
            return Ok(());
        }
        let running = self
            .instances
            .values()
            .filter(|served| served.instance.is_ok() && !served.type_module)
            .count();
        match running + self.compiling.len() < WORKERS {
            true => Ok(()),
            false => Err(format!(
                "an app may run at most {WORKERS} instances and compiles at once"
            )),
        }
    }

    /// A staged app's type module, if this guest may spawn it.
    fn type_module(&self, app: &str, seed: [u8; 32]) -> Result<Source, String> {
        let staged = self
            .capabilities
            .type_modules
            .get(app)
            .cloned()
            .ok_or_else(|| format!("this guest may spawn no type module of {app}'s"))?;
        Ok(Source::Pure { staged, seed })
    }

    /// What `asked` grants an instance, if this guest may grant it: an instance granted the
    /// sandbox may grant nothing, and the root only what its host lets it (`set_capabilities`).
    fn grants(
        &self,
        asked: Vec<api::Grant>,
        app: Option<&str>,
        instance: OpId,
    ) -> Result<sandbox::Grants, String> {
        if asked.is_empty() {
            return Ok(sandbox::Grants::default());
        }
        if self.granted {
            return Err(GRANTS_NOTHING.to_owned());
        }
        let mut grants = sandbox::Grants::default();
        for grant in asked {
            match grant {
                api::Grant::Net => grants.net = Some(self.net()?),
                // Where the host has no output its streams say they cannot open.
                #[cfg(not(target_arch = "wasm32"))]
                api::Grant::Audio => {
                    grants.audio = Some(self.capabilities.audio.clone().unwrap_or_else(|| {
                        Arc::new(be_wasm_host::capabilities::NoOutput)
                            as Arc<dyn be_wasm_host::capabilities::Audio>
                    }))
                }
                #[cfg(target_arch = "wasm32")]
                api::Grant::Audio => grants.audio = true,
                // Natively a staged app's sleeps are counted as its own (`pending_sleeps_between_passes`).
                #[cfg(not(target_arch = "wasm32"))]
                api::Grant::Timers => {
                    let clock = self.timers()?;
                    grants.timers = Some(match app {
                        Some(app) => clock.owned_by(app),
                        None => clock.clone(),
                    });
                }
                #[cfg(target_arch = "wasm32")]
                api::Grant::Timers => grants.timers = Some(self.timers()?.clone()),
                #[cfg(not(target_arch = "wasm32"))]
                api::Grant::Sandbox(which) => grants.interfaces.push((
                    "sandbox".to_owned(),
                    granted_interface(self.spawnable(which, app)?),
                )),
                // Served in the instance's worker, which is handed the staged modules it may spawn
                // (projects/be3/decisions/a_web_instances_capabilities_are_served_in_its_worker.md).
                #[cfg(target_arch = "wasm32")]
                api::Grant::Sandbox(which) => {
                    grants.sandbox = Some(self.spawnable(which, app)?);
                }
                api::Grant::Files(name) => grants.files = Some(self.files(&name)?),
                api::Grant::Extension(extension) => {
                    app.ok_or("only a staged app's module is granted an extension")?;
                    // One its host offers nothing of is granted as nothing: the app runs without
                    // it, its calls of it refused as not offered.
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(interface) =
                        self.extension(&extension.name, instance, extension.shell)?
                    {
                        grants
                            .interfaces
                            .push((format!("extension {}", extension.name), interface));
                    }
                    // The web host offers no platform extension yet.
                    #[cfg(target_arch = "wasm32")]
                    let _ = (extension, instance);
                }
            }
        }
        Ok(grants)
    }

    /// The staged modules the sandbox granted an instance of `app` for `which` may spawn.
    fn spawnable(&self, which: api::SandboxGrant, app: Option<&str>) -> Result<Spawnable, String> {
        Ok(match which {
            api::SandboxGrant::TypeModules => Spawnable {
                type_modules: Arc::clone(&self.capabilities.type_modules),
                ..Spawnable::default()
            },
            api::SandboxGrant::Workers => Spawnable {
                workers: self
                    .capabilities
                    .workers
                    .get(app.ok_or("only a staged app has workers")?)
                    .cloned()
                    .unwrap_or_default(),
                ..Spawnable::default()
            },
        })
    }

    /// The interface of the platform's extension `name` for an instance of `app`, as the host
    /// makes it (`Capabilities::platform`).
    #[cfg(not(target_arch = "wasm32"))]
    fn extension(
        &self,
        name: &str,
        instance: OpId,
        shell: bool,
    ) -> Result<Option<be_wasm_host::capabilities::MakeInterface>, String> {
        let platform = self
            .capabilities
            .platform
            .as_ref()
            .ok_or_else(|| "this host lets its guest grant no extension".to_owned())?;
        platform(name, instance, shell)
    }

    /// Grants the running instance `op` `grant` (`instance.grant`), or takes it back
    /// (`instance.revoke`), if this guest may: what it may grant at spawn, but timers and files,
    /// which its WASI is given as it starts.
    #[cfg(not(target_arch = "wasm32"))]
    fn regrant(&mut self, op: OpId, grant: api::Grant, given: bool) -> Result<(), String> {
        use be_wasm_host::capabilities::Regrant;
        if self.granted {
            return Err(GRANTS_NOTHING.to_owned());
        }
        let app = self
            .instances
            .get(&op)
            .ok_or("no such instance")?
            .app
            .clone();
        let regrant = match (&grant, given) {
            (api::Grant::Timers | api::Grant::Files(_), _) => {
                return Err(GRANTED_AS_IT_STARTS.to_owned());
            }
            (api::Grant::Net, true) => Regrant::Net(Some(self.net()?)),
            (api::Grant::Net, false) => Regrant::Net(None),
            (api::Grant::Audio, true) => {
                Regrant::Audio(Some(self.capabilities.audio.clone().unwrap_or_else(|| {
                    Arc::new(be_wasm_host::capabilities::NoOutput)
                        as Arc<dyn be_wasm_host::capabilities::Audio>
                })))
            }
            (api::Grant::Audio, false) => Regrant::Audio(None),
            (api::Grant::Sandbox(which), true) => Regrant::Interface(
                "sandbox".to_owned(),
                Some(granted_interface(self.spawnable(*which, app.as_deref())?)),
            ),
            (api::Grant::Extension(extension), true) => {
                app.ok_or("only a staged app's module is granted an extension")?;
                let name = interface_name(&grant).expect("an extension's interface has a name");
                let held = self
                    .instances
                    .get(&op)
                    .is_some_and(|served| served.extensions.contains(&extension.name));
                let made = self.extension(&extension.name, op, extension.shell)?;
                if held {
                    // Held already: only whether it holds the shell changed, which the host's
                    // interface follows; its watches go on.
                    return Ok(());
                }
                if let Some(served) = self.instances.get_mut(&op) {
                    served.extensions.insert(extension.name.clone());
                }
                Regrant::Interface(name, made)
            }
            (api::Grant::Sandbox(_) | api::Grant::Extension(_), false) => {
                if let (api::Grant::Extension(extension), Some(served)) =
                    (&grant, self.instances.get_mut(&op))
                {
                    served.extensions.remove(&extension.name);
                }
                Regrant::Interface(
                    interface_name(&grant).expect("an interface's grant has a name"),
                    None,
                )
            }
        };
        match self
            .instances
            .get_mut(&op)
            .map(|served| &mut served.instance)
        {
            Some(Ok(instance)) => {
                instance.regrant(regrant);
                Ok(())
            }
            Some(Err(failure)) => Err(failure.clone()),
            None => Err("no such instance".to_owned()),
        }
    }

    /// On the web, told to the instance's worker, whose capabilities serve it there
    /// (projects/be3/decisions/a_web_instances_capabilities_are_served_in_its_worker.md).
    #[cfg(target_arch = "wasm32")]
    fn regrant(&mut self, op: OpId, grant: api::Grant, given: bool) -> Result<(), String> {
        use web::Regrant;
        if self.granted {
            return Err(GRANTS_NOTHING.to_owned());
        }
        let regrant = match (&grant, given) {
            (api::Grant::Timers | api::Grant::Files(_), _) => {
                return Err(GRANTED_AS_IT_STARTS.to_owned());
            }
            (api::Grant::Net, true) => {
                self.net()?;
                Regrant::Net(true)
            }
            (api::Grant::Net, false) => Regrant::Net(false),
            (api::Grant::Audio, given) => Regrant::Audio(given),
            (api::Grant::Sandbox(which), true) => {
                let app = self
                    .instances
                    .get(&op)
                    .and_then(|served| served.app.as_deref());
                Regrant::Sandbox(Some(self.spawnable(*which, app)?))
            }
            (api::Grant::Sandbox(_), false) => Regrant::Sandbox(None),
            // The web host offers no platform extension yet: granted as nothing, as at spawn.
            (api::Grant::Extension(_), _) => return Ok(()),
        };
        match self
            .instances
            .get_mut(&op)
            .map(|served| &mut served.instance)
        {
            Some(Ok(instance)) => {
                instance.regrant(regrant);
                Ok(())
            }
            Some(Err(failure)) => Err(failure.clone()),
            None => Err("no such instance".to_owned()),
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
            })
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn net(&self) -> Result<std::sync::Arc<dyn be_wasm_host::capabilities::Net>, String> {
        self.capabilities
            .net
            .clone()
            .ok_or_else(|| "this host lets its guest grant no network".to_owned())
    }

    #[cfg(target_arch = "wasm32")]
    fn net(&self) -> Result<(), String> {
        self.capabilities
            .net
            .then_some(())
            .ok_or_else(|| "this host lets its guest grant no network".to_owned())
    }

    /// The directory kept for the files grant `name`, made if need be. The name is one plain
    /// component of a path, so the directory is always one directly under the host's: no
    /// separator, `.` or `..`, root or drive prefix (`C:`, which `join` would put in place of the
    /// host's directory on Windows). On the web it is a directory of the origin private file
    /// system, which the instance's files worker makes.
    fn files(&self, name: &str) -> Result<std::path::PathBuf, String> {
        let root = self
            .capabilities
            .files
            .as_ref()
            .ok_or_else(|| "this host lets its guest grant no files".to_owned())?;
        let mut components = std::path::Path::new(name).components();
        let plain = matches!(
            (components.next(), components.next()),
            (Some(std::path::Component::Normal(only)), None) if only == name
        );
        if !plain {
            return Err(format!("{name:?} is not a plain directory name"));
        }
        let directory = root.join(name);
        #[cfg(not(target_arch = "wasm32"))]
        std::fs::create_dir_all(&directory)
            .map_err(|error| format!("could not make {}: {error}", directory.display()))?;
        Ok(directory)
    }

    /// Takes one of the guest's calls, then answers whatever finished since as `poll` does,
    /// answering whether it answered anything so, which the guest takes in only once stepped:
    /// a `next` asked of an instance that sent frames while the guest was not waiting is
    /// answered here, not by a later `poll`.
    pub fn call(&mut self, call: Call, connection: &mut Connection) -> bool {
        match call {
            Call::Compile { reply, bytes } => match self.room() {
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
                source,
                config,
            } => {
                let app = match &source {
                    api::Source::App(staged) => Some(staged.app.clone()),
                    api::Source::Module(_) | api::Source::TypeModule(_) => None,
                };
                let type_module = matches!(source, api::Source::TypeModule(_));
                let source = match source {
                    api::Source::TypeModule(api::TypeModule { app, seed }) => {
                        self.type_module(&app, seed)
                    }
                    api::Source::Module(api::FromBytes { module, seed }) => self
                        .room()
                        .and_then(|()| {
                            self.modules.get(&module).cloned().ok_or_else(|| {
                                "this guest compiled no module with that id".to_owned()
                            })
                        })
                        .map(|module| Source::Module { module, seed }),
                    api::Source::App(staged) => self
                        .room()
                        .and_then(|()| (self.apps)(&staged.app, &staged.module))
                        .map(Source::App),
                };
                let memory_limit = match self.granted {
                    true => config.memory_limit.min(WORKER_MEMORY_LIMIT),
                    false => config.memory_limit,
                };
                #[cfg(not(target_arch = "wasm32"))]
                let extensions = held_extensions(&config.grants);
                let grants = self.grants(config.grants, app.as_deref(), resource.op());
                let instance = source.and_then(|source| {
                    let grants = grants?;
                    sandbox::spawn(
                        source,
                        sandbox::Config {
                            name: config.name,
                            memory_limit: usize::try_from(memory_limit).unwrap_or(usize::MAX),
                            #[cfg(not(target_arch = "wasm32"))]
                            display: self.display.clone(),
                            #[cfg(target_arch = "wasm32")]
                            display: self.display,
                            grants,
                        },
                        Arc::clone(&self.wake),
                    )
                });
                self.instances.insert(
                    resource.op(),
                    Served {
                        instance,
                        app,
                        type_module,
                        #[cfg(not(target_arch = "wasm32"))]
                        extensions,
                        between_passes: config.between_passes,
                        received: Vec::new(),
                        next: None,
                        started: None,
                        settling: Vec::new(),
                    },
                );
            }
            Call::InstanceSend {
                this,
                reply,
                frames,
            } => {
                if let Some(served) = self.instances.get_mut(&this.op())
                    && let Ok(instance) = &mut served.instance
                    && let Err(failure) = instance.send(frames)
                {
                    served.instance = Err(failure);
                }
                reply.send(connection, &());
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
                let granted = self.regrant(this.op(), grant, true);
                reply.send(connection, &granted);
            }
            Call::InstanceRevoke { this, reply, grant } => {
                let revoked = self.regrant(this.op(), grant, false);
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
        }
        self.poll(connection)
    }

    /// The sandbox is taken back from the guest (`instance.revoke`): every instance it spawned
    /// stops, its waits answered why, its resource ended `denied`, and every compile under way is
    /// answered why.
    fn taken_back(&mut self, connection: &mut Connection) -> Vec<OpId> {
        const WHY: &str = "the sandbox was taken back";
        let ended: Vec<OpId> = self.instances.keys().copied().collect();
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
            for (_, settled) in served.settling {
                let (op, outcome) = settled(&());
                connection.complete(op, outcome);
            }
            connection.complete(op, Outcome::Err(OpError::Denied));
        }
        ended
    }

    /// An op the guest canceled: an instance it dropped stops, and a `next` it no longer waits for
    /// is answered as canceled. Answers whether the op was the sandbox's.
    pub fn canceled(&mut self, op: OpId, connection: &mut Connection) -> bool {
        if let Some(served) = self.instances.remove(&op) {
            if let Some((next, _)) = served.next {
                connection.complete(next, Outcome::Err(OpError::Canceled));
            }
            if let Some((started, _)) = served.started {
                connection.complete(started, Outcome::Err(OpError::Canceled));
            }
            for (settled, _) in served.settling {
                connection.complete(settled, Outcome::Err(OpError::Canceled));
            }
            connection.complete(op, Outcome::ended());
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
        self.instances.values().find_map(|served| {
            if served.next.is_some() && !served.received.is_empty() {
                return Some("an instance's frames wait for the guest that asked for them");
            }
            served.instance.as_ref().ok().and_then(Instance::unsettled)
        })
    }

    /// The awaited ops open between the guest and the instances it serves (`Instance::awaited`),
    /// each saying who waits on whom, by its instance's staged app's id, and its method: work one
    /// owes the other. The instances of `held`, a staged app a driver holds back, count as
    /// settled (`drive hold`), so theirs are left out.
    pub fn awaited(&self, held: Option<&str>) -> Vec<String> {
        self.instances
            .values()
            .filter(|served| held.is_none() || served.app.as_deref() != held)
            .flat_map(|served| {
                let name = served.app.as_deref().unwrap_or("a module from bytes");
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
            .collect()
    }

    /// The instances it serves whose steps have not finished (`Instance::steps_finished`), named
    /// by their staged app's id. Natively only: the page never waits for an instance.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn unfinished_steps(&mut self) -> Vec<String> {
        self.instances
            .values_mut()
            .filter_map(|served| {
                let unfinished = served
                    .instance
                    .as_mut()
                    .is_ok_and(|instance| !instance.steps_finished());
                unfinished.then(|| {
                    served
                        .app
                        .clone()
                        .unwrap_or_else(|| "a module from bytes".to_owned())
                })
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

    /// Answers whatever finished since: compiles, and the frames instances sent or why they
    /// stopped. Whether it answered anything, which the guest takes in only once stepped.
    pub fn poll(&mut self, connection: &mut Connection) -> bool {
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
        for served in self.instances.values_mut() {
            if let Ok(instance) = &mut served.instance {
                match instance.receive() {
                    Ok(frames) => served.received.extend(frames),
                    Err(failure) => served.instance = Err(failure),
                }
            }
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
                _ if !served.received.is_empty() => Ok(std::mem::take(&mut served.received)),
                Err(failure) => Err(failure.clone()),
                Ok(_) => continue,
            };
            if let Some((_, next)) = served.next.take() {
                let (op, outcome) = next(&answer);
                connection.complete(op, outcome);
                answered = true;
            }
        }
        for served in self.instances.values_mut() {
            if served.settling.is_empty() || !served.settled() {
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

/// The extensions `grants` names, by name.
#[cfg(not(target_arch = "wasm32"))]
fn held_extensions(grants: &[api::Grant]) -> std::collections::BTreeSet<String> {
    grants
        .iter()
        .filter_map(|grant| match grant {
            api::Grant::Extension(extension) => Some(extension.name.clone()),
            _ => None,
        })
        .collect()
}

/// The sandbox an instance is granted (`grant.sandbox`), spawning the modules it compiles and the
/// staged ones `spawnable` holds (`Server::granted`), answered at the instance's own end as its
/// capabilities are: on its thread natively, in its worker on the web (be-wasm-capabilities-shim).
pub fn granted_interface(spawnable: Spawnable) -> be_wasm_capabilities_host::MakeInterface {
    Arc::new(move |wake| {
        Box::new(Granted {
            server: Server::granted(wake, spawnable.clone()),
        }) as Box<dyn be_wasm_capabilities_host::Interface>
    })
}

/// The sandbox served an instance at its own end (`grant.sandbox`), as its capabilities are.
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

    fn revoked(&mut self, connection: &mut Connection) -> Vec<OpId> {
        self.server.taken_back(connection)
    }
}

#[cfg(test)]
mod tests;
