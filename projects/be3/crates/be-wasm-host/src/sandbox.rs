//! The sandbox (projects/be3/plans/host_as_platform_adapter.md, The sandbox API): instances, each on a thread
//! and isolate of its own, talking to their spawner by frames over a `be_wasm_guest_host::Channel`.
//! An instance runs a module (`Source`): one its spawner compiled from bytes, or one shipped with
//! the host, read by its path. Either is linked against the libraries it names and given WASI, as
//! an app is, or, for a pure guest (`Config::pure`), given only the transport and the few WASI
//! calls a pure guest makes. Given a display (`Config::display`), it draws on the host's device,
//! and what it presents stays there, named to the spawner only by the instance and the surface
//! (`Instance::surface`). Without one it has no gpu, which a worker does not need, since it sends
//! what it made back as bytes (projects/be3/guides/apps/runtime.md, Backends).
//!
//! A module from bytes never reaches the code cache (cache.rs): it is compiled anew in each
//! process and freed once nothing holds it. A stopped instance's thread is reaped lazily by the
//! thread that dropped it (`be_wasm_guest_host::thread::wait_for_workers`), and nothing waits for
//! it at exit.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{Arc, Condvar, LazyLock, Mutex, Weak, atomic::AtomicBool},
    time::Duration,
};

use be_wasm_guest_host::{Deadline, Presents, Wake, Worker, thread::Threaded};

pub use crate::capabilities::Grants;
use crate::{
    App, Clock, Host, Imports, PresentedTexture, Presenting, Stored,
    capabilities::{Capable, Granted},
    engine,
    tape::Heard,
};

/// A module, by the SHA-256 of the bytes it was compiled from.
pub type ModuleId = [u8; 32];

/// A compiled module, which any number of instances run without compiling it again.
#[derive(Clone)]
pub struct Module {
    id: ModuleId,
    pub(crate) compiled: engine::Module,
    /// Why it may not run as a pure guest, if it may not (`engine::check_pure`).
    impure: Option<Arc<str>>,
}

impl Module {
    pub fn id(&self) -> ModuleId {
        self.id
    }
}

/// Every module compiled and still held, so the same bytes compile once.
static COMPILED: LazyLock<Mutex<HashMap<ModuleId, Kept>>> = LazyLock::new(Mutex::default);

/// A module compiled and still held, and why it may not run as a pure guest, if it may not.
type Kept = (Weak<engine::Compiled>, Option<Arc<str>>);

/// A compile under way, which finishes on a thread of its own.
pub struct Compiling {
    slot: Arc<Slot>,
}

struct Slot {
    done: Mutex<Option<Result<Module, String>>>,
    finished: Condvar,
    wake: Wake,
}

impl Slot {
    fn finish(&self, outcome: Result<Module, String>) {
        *self.done.lock().unwrap_or_else(|held| held.into_inner()) = Some(outcome);
        self.finished.notify_all();
        (self.wake)();
    }
}

impl Compiling {
    /// The module, or why the bytes are no module, once compiled.
    pub fn done(&self) -> Option<Result<Module, String>> {
        self.slot
            .done
            .lock()
            .unwrap_or_else(|held| held.into_inner())
            .clone()
    }

    /// Waits up to `timeout` for the compile to finish. Only a host thread that may block calls
    /// this; a guest's never does.
    pub fn wait(&self, timeout: Duration) -> Option<Result<Module, String>> {
        let done = self
            .slot
            .done
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        let (done, _) = self
            .slot
            .finished
            .wait_timeout_while(done, timeout, |done| done.is_none())
            .unwrap_or_else(|held| held.into_inner());
        done.clone()
    }
}

/// Compiles a module from `bytes` on a thread of its own, or finds it compiled already, and calls
/// `wake` once it is done.
pub fn compile(bytes: Vec<u8>, wake: Wake) -> Compiling {
    let id = be_wasm_dylink::sha256(&bytes);
    let slot = Arc::new(Slot {
        done: Mutex::new(None),
        finished: Condvar::new(),
        wake,
    });
    if let Some(module) = compiled(id) {
        slot.finish(Ok(module));
        return Compiling { slot };
    }
    let finishing = Arc::clone(&slot);
    let started = std::thread::Builder::new()
        .name("wasm compile".to_owned())
        .spawn(move || {
            be_wasm_thread_priority::normal();
            // A panic compiling bad bytes (in V8's glue or dylink) is this compile's failure,
            // not the host's crash, and its waiters hear it rather than waiting on forever.
            let compiled = be_wasm_panic::contain(|| compile_now(id, bytes))
                .unwrap_or_else(|panic| Err(format!("the module's compile panicked: {panic}")));
            finishing.finish(compiled);
        });
    if let Err(error) = started {
        slot.finish(Err(format!(
            "the module's compile could not start: {error}"
        )));
    }
    Compiling { slot }
}

fn compiled(id: ModuleId) -> Option<Module> {
    let held = COMPILED.lock().unwrap_or_else(|held| held.into_inner());
    let (compiled, impure) = held.get(&id)?;
    Some(Module {
        id,
        compiled: compiled.upgrade()?,
        impure: impure.clone(),
    })
}

fn compile_now(id: ModuleId, bytes: Vec<u8>) -> Result<Module, String> {
    let bytes = crate::source(bytes)?;
    let impure = engine::check_pure(&bytes).err().map(Arc::from);
    let (bytes, _) = be_wasm_dylink::importing_memory(&bytes)?;
    let engine::Isolate {
        shared: isolate,
        context,
        exhausted,
    } = engine::isolate();
    let made = {
        let mut locker = isolate.lock();
        engine::limit_stack(&locker);
        v8::scope!(let scope, &mut *locker);
        let local = v8::Local::new(scope, &context);
        let scope = &mut v8::ContextScope::new(scope, local);
        engine::compile_uncached(scope, &bytes)
    };
    drop(context);
    drop(isolate);
    drop(exhausted);
    let compiled = made?;
    let mut held = COMPILED.lock().unwrap_or_else(|held| held.into_inner());
    held.retain(|_, (module, _)| module.strong_count() > 0);
    // Two compiles of the same bytes may have raced: the first one kept is the one shared.
    let compiled = match held.get(&id).and_then(|(module, _)| module.upgrade()) {
        Some(kept) => kept,
        None => {
            held.insert(id, (Arc::downgrade(&compiled), impure.clone()));
            compiled
        }
    };
    Ok(Module {
        id,
        compiled,
        impure,
    })
}

/// How an instance runs.
pub struct Config {
    /// Its thread's name, which logs and the host's reports show.
    pub name: String,
    /// The most bytes its memory may hold.
    pub memory_limit: usize,
    /// The device it draws on: the host's, so what it presents never leaves the GPU. None gives
    /// it no display, so its gpu calls fail. A pure guest never has one.
    pub display: Option<crate::Display>,
    /// What it may do beside its frames (capabilities.rs): nothing for a pure guest.
    pub grants: Grants,
    /// Its host's clock, which its WASI clocks read (`Host::with_clock`), and which it
    /// sleeps on if granted timers.
    pub clock: Clock,
    /// Runs it as a pure guest (projects/be3/guides/app_libraries.md, Pure guests), its
    /// randomness drawn from this seed (`Host::with_seed`), which its spawner chooses.
    pub pure: Option<[u8; 32]>,
    /// Reads the files shipped with the host: a shipped module (`Source::Shipped`), and the
    /// libraries any module links, by its hash.
    pub shipped: Open,
    /// What gives it its tape, if anything does (`Host::with_recorder`).
    pub recorder: Option<Heard>,
    /// Whether its spawner waits for it to be done, which the spawner changes as it likes. While
    /// it does, it wakes it as it is done with what it was sent and as the work of the interfaces
    /// it was granted begins or ends (`Instance::unsettled`); otherwise only for what it sends, or
    /// once frames wait for a step of its to end. A spawner that begins to wait calls `receive`
    /// next, as it may have ended already.
    pub waited_for: Arc<AtomicBool>,
}

/// The module an instance runs.
#[derive(Clone)]
pub enum Source {
    /// One compiled from bytes.
    Compiled(Module),
    /// One shipped with the host, by its path (`Config::shipped`).
    Shipped(String),
}

/// Reads a file shipped with the host by its path: a module, or a library
/// (`library_file_name`).
pub type Open = Arc<dyn Fn(&str) -> Result<Stored, String> + Send + Sync>;

impl Source {
    fn load(self, host: &Host, shipped: &Open) -> Result<App, String> {
        match self {
            Self::Shipped(path) => host.load_from(&path, |name| shipped(name)),
            Self::Compiled(module) => match module.impure {
                Some(why) if host.is_pure() => Err(why.to_string()),
                _ => host.load_compiled(module.id, module.compiled, |name| shipped(name)),
            },
        }
    }
}

const NO_DISPLAY: &str = "an instance spawned with no display draws nothing";

/// Why a pure guest is granted nothing: it has no clock and no files, its runs come out alike
/// from one seed, and what else it may do its spawner serves it over its frames.
pub const PURE_IS_GRANTED_NOTHING: &str = "a pure guest is granted nothing";

/// An instance of a source on a thread and isolate of its own. Dropping it stops it, even
/// mid-step, by terminating its isolate.
pub struct Instance {
    worker: Worker<Threaded<PresentedTexture>>,
    /// Why it stopped, once it did.
    failure: Option<String>,
    /// What the interfaces it was granted are doing (`capabilities::Interface`).
    granted: Granted,
    /// What its grants change by while it runs (`regrant`).
    regrants: crate::capabilities::Regrants,
    /// What each of its surfaces shows: the texture it presented last, until it lets the surface
    /// go and its host no longer keeps it (`retain`).
    presented: BTreeMap<u32, PresentedTexture>,
    /// What it presented that is yet to show (`show_heard`).
    presents: Presents<PresentedTexture>,
    /// The surfaces it let go of whose texture stays until its host says whether it keeps them
    /// (`retain`).
    released: BTreeSet<u32>,
    /// Whether its host keeps what surfaces it let go of showed (`retain`): until it says so,
    /// they go as it lets go of them.
    holding: bool,
    /// The textures offered to it (`offer`), which its gpu imports by id (`import-texture`).
    imports: Imports,
}

/// Starts an instance of `source`, which calls `wake` whenever it has sent frames or stopped. One
/// that cannot be read or linked starts, and stops at once saying why.
pub fn spawn(source: Source, config: Config, wake: Wake) -> Result<Instance, String> {
    let waiting = Arc::new(AtomicBool::new(false));
    let grants = config.grants;
    let shipped = config.shipped;
    let draws = config.display.is_some();
    let host = match config.pure {
        Some(_) if !grants.is_empty() => return Err(PURE_IS_GRANTED_NOTHING.to_owned()),
        Some(seed) => Host::pure()?.with_seed(seed),
        None => match config.display {
            Some(display) => Host::drawing(display)?,
            None => Host::on_demand(|| Err(NO_DISPLAY.to_owned()))?,
        },
    };
    let host = match &grants.files {
        Some(directory) => host.with_files(directory.clone()),
        None => host,
    };
    let host = host.with_process(grants.process.clone());
    // Only the stack has either: what it reads of files or the network may be a credential, which
    // no one can tell from what else it reads. What an app is given is told by its frames.
    let recorder = (config.recorder).filter(|_| grants.files.is_none() && grants.net.is_none());
    let pure = config.pure.is_some();
    let clock = config.clock;
    let host = host.with_clock(clock.clone()).with_recorder(recorder);
    let granted = Granted::default();
    let interfaces = Arc::clone(&granted);
    let waited_for = Arc::clone(&config.waited_for);
    let regrants = crate::capabilities::Regrants::default();
    let regranting = regrants.clone();
    let imports = host.imports();
    let channel = host.with_memory_limit(config.memory_limit).spawn(
        config.name,
        move |host| {
            // A frame waits on what draws in it.
            if !draws {
                be_wasm_thread_priority::normal();
            }
            let guest = source.load(host, &shipped)?;
            Ok(Capable::new(
                Presenting(guest),
                pure,
                grants,
                clock,
                (interfaces, waited_for),
                regranting,
            ))
        },
        wake,
        Arc::clone(&waiting),
    )?;
    Ok(Instance {
        worker: Worker::new(channel, waiting).waited_for(config.waited_for),
        failure: None,
        granted,
        regrants,
        presented: BTreeMap::new(),
        presents: Presents::default(),
        released: BTreeSet::new(),
        holding: false,
        imports,
    })
}

impl Instance {
    /// The steps it finished since last asked.
    pub fn take_stepped(&mut self) -> be_wasm_guest_host::Steps {
        self.worker.take_stepped()
    }

    /// Whether it started: its module is loaded and linked, and it steps from now on, as its
    /// latest `receive` heard.
    pub fn started(&self) -> bool {
        self.worker.ready()
    }

    /// Whether it has nothing left to do with what it was sent and nothing it sent waits to be
    /// taken (`receive`): no frames wait for it to start or for a step, no step on them is in
    /// flight, and the interfaces it was granted have no work left (`Interface::unsettled`: an
    /// instance it spawned through its sandbox, as of its latest step). One that stopped has
    /// only what it sent before it stopped left.
    pub fn settled(&self) -> bool {
        self.unsettled().is_none()
    }

    /// Why it is not settled (`settled`), if it is not.
    pub fn unsettled(&self) -> Option<&'static str> {
        self.untaken().or_else(|| {
            let running = self.failure.is_none();
            running.then(|| self.interfaces().unsettled).flatten()
        })
    }

    /// How many frames it was sent, and how many of them a step has ended on.
    pub fn taken_in(&self) -> (u64, u64) {
        (self.worker.queued(), self.worker.taken_in())
    }

    /// Why it has yet to take in all it was sent, or its spawner all it sent, if so: `unsettled`
    /// but for the work of the interfaces it was granted, which may go on for as long as it runs.
    pub fn untaken(&self) -> Option<&'static str> {
        if self.worker.has_received() {
            return Some("it sent frames no one took");
        }
        if self.failure.is_some() {
            return None;
        }
        if self.worker.starting_with_frames() {
            return Some("frames wait for it to start");
        }
        self.worker.unsettled()
    }

    /// The awaited ops open between it and its spawner, by method (`Worker::awaited`).
    pub fn awaited(&self) -> Vec<(be_wasm_ops::Side, String)> {
        // One that stopped owes nothing more, as `unsettled` says.
        if self.failure.is_some() {
            return Vec::new();
        }
        self.worker.awaited()
    }

    /// Whether its steps have finished, having heard what its worker finished since: none is in
    /// flight, steps it woke itself for included (its step right after a layout), and no frames
    /// wait for one, or it stopped. What a host whose clock is stopped waits for before its next
    /// frame, as be-host's runtime waits for its own apps (a backend's `steps_finished`), so which
    /// frame takes in what the instance did does not depend on how fast its thread ran. Not what
    /// it sent, which the next frame takes.
    pub fn steps_finished(&mut self) -> bool {
        if self.failure.is_none() {
            self.failure = self.worker.poll();
        }
        self.failure.is_some() || self.worker.idle()
    }

    /// How many resources the interfaces it was granted hold for it, as of its latest step:
    /// instances it spawned through its sandbox.
    pub fn granted_holds(&self) -> usize {
        self.interfaces().holds
    }

    fn interfaces(&self) -> std::sync::MutexGuard<'_, crate::capabilities::Interfaces> {
        self.granted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Grants the running instance `regrant`, or takes it back (`Serving::regrant`), at its next
    /// step, which this asks for: frames sent after it are taken in after it.
    pub fn regrant(&mut self, regrant: crate::capabilities::Regrant) {
        self.worker.barrier();
        self.regrants.push(self.worker.queued(), regrant);
    }

    /// Queues `frames` for the instance, which is stepped with them as soon as it is free.
    pub fn send(&mut self, frames: Vec<Vec<u8>>) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        self.failure = self.worker.queue(frames);
        self.failure.clone().map_or(Ok(()), Err)
    }

    /// The frames the instance sent since the last call, or, once it sent nothing more, why it
    /// stopped.
    pub fn receive(&mut self) -> Result<Vec<Vec<u8>>, String> {
        if self.failure.is_none() {
            self.failure = self.worker.poll();
        }
        // What it let go of shows still until a host that keeps such surfaces says whether it
        // keeps it; for any other it goes now.
        for surface in self.worker.take_released() {
            match self.holding {
                true if self.presented.contains_key(&surface) || self.presents.holds(surface) => {
                    self.released.insert(surface);
                }
                _ => {
                    self.presented.remove(&surface);
                    self.presents.forget(surface);
                }
            }
        }
        if let Some((presented, _)) = self.worker.take_presented() {
            for presented in &presented {
                self.released.remove(&presented.surface);
            }
            self.presents.came(presented);
        }
        let received = self.worker.take_received();
        match &self.failure {
            Some(failure) if received.is_empty() => Err(failure.clone()),
            _ => Ok(received),
        }
    }

    /// Keeps the textures of the surfaces it let go of that `keeps` holds, and lets go of the
    /// rest: a host keeps what a surface its frame still names showed (a root's layer list, which
    /// names the last frame of a view hidden while its app draws it anew), as be-host keeps the
    /// last frames of its own views (projects/be3/guides/apps/runtime.md, Layout and present commits). A host
    /// that calls it calls it after each frame it draws: from then on a surface let go of shows
    /// what it did until the next call, where for a host that never calls it, it goes at once.
    pub fn retain(&mut self, keeps: impl Fn(u32) -> bool) {
        self.holding = true;
        let (presented, presents) = (&mut self.presented, &mut self.presents);
        self.released.retain(|surface| {
            let kept = keeps(*surface);
            if !kept {
                presented.remove(surface);
                presents.forget(*surface);
            }
            kept
        });
    }

    /// What the instance's surface `surface` shows: the texture it presented last that its host
    /// heard of (`show_heard`), on the device its display gave it, or None if it never presented
    /// that surface, or let it go and its host no longer keeps it (`retain`).
    pub fn surface(&self, surface: u32) -> Option<&PresentedTexture> {
        self.presented.get(&surface)
    }

    /// Whether what its surface `surface` shows is not its latest: it presented again since, and
    /// its host did not hear of that yet, or it let the surface go and its host keeps it.
    pub fn is_behind(&self, surface: u32) -> bool {
        self.presents.holds(surface) || self.released.contains(&surface)
    }

    /// All the frames `receive` answered so far were handed to who names its surfaces.
    pub fn handed_on(&mut self) {
        self.presents.handed_on();
    }

    /// Its surfaces show what it presented with the frames handed on, now that they were heard.
    pub fn show_heard(&mut self) {
        for presented in self.presents.take_heard() {
            self.presented.insert(presented.surface, presented);
        }
    }

    /// Offers it `texture` as the image `image`, which its gpu imports by that id
    /// (`import-texture`) until it is withdrawn: a picture of another instance's surface its
    /// spawner shows it (a preview, projects/be3/guides/apps/children.md).
    pub fn offer(&self, image: u64, texture: wgpu::Texture) {
        self.imports
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(image, texture);
    }

    /// Withdraws the image `image` offered to it: a texture it imported already stays its own.
    pub fn withdraw(&self, image: u64) {
        self.imports
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&image);
    }

    /// Waits until the instance sends a frame or `deadline` passes, and answers what it sent:
    /// nothing if the deadline passed first. Only a host thread that may block calls this.
    pub fn wait(&mut self, deadline: Deadline) -> Result<Vec<Vec<u8>>, String> {
        loop {
            let received = self.receive()?;
            if !received.is_empty() {
                return Ok(received);
            }
            match self.worker.wait(deadline) {
                Ok(true) => {}
                Ok(false) => return Ok(Vec::new()),
                Err(failure) => {
                    self.failure = Some(failure);
                }
            }
        }
    }
}
