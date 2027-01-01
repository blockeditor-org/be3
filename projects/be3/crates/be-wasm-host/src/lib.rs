//! The host every wasm guest runs on: apps (with the gpu and WASI), pure guests (type modules:
//! transport only, and a memory cap) and their libraries, on V8 (projects/be3/decisions/guests_run_on_v8.md).
//! Each guest is single-threaded (projects/be3/decisions/guests_are_single_threaded.md) and has an isolate of
//! its own; modules are compiled once and shared between isolates; the gpu and transport imports
//! are fast-API calls where memories stay put (gpu.rs).

mod cache;
pub mod capabilities;
mod clock;
mod display;
mod dylink;
pub(crate) mod engine;
mod free_space;
mod gauge;
mod gpu;
mod harness;
mod instance;
mod interrupt;
mod kept_pipelines;
mod owing;
mod process;
pub mod sandbox;
mod state;
pub mod tape;
mod thread_time;
mod wake;
mod wasi;

#[cfg(test)]
mod tests;

use std::{
    collections::{HashMap, HashSet},
    convert::Infallible,
    mem::ManuallyDrop,
    path::{Path, PathBuf},
    ptr::NonNull,
    sync::{Arc, Mutex, atomic::AtomicBool},
    time::Duration,
};

use be_wasm_guest_host::{
    Produced, StepTime, Wake as HostWake,
    canonical::exports::program,
    thread::{self, Runnable, Spawn, Threaded},
};

use be_wasm_gpu_host::Gpu;

use dylink::Program;
use engine::{Kind, Module};
use instance::{Answers, Role};
use interrupt::Interrupt;
use state::{Device, Memory};
use tape::{Call, Heard, Loading, Tape};
use wake::Wake;
use wasi::Wasi;

use be_wasm_dylink::LIBRARY_IMPORTS;
pub use be_wasm_dylink::library_file_name;
pub use be_wasm_gpu_host::Imports;
pub use cache::{CodeKept, cache_code_in, code_kept, persist, rest_cache};
pub use clock::Clock;
pub use display::Display;
use display::Drawn;
pub use engine::keep_compiled;
pub use free_space::free_space;
pub use gauge::memories;
pub use interrupt::Interrupter;
pub use kept_pipelines::{PipelinesKept, PipelinesMade};
pub use process::Process;
use state::Connect;
pub use state::State;
pub use thread_time::{thread_core, thread_time};
pub use wasi::{Disk, take_disk};

const INTERRUPTED: &str = "the app was stopped while it ran";

const CONSTRUCTORS: &str = "__wasm_call_ctors";

const INITIALIZE: &str = "_initialize";

const MEMORY: &str = "memory";

pub const MEMORY_LIMIT: usize = 1 << 30;

type Libraries = Arc<Mutex<HashMap<String, Module>>>;

#[derive(Clone)]
pub struct Host {
    libraries: Libraries,
    devices: Devices,
    imports: Imports,
    interrupt: Arc<Interrupt>,
    flavor: Flavor,
    memory_limit: Option<usize>,
    /// What the pure guests it loads draw their randomness from (`with_seed`).
    seed: [u8; 32],
    /// What the app it spawns draws its randomness from in a test's rounds (`paced_seed`).
    paced_seed: Option<[u8; 32]>,
    name: Option<String>,
    /// A directory an app it loads gets preopened as `/data` (`with_files`).
    files: Option<PathBuf>,
    /// The process an app it loads is run as (`with_process`).
    process: Option<Process>,
    /// The clock the clocks of an app it loads read (`with_clock`).
    clock: Clock,
    /// What gives the apps it loads their tapes (`with_recorder`).
    recorder: Option<Heard>,
}

/// The number the next app takes (`App::epoch`).
static EPOCHS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[derive(Clone)]
enum Devices {
    Given(Drawn),
    Awaited(Connect),
    OnDemand(Connect),
    None,
}

/// What an app named `name` draws its randomness from in a test's rounds; none outside them,
/// where it draws the system's.
fn paced_seed(name: &str) -> Option<[u8; 32]> {
    be_wasm_guest_host::thread::pacer().map(|pacer| pacer.seed(name))
}

impl Devices {
    fn open(&self, imports: &Imports, paced: bool) -> Device {
        match self {
            Self::Given(drawn) => Device::Ready(Box::new({
                let mut gpu = drawn.clone().gpu(imports);
                if paced {
                    gpu.pace();
                }
                gpu
            })),
            Self::Awaited(connect) => Device::Unconnected {
                connect: Arc::clone(connect),
                wakes: false,
            },
            Self::OnDemand(connect) => Device::Unconnected {
                connect: Arc::clone(connect),
                wakes: true,
            },
            Self::None => Device::Unavailable("a pure guest has no gpu".to_owned()),
        }
    }
}

impl Host {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Result<Self, String> {
        Self::with(Devices::Given(Drawn::on(device, queue)), Flavor::App)
    }

    /// A host whose apps draw on `display`: at once if it is connected, else once an app
    /// reaches the gpu, which waits on its own thread until it is.
    pub fn drawing(display: Display) -> Result<Self, String> {
        match display.drawn() {
            Some(drawn) => Self::with(Devices::Given(drawn), Flavor::App),
            None => Self::with(
                Devices::Awaited(Arc::new(move || display.wait())),
                Flavor::App,
            ),
        }
    }

    pub fn on_demand(
        connect: impl Fn() -> Result<(wgpu::Device, wgpu::Queue), String> + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let connect = move || connect().map(|(device, queue)| Drawn::on(device, queue));
        Self::with(Devices::OnDemand(Arc::new(connect)), Flavor::App)
    }

    pub fn pure() -> Result<Self, String> {
        Self::with(Devices::None, Flavor::Pure)
    }

    fn with(devices: Devices, flavor: Flavor) -> Result<Self, String> {
        engine::initialize();
        Ok(Self {
            interrupt: Interrupt::new(),
            libraries: libraries(flavor),
            devices,
            imports: Imports::default(),
            flavor,
            memory_limit: (flavor == Flavor::Pure).then_some(MEMORY_LIMIT),
            seed: [0; 32],
            paced_seed: None,
            name: None,
            files: None,
            process: None,
            clock: Clock::default(),
            recorder: None,
        })
    }

    /// Preopens `directory` as `/data` to the apps this host loads: an instance its spawner
    /// granted files (`capabilities::Grants::files`). A pure guest gets none.
    pub fn with_files(mut self, directory: PathBuf) -> Self {
        self.files = Some(directory);
        self
    }

    /// Gives the apps this host loads `process`, the host's own, as theirs: an instance its
    /// spawner granted it (`capabilities::Grants::process`). A pure guest gets none.
    pub fn with_process(mut self, process: Option<Process>) -> Self {
        self.process = process;
        self
    }

    /// Has the apps this host loads read their monotonic clock, and the wall clock while it is
    /// pinned, from `clock`, their host's, rather than one that follows the system's. A pure guest
    /// reads its own.
    pub fn with_clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    /// Has the apps this host loads heard by `recorder`, or played by it. A pure guest never is.
    pub fn with_recorder(mut self, recorder: Option<Heard>) -> Self {
        self.recorder = recorder;
        self
    }

    /// Gives the pure guests this host loads the host's `device` to draw on, as an app draws:
    /// what they present stays on it, and the host reads it by surface (`App::surface`). Only
    /// the root guest is given one (projects/be3/plans/host_as_platform_adapter.md, The layer list).
    pub fn with_display(mut self, device: wgpu::Device, queue: wgpu::Queue) -> Self {
        self.devices = Devices::Given(Drawn::on(device, queue));
        self
    }

    /// Seeds the randomness of the pure guests this host loads (be-wasm-pure-wasi's
    /// `random_get`), which is the zero seed's unless given.
    pub fn with_seed(mut self, seed: [u8; 32]) -> Self {
        self.seed = seed;
        self
    }

    pub fn with_memory_limit(mut self, bytes: usize) -> Self {
        self.memory_limit = Some(bytes);
        self
    }

    pub fn imports(&self) -> Imports {
        Arc::clone(&self.imports)
    }

    pub fn interrupter(&self) -> Interrupter {
        Interrupter::new(&self.interrupt)
    }

    pub fn spawn<R: Runnable + 'static>(
        mut self,
        name: String,
        load: impl FnOnce(&Host) -> Result<R, String> + Send + 'static,
        wake: HostWake,
        waiting: Arc<AtomicBool>,
    ) -> Result<Threaded<R::Presented>, String> {
        let interrupter = self.interrupter();
        // Asked on the spawner's thread, so its order is the spawner's.
        if self.flavor == Flavor::App {
            self.paced_seed = paced_seed(&name);
        }
        self.name = Some(name.clone());
        thread::spawn(
            Spawn {
                name,
                wake,
                waiting,
                interrupt: Box::new(move || interrupter.interrupt()),
            },
            move || load(&self),
        )
    }

    pub fn load(&self, path: &Path) -> Result<App, String> {
        let directory = path.parent().unwrap_or(Path::new("."));
        let entry = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("{} names no module", path.display()))?;
        self.load_from(entry, |name| Stored::file(directory.join(name)))
    }

    pub fn load_from(
        &self,
        entry: &str,
        read: impl Fn(&str) -> Result<Stored, String>,
    ) -> Result<App, String> {
        self.load_beside(Code::Bytes(read(entry)?.into_bytes()?), &read)
    }

    /// Loads a module compiled already, reading the libraries it names by their file names
    /// (`library_file_name`), as `load_from` reads them.
    pub(crate) fn load_compiled(
        &self,
        id: sandbox::ModuleId,
        module: Module,
        read: impl Fn(&str) -> Result<Stored, String>,
    ) -> Result<App, String> {
        self.load_beside(Code::Compiled(id, module), &read)
    }

    fn load_beside(
        &self,
        code: Code,
        read: &dyn Fn(&str) -> Result<Stored, String>,
    ) -> Result<App, String> {
        App::new(
            self,
            code,
            &Beside {
                library: &|identity| read(&library_file_name(identity))?.into_bytes(),
                // Without it the libraries keep what this module imports alone, and no other
                // module shares their compile.
                imported: &|| {
                    read(LIBRARY_IMPORTS)
                        .and_then(Stored::into_bytes)
                        .unwrap_or_else(|error| {
                            eprintln!("be-wasm-host: {LIBRARY_IMPORTS} could not be read: {error}");
                            Vec::new()
                        })
                },
            },
        )
    }

    pub(crate) fn is_pure(&self) -> bool {
        self.flavor == Flavor::Pure
    }

    pub fn load_bytes(&self, bytes: &[u8]) -> Result<App, String> {
        self.load_bytes_with_libraries(bytes, |identity| {
            Err(format!(
                "the app needs the library {identity}, and none was given"
            ))
        })
    }

    pub fn load_bytes_with_libraries(
        &self,
        bytes: &[u8],
        library: impl Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<App, String> {
        App::new(
            self,
            Code::Bytes(bytes.to_vec()),
            &Beside {
                library: &library,
                imported: &Vec::new,
            },
        )
    }

    /// The program `app` is, with each library it is linked against compiled once for every
    /// isolate of the host's flavor.
    fn program(
        &self,
        scope: &mut v8::PinScope<'_, '_>,
        app: Module,
        beside: &Beside<'_>,
    ) -> Result<Program, String> {
        let Some(plan) = dylink::planned(&app.shape) else {
            // A standalone app has its own table.
            if app
                .shape
                .imports
                .iter()
                .any(|import| import.kind == engine::Kind::Table)
            {
                return Err(
                    "the app is linked to libraries but has no link plan, which its build adds \
                     (be-tool-package's `plan`)"
                        .to_owned(),
                );
            }
            return Ok(Program::Whole(app));
        };
        let identities = plan.libraries.clone();
        // Each library's shape, and its bytes when this load read them: a library is kept by its
        // shape alone, and read again only to be trimmed for a set of exports no load needed yet.
        let mut sources = Vec::with_capacity(identities.len());
        for identity in &identities {
            sources.push(self.source(identity, beside.library)?);
        }
        // Each library keeps the exports a module above it imports (engine::trimmed): every module
        // shipped beside it (LIBRARY_IMPORTS), so that they share one compile of it, and this one.
        let imported = (beside.imported)();
        let mut kept: HashSet<String> = String::from_utf8_lossy(&imported)
            .lines()
            .map(str::to_owned)
            .collect();
        kept.extend(app.shape.imports.iter().map(|import| import.name.clone()));
        let mut trimmed = Vec::with_capacity(identities.len());
        for index in (0..identities.len()).rev() {
            // A library's own imports too: dylink resolves its GOT.func and GOT.mem entries
            // against its own exports first.
            kept.extend(
                sources[index]
                    .0
                    .imports
                    .iter()
                    .map(|import| import.name.clone()),
            );
            let mut names: Vec<&str> = kept.iter().map(String::as_str).collect();
            names.sort_unstable();
            let key = format!(
                "{}:{}",
                identities[index],
                be_wasm_dylink::identity(names.join("\n").as_bytes())
            );
            let cached = self
                .libraries
                .lock()
                .map_err(|_| "the library cache was poisoned".to_owned())?
                .contains_key(&key);
            let bytes = match cached {
                true => Ok(Vec::new()),
                false => match sources[index].1.take() {
                    Some(bytes) => Ok(bytes),
                    None => read_library(&identities[index], beside.library),
                }
                .and_then(|bytes| engine::trimmed(&bytes, |name| kept.contains(name))),
            };
            trimmed.push((key, bytes));
        }
        trimmed.reverse();
        let mut modules = Vec::with_capacity(identities.len() + 1);
        for (identity, (key, bytes)) in identities.iter().zip(trimmed) {
            let mut libraries = self
                .libraries
                .lock()
                .map_err(|_| "the library cache was poisoned".to_owned())?;
            let module = match libraries.get(&key) {
                Some(module) => Arc::clone(module),
                None => {
                    let module = bytes
                        .and_then(|bytes| engine::compile(scope, &bytes, &key))
                        .map_err(|error| {
                            format!("the library {identity} could not be loaded: {error}")
                        })?;
                    libraries.insert(key, Arc::clone(&module));
                    module
                }
            };
            modules.push(module);
        }
        modules.push(app);
        Ok(Program::Linked(modules.into()))
    }
}

impl Host {
    /// The library `identity`'s shape, with its bytes when this call read them: the shapes are
    /// kept for the life of the process, as every load of an app linking the library reads
    /// its imports, but not its bytes, which only a library trimmed afresh needs
    /// (`read_library`).
    fn source(
        &self,
        identity: &str,
        library: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<(Arc<engine::Shape>, Option<Vec<u8>>), String> {
        // A cache local to `source`: each library's identity with its shape.
        static SHAPES: Mutex<Vec<(String, Arc<engine::Shape>)>> = Mutex::new(Vec::new());
        let mut shapes = SHAPES.lock().unwrap_or_else(|held| held.into_inner());
        if let Some((_, found)) = shapes.iter().find(|(known, _)| known == identity) {
            return Ok((Arc::clone(found), None));
        }
        let bytes = read_library(identity, library)?;
        let shape = Arc::new(
            engine::Shape::read(&bytes)
                .map_err(|error| format!("the library {identity} could not be loaded: {error}"))?,
        );
        shapes.push((identity.to_owned(), Arc::clone(&shape)));
        Ok((shape, Some(bytes)))
    }
}

/// What a module links that is not in it.
pub(crate) struct Beside<'a> {
    /// Reads a library by its identity.
    pub(crate) library: &'a dyn Fn(&str) -> Result<Vec<u8>, String>,
    /// Reads `LIBRARY_IMPORTS`, for a module that links any: empty where there is none.
    pub(crate) imported: &'a dyn Fn() -> Vec<u8>,
}

/// The library `identity`'s bytes, read with `library` and checked.
fn read_library(
    identity: &str,
    library: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    library(identity)
        .and_then(|bytes| {
            cache::check_library(&bytes, identity)?;
            source(bytes)
        })
        .map_err(|error| format!("the library {identity} could not be loaded: {error}"))
}

/// A module's bytes as V8 takes them. The tests write their guests as text.
fn source(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    #[cfg(test)]
    return wat::parse_bytes(&bytes)
        .map(|bytes| bytes.into_owned())
        .map_err(|error| format!("the module is not valid: {error}"));
    #[cfg(not(test))]
    Ok(bytes)
}

/// Refuses a guest that would have a second thread: one whose modules share a memory or ask for
/// threads (`wasi.thread-spawn`), since a guest is single-threaded
/// (projects/be3/decisions/guests_are_single_threaded.md).
fn single_threaded(program: &Program) -> Result<(), String> {
    const SINGLE: &str =
        "a guest is single-threaded (projects/be3/decisions/guests_are_single_threaded.md)";
    for module in program.modules() {
        if module.shape.shared {
            return Err(format!("the app has a shared memory, and {SINGLE}"));
        }
        if module
            .shape
            .imports
            .iter()
            .any(|import| import.module == "wasi" && import.name == "thread-spawn")
        {
            return Err(format!("the app asks to start threads, and {SINGLE}"));
        }
    }
    Ok(())
}

/// An instance's state, its exports and the memory it was given (`Running::memory`).
type Made = (
    NonNull<State>,
    v8::Global<v8::Object>,
    Option<v8::Global<v8::Object>>,
);

/// A guest instantiated on an isolate of its own, which an App runs and a test run runs
/// (harness.rs).
pub(crate) struct Running {
    isolate: ManuallyDrop<v8::SharedIsolate>,
    /// Kept until after the isolate, whose heap watch reaches it.
    exhausted: Arc<engine::Exhausted>,
    context: ManuallyDrop<v8::Global<v8::Context>>,
    exports: ManuallyDrop<v8::Global<v8::Object>>,
    /// The memory it was given, if it imports one rather than exporting its own.
    memory: ManuallyDrop<Option<v8::Global<v8::Object>>>,
    /// The exports called so far, by name: an instance's never change, and one is called for each
    /// step.
    called: ManuallyDrop<Vec<(&'static str, v8::Global<v8::Function>)>>,
    /// Owned here, freed after the isolate; the isolate's host functions reach it
    /// (state::state_of), so it is never borrowed across a call into the guest.
    state: NonNull<State>,
    /// The modules it is made of: what V8 optimises of them is kept while they run (cache.rs), and
    /// a trap's functions are named from them (`engine::named`).
    modules: Vec<Module>,
}

// the State and the isolate's handles move with the guest, and only the thread that
// holds it reaches them.
// unsafe(send-sync)
unsafe impl Send for Running {}

/// What a guest is given beside what its host gives every guest.
pub(crate) struct Setup {
    pub(crate) wasi: Arc<Wasi>,
    /// Whether a whole module's `_initialize` or constructors run once it is instantiated (a
    /// command's `_start` runs them itself).
    pub(crate) initialize: bool,
    pub(crate) tape: Option<Box<dyn Tape>>,
    /// The memory it goes on with (`Tape::resumes`).
    pub(crate) resumes: Option<Vec<u8>>,
}

/// What a guest runs: a module's bytes, or a module the sandbox compiled, by its id (sandbox.rs).
pub(crate) enum Code {
    Bytes(Vec<u8>),
    Compiled(sandbox::ModuleId, Module),
}

impl Running {
    pub(crate) fn new(
        host: &Host,
        code: Code,
        beside: &Beside<'_>,
        wake: &Arc<Wake>,
        setup: Setup,
    ) -> Result<Self, String> {
        if host.interrupt.interrupted() {
            return Err(INTERRUPTED.to_owned());
        }
        let engine::Isolate {
            shared: isolate,
            context,
            exhausted,
        } = engine::isolate();
        let mut modules = Vec::new();
        let made = {
            let mut locker = isolate.lock();
            engine::limit_stack(&locker);
            v8::scope!(let scope, &mut *locker);
            let local = v8::Local::new(scope, &context);
            let scope = &mut v8::ContextScope::new(scope, local);
            v8::tc_scope!(let caught, scope);
            let made = Self::make(
                caught,
                host,
                &isolate,
                code,
                beside,
                wake,
                setup,
                &mut modules,
            );
            made.map_err(|error| match caught.has_caught() {
                true => {
                    let thrown = crate::engine::thrown!(caught);
                    format!("{error}: {}", engine::named(&thrown, &modules))
                }
                false => error,
            })
        };
        match made {
            Ok((state, exports, memory)) => Ok(Self {
                isolate: ManuallyDrop::new(isolate),
                exhausted,
                context: ManuallyDrop::new(context),
                exports: ManuallyDrop::new(exports),
                memory: ManuallyDrop::new(memory),
                called: ManuallyDrop::default(),
                state,
                modules,
            }),
            Err(error) => {
                drop(context);
                drop(isolate);
                Err(error)
            }
        }
    }

    fn make(
        scope: &mut v8::PinScope<'_, '_>,
        host: &Host,
        isolate: &v8::SharedIsolate,
        code: Code,
        beside: &Beside<'_>,
        wake: &Arc<Wake>,
        setup: Setup,
        modules: &mut Vec<Module>,
    ) -> Result<Made, String> {
        let app = match code {
            Code::Bytes(bytes) => {
                let bytes = source(bytes)?;
                let bytes = match (host.flavor, host.memory_limit) {
                    (Flavor::Pure, limit) => engine::pure(&bytes, limit)?,
                    (_, Some(limit)) => engine::limited(bytes, limit)?,
                    (_, None) => bytes,
                };
                engine::compile(scope, &bytes, "")?
            }
            Code::Compiled(_, module) => module,
        };
        let program = host.program(scope, app, beside)?;
        modules.extend(program.modules().iter().map(Arc::clone));
        single_threaded(&program)?;
        let cap = host.memory_limit.map(engine::pages);
        let declared = match program.first().shape.memory_import() {
            Some(engine::Import {
                kind: Kind::Memory(declared),
                ..
            }) => Some(declared.clone()),
            _ => None,
        };
        let memory = match &declared {
            Some(declared) => {
                let maximum = match cap {
                    Some(cap) => Some(engine::capped_maximum(declared, cap)?),
                    None => declared.maximum,
                };
                Some(engine::memory(scope, declared.initial, maximum)?)
            }
            None => None,
        };
        if matches!(program, Program::Linked(_)) && memory.is_none() {
            return Err("the root library does not import its memory".to_owned());
        }
        let handle = Arc::new(isolate.thread_safe_handle());
        host.interrupt.watch(&handle);
        let state = State {
            memory: match memory {
                Some(memory) => Memory::of(scope, memory),
                None => Memory::None,
            },
            // An app loaded in a test's rounds (`be_wasm_guest_host::thread::paced`) hears its
            // gpu's completions at its next poll, whenever they finished, and none wakes it, so
            // its steps come only from its spawner.
            device: host
                .devices
                .open(&host.imports, be_wasm_guest_host::thread::pacer().is_some()),
            paced: be_wasm_guest_host::thread::pacer().is_some(),
            imports: Arc::clone(&host.imports),
            error: None,
            fatal: None,
            panicked: None,
            handles: Default::default(),
            owed: None,
            realloc: None,
            reallocating: false,
            inbox: Default::default(),
            outbox: Vec::new(),
            interrupt: Arc::clone(&host.interrupt),
            wake: Arc::clone(wake),
            wasi: setup.wasi,
            gpu_time: Duration::ZERO,
            submit_time: Duration::ZERO,
            isolate: handle,
            tape: setup.tape,
        };
        let state = NonNull::from(Box::leak(Box::new(state)));
        let made = Self::instantiate(scope, host, &program, memory, state, setup.initialize);
        let made = made.and_then(|exports| {
            // the instance is made, and nothing of the guest runs.
            // unsafe(memory)
            Self::resume(
                scope,
                unsafe { state.as_ref() },
                setup.resumes,
                memory,
                exports,
            )?;
            Ok(exports)
        });
        match made {
            Ok(exports) => Ok((
                state,
                v8::Global::new(scope, exports),
                memory.map(|memory| v8::Global::new(scope, memory)),
            )),
            Err(error) => {
                // nothing the failed instance holds runs again.
                // unsafe(memory)
                drop(unsafe { Box::from_raw(state.as_ptr()) });
                Err(error)
            }
        }
    }

    fn instantiate<'s>(
        scope: &mut v8::PinScope<'s, '_>,
        host: &Host,
        program: &Program,
        memory: Option<v8::Local<'s, v8::Object>>,
        state: NonNull<State>,
        initialize_whole: bool,
    ) -> Result<v8::Local<'s, v8::Object>, String> {
        let pure = host.flavor == Flavor::Pure;
        let role = match pure {
            true => Role::Pure {
                gpu: !matches!(host.devices, Devices::None),
            },
            false => Role::App,
        };
        // A memory the module exports is known only once it is instantiated, and stays put as
        // one the host makes does.
        let fast = engine::memories_stay_put();
        let data = v8::External::new(scope, state.as_ptr().cast()).into();
        let answers = Answers {
            defined: instance::host_functions(scope, data, role, fast, program.modules())?,
            memory,
            pure,
        };
        let first = instance::instantiate_answered(scope, program.first(), &answers)?;
        let realloc = instance::function(scope, first, engine::REALLOC)
            .map(|realloc| v8::Global::new(scope, realloc));
        // as above; the instance's start function, which may run the guest, has returned.
        // unsafe(memory)
        unsafe { state.as_ptr().as_mut_unchecked() }.realloc = realloc;
        match program {
            Program::Whole(_) => {
                // as above.
                // unsafe(memory)
                let state = unsafe { &mut *state.as_ptr() };
                if let Memory::None = state.memory
                    && let Some(own) =
                        engine::get(scope, first, MEMORY).and_then(|memory| memory.to_object(scope))
                {
                    state.memory = Memory::of(scope, own);
                }
                if initialize_whole {
                    initialize(scope, first)?;
                }
                Ok(first)
            }
            Program::Linked(modules) => {
                let memory = memory.ok_or("the root library does not import its memory")?;
                initialize(scope, first)?;
                let plan = modules
                    .last()
                    .and_then(|app| dylink::planned(&app.shape))
                    .ok_or("the app holds no plan of its link")?;
                let linked = dylink::place(scope, plan, first, memory)?;
                dylink::link(scope, &answers, modules, &linked, first)
            }
        }
    }

    /// Has the guest go on with the memory its tape held, if it did.
    fn resume(
        scope: &mut v8::PinScope<'_, '_>,
        state: &State,
        held: Option<Vec<u8>>,
        memory: Option<v8::Local<'_, v8::Object>>,
        exports: v8::Local<'_, v8::Object>,
    ) -> Result<(), String> {
        let Some(held) = held else { return Ok(()) };
        if held.len() < state.view_in(scope).size() {
            return Err("the module begins with more memory than its guest had".to_owned());
        }
        Self::hold(scope, state, &held, memory, exports)
    }

    /// Makes `held` the guest's memory, whose pages past that, if it has more, are as new.
    fn hold(
        scope: &mut v8::PinScope<'_, '_>,
        state: &State,
        held: &[u8],
        memory: Option<v8::Local<'_, v8::Object>>,
        exports: v8::Local<'_, v8::Object>,
    ) -> Result<(), String> {
        let memory = match memory {
            Some(memory) => Some(memory),
            None => engine::get(scope, exports, MEMORY).and_then(|memory| memory.to_object(scope)),
        };
        let memory = memory.ok_or("the module has no memory to go on with")?;
        let has = state.view_in(scope).size();
        let more = held.len().saturating_sub(has);
        dylink::grow(scope, memory, engine::pages(more) as u32)
            .ok_or("the memory could not grow to what its guest had")?;
        state.view_in(scope).write(0, held)?;
        let past = vec![0; has.saturating_sub(held.len())];
        state.view_in(scope).write(held.len() as u32, &past)
    }

    pub(crate) fn state(&self) -> &State {
        // the guest runs only inside Running's own calls, so nothing else reaches
        // the State while it is borrowed.
        // unsafe(memory)
        unsafe { self.state.as_ref() }
    }

    pub(crate) fn state_mut(&mut self) -> &mut State {
        // as in state.
        // unsafe(memory)
        unsafe { self.state.as_mut() }
    }

    /// Whether the guest exports a function `name`.
    pub(crate) fn exports(&self, name: &str) -> bool {
        self.with(|scope, exports| instance::function(scope, exports, name).is_some())
    }

    fn with<R>(
        &self,
        run: impl FnOnce(&mut v8::PinScope<'_, '_>, v8::Local<v8::Object>) -> R,
    ) -> R {
        let mut locker = self.isolate.lock();
        engine::limit_stack(&locker);
        v8::scope!(let scope, &mut *locker);
        let context = v8::Local::new(scope, &*self.context);
        let scope = &mut v8::ContextScope::new(scope, context);
        let exports = v8::Local::new(scope, &*self.exports);
        run(scope, exports)
    }

    /// Runs the guest's export `name` to its end: what it returned as an i32 when it returns
    /// one, or, when it did not return, what was thrown (empty when it was terminated). Either
    /// way the memory it holds is measured after.
    pub(crate) fn call(&mut self, name: &'static str) -> (Result<Option<i32>, String>, usize) {
        let state = self.state.as_ptr();
        let mut locker = self.isolate.lock();
        engine::limit_stack(&locker);
        v8::scope!(let scope, &mut *locker);
        let context = v8::Local::new(scope, &*self.context);
        let scope = &mut v8::ContextScope::new(scope, context);
        v8::tc_scope!(let caught, scope);
        let known = self.called.iter().find(|(called, _)| *called == name);
        let function = match known {
            Some((_, function)) => v8::Local::new(caught, function),
            None => {
                let exports = v8::Local::new(caught, &*self.exports);
                let Some(function) = instance::function(caught, exports, name) else {
                    return (Err(format!("the app has no usable {name} export")), 0);
                };
                self.called.push((name, v8::Global::new(caught, function)));
                function
            }
        };
        let receiver = v8::undefined(caught).into();
        let ran = function.call(caught, receiver, &[]);
        // the guest has returned.
        // unsafe(memory)
        let state = unsafe { &mut *state };
        let terminated = caught.has_terminated();
        if self.exhausted.reached() {
            state
                .fatal
                .get_or_insert_with(|| engine::OUT_OF_MEMORY.to_owned());
        }
        let outcome = match ran {
            Some(value) if state.fatal.is_none() => Ok(value.int32_value(caught)),
            _ => Err(
                match caught.has_caught() && !terminated && state.fatal.is_none() {
                    true => engine::named(&crate::engine::thrown!(caught), &self.modules),
                    false => String::new(),
                },
            ),
        };
        let size = state.view_in(caught).size();
        if terminated || state.fatal.is_some() {
            state.isolate.cancel_terminate_execution();
        }
        (outcome, size)
    }

    pub(crate) fn measure(&self) -> usize {
        self.with(|scope, _| self.state().view_in(scope).size())
    }

    fn copy_memory(&self) -> Vec<u8> {
        self.with(|scope, _| {
            let view = self.state().view_in(scope);
            view.bytes().to_vec()
        })
    }

    /// Tells its tape that a call ended (`Tape::ended`).
    fn ended(&mut self, returned: bool, failure: Option<&str>) {
        let Some(mut tape) = self.state_mut().tape.take() else {
            return;
        };
        if tape.ended(returned, failure) {
            self.with(|scope, _| tape.copied(self.state().view_in(scope).bytes()));
        }
        self.state_mut().tape = Some(tape);
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // each is dropped once, here, the handles before their isolate and the
        // State after it.
        // unsafe(memory)
        unsafe {
            ManuallyDrop::drop(&mut self.called);
            ManuallyDrop::drop(&mut self.exports);
            ManuallyDrop::drop(&mut self.memory);
            ManuallyDrop::drop(&mut self.context);
            ManuallyDrop::drop(&mut self.isolate);
            drop(Box::from_raw(self.state.as_ptr()));
        }
    }
}

pub struct App {
    running: Running,
    wake: Arc<Wake>,
    stopped: bool,
    gauge: Arc<gauge::Gauge>,
    /// This app's number, above 32 bits of which the generations of its textures are
    /// (`PresentedTexture::generation`): the app numbers its own (be-wasm-gpu-host), so nothing
    /// it does during a step reads a count another instance changes, and an app started again
    /// never shows a generation the one before showed. Numbered as its spawner loads it, on the
    /// spawner's own thread.
    epoch: u64,
}

impl App {
    fn new(host: &Host, code: Code, beside: &Beside<'_>) -> Result<Self, String> {
        let wake: Arc<Wake> = Arc::default();
        let recorder = host.recorder.as_ref().filter(|_| !host.is_pure());
        let mut tape = recorder.and_then(|recorder| {
            recorder.by.tape(Loading {
                name: host.name.as_deref().unwrap_or("root"),
                path: &recorder.path,
                module: match &code {
                    Code::Bytes(bytes) => be_wasm_dylink::sha256(bytes),
                    Code::Compiled(id, _) => *id,
                },
                memory_limit: host.memory_limit,
                at: Duration::from_nanos(wasi::wall(&host.clock)),
            })
        });
        let resumes = tape.as_mut().and_then(|tape| tape.resumes());
        if let Some(tape) = &mut tape {
            tape.began(Call::Start);
        }
        let setup = Setup {
            wasi: match host.flavor {
                Flavor::Pure => Wasi::pure(
                    host.name
                        .clone()
                        .unwrap_or_else(|| "a pure guest".to_owned()),
                    host.seed,
                ),
                Flavor::App => {
                    let seed = host
                        .paced_seed
                        .or_else(|| paced_seed(host.name.as_deref().unwrap_or("inline")));
                    Wasi::app(
                        host.files.clone(),
                        host.process.clone(),
                        host.clock.clone(),
                        seed,
                    )
                }
            },
            initialize: true,
            tape,
            resumes,
        };
        let mut running = Running::new(host, code, beside, &wake, setup)?;
        for name in [Call::Start, Call::Step, Call::Shutdown].map(Call::export) {
            if !running.exports(name) {
                return Err(format!("the app has no usable {name} export"));
            }
        }
        let state = running.state_mut();
        if let Some(tape) = &mut state.tape {
            let wake = Arc::clone(&wake);
            tape.loaded(Arc::new(move || wake.wake()));
        }
        let app = Self {
            running,
            wake,
            stopped: false,
            gauge: gauge::Gauge::register(host.name.clone().unwrap_or_else(|| "wasm".to_owned())),
            epoch: EPOCHS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        };
        app.gauge.set(app.running.measure() as u64);
        Ok(app)
    }

    pub fn start(&mut self) -> Result<(), String> {
        self.call(Call::Start)
    }

    pub fn step(&mut self) -> Result<(), String> {
        self.call(Call::Step)
    }

    /// Its memory as it is now, between its steps.
    pub fn copy_memory(&self) -> Vec<u8> {
        self.running.copy_memory()
    }

    /// Has it go on, between its steps, with a memory copied of another of the same guest.
    pub fn go_on_with(&mut self, memory: &[u8]) -> Result<(), String> {
        let running = &self.running;
        running.with(|scope, exports| {
            let given = running.memory.as_ref();
            let given = given.map(|given| v8::Local::new(scope, given));
            Running::hold(scope, running.state(), memory, given, exports)
        })
    }

    pub fn on_wake(&self, notify: impl Fn() + Send + Sync + 'static) {
        self.wake.notify(notify);
    }

    pub fn take_wake(&self) -> bool {
        self.wake.take()
    }

    /// Whether it woke itself since the last `take_wake`.
    pub fn woken(&self) -> bool {
        self.wake.woken()
    }

    pub(crate) fn state(&self) -> &State {
        self.running.state()
    }

    fn state_mut(&mut self) -> &mut State {
        self.running.state_mut()
    }

    /// Runs one of the guest's exports to its end, and says how it ended.
    fn run(&mut self, call: Call) -> Result<(), String> {
        let (outcome, size) = self.running.call(call.export());
        self.gauge.set(size as u64);
        outcome.map(|_| ())
    }

    fn call(&mut self, call: Call) -> Result<(), String> {
        if self.stopped {
            return Ok(());
        }
        if self.interrupted() {
            self.stopped = true;
            return Err(INTERRUPTED.to_owned());
        }
        if let Some(tape) = &mut self.state_mut().tape
            && call != Call::Start
        {
            tape.began(call);
        }
        let ran = self.run(call);
        let returned = ran.is_ok();
        let outcome = match ran {
            Err(_) if self.interrupted() => {
                self.stopped = true;
                return Err(INTERRUPTED.to_owned());
            }
            Err(thrown) => {
                self.stopped = true;
                Err(self.why_stopped(&thrown))
            }
            Ok(()) => self.state_mut().take_error().map_or(Ok(()), Err),
        };
        let failure = outcome.as_ref().err().map(String::as_str);
        self.running.ended(returned, failure);
        outcome
    }

    /// Why a call into the guest did not return, which threw `thrown`.
    fn why_stopped(&mut self, thrown: &str) -> String {
        let state = self.state_mut();
        let fatal = state.fatal.take();
        if let Some(message) = state.panicked.take() {
            eprintln!("be-wasm-host: an app panicked: {message}\n{thrown}");
            return message;
        }
        match fatal {
            Some(fatal) => fatal,
            None if state.wasi.ran_out_of_memory() => engine::OUT_OF_MEMORY.to_owned(),
            None => format!("the app trapped: {thrown}"),
        }
    }

    pub fn deliver(&mut self, frames: Vec<Vec<u8>>) {
        let state = self.state_mut();
        if let Some(tape) = &mut state.tape
            && !frames.is_empty()
        {
            tape.delivered(&frames);
        }
        state.inbox.extend(frames);
    }

    pub fn take_outbound(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.state_mut().outbox)
    }

    pub fn take_gpu_time(&mut self) -> (Duration, Duration) {
        let state = self.state_mut();
        (
            std::mem::take(&mut state.gpu_time),
            std::mem::take(&mut state.submit_time),
        )
    }

    /// `Gpu::take_painted`.
    pub fn take_painted(&mut self) -> u64 {
        self.state_mut()
            .device
            .ready_mut()
            .map(Gpu::take_painted)
            .unwrap_or_default()
    }

    /// The gpu errors the app raised since the last call that no error scope or listener of its
    /// caught, which its host writes to its log.
    pub fn take_logged(&mut self) -> Vec<String> {
        self.state_mut()
            .device
            .ready_mut()
            .map(Gpu::take_logged)
            .unwrap_or_default()
    }

    pub fn take_presented(&mut self) -> Vec<u32> {
        self.state_mut()
            .device
            .ready_mut()
            .map(Gpu::take_presented)
            .unwrap_or_default()
    }

    /// A generation or present serial the app numbered `own`, as its host sees it: above the
    /// app's number, so neither matches one an app before it numbered.
    fn generation(&self, own: u64) -> u64 {
        self.epoch << 32 | own
    }

    /// The texture `surface` showed when the app last presented it, and its generation, kept
    /// while the app configures it afresh until it presents again.
    /// What `surface` last presented, as a host draws it.
    pub fn presented_surface(&self, surface: u32) -> Option<PresentedTexture> {
        let state = self.state();
        let shown = state.device.ready()?.presented_surface(surface)?;
        Some(PresentedTexture {
            surface,
            texture: shown.texture.clone(),
            generation: self.generation(shown.generation),
            size: shown.canvas,
            serial: self.generation(shown.serial),
            previous: shown.previous.map(|previous| self.generation(previous)),
            changed: shown.changed.clone(),
        })
    }

    pub fn surface(&self, surface: u32) -> Option<(wgpu::Texture, u64)> {
        self.state()
            .device
            .ready()?
            .surface(surface)
            .map(|(texture, generation)| (texture.clone(), self.generation(generation)))
    }

    pub fn attach_surface(&mut self, surface: u32, texture: wgpu::Texture) {
        let state = self.state_mut();
        match state.gpu() {
            Ok(gpu) => gpu.attach_surface(surface, texture),
            Err(message) => {
                state.error.get_or_insert(message);
            }
        }
    }

    /// The textures the app may import, by the number it imports each by.
    pub fn imports(&mut self) -> Imports {
        Arc::clone(&self.state_mut().imports)
    }

    /// The surfaces the app or its host let go of since the last call.
    pub fn take_released(&mut self) -> Vec<u32> {
        self.state_mut()
            .device
            .ready_mut()
            .map(Gpu::take_released)
            .unwrap_or_default()
    }

    pub fn detach_surface(&mut self, surface: u32) {
        if let Some(gpu) = self.state_mut().device.ready_mut() {
            gpu.detach_surface(surface);
        }
    }

    pub fn stop(&mut self) {
        let _ = self.call(Call::Shutdown);
        self.stopped = true;
    }

    /// Stops it from any thread, and every other app its host loaded.
    pub fn interrupter(&self) -> Interrupter {
        Interrupter::new(&self.state().interrupt)
    }

    fn interrupted(&self) -> bool {
        self.state().interrupt.interrupted()
    }
}

impl Call {
    fn export(self) -> &'static str {
        match self {
            Self::Start => program::START,
            Self::Step => program::STEP,
            Self::Shutdown => program::SHUTDOWN,
        }
    }
}

/// A surface an app presented: the texture it shows now, on the host's device, which the host
/// draws from without its pixels leaving the GPU, its generation, which changes whenever the
/// app shows another texture, and the size of its canvas when presented: the part of the
/// texture, from its top left, the frame painted. The texture may be larger (the host's gpu
/// grows its textures in steps, `be_wasm_gpu_host::Gpu::growing`), so a host shows only that
/// part, and `size` is the painted size. `serial` numbers the present and `previous` the
/// surface's present before it: a host that drew `previous` draws again only what `changed`
/// names (None for all of it), and one that drew an older present draws it whole.
#[derive(Clone)]
pub struct PresentedTexture {
    pub surface: u32,
    pub texture: wgpu::Texture,
    pub generation: u64,
    pub size: (u32, u32),
    pub serial: u64,
    pub previous: Option<u64>,
    pub changed: Option<Vec<be_wasm_gpu_host::CanvasRect>>,
}

impl PresentedTexture {
    /// The texture's own size, which holds `size` at its top left.
    pub fn texture_size(&self) -> (u32, u32) {
        (self.texture.width(), self.texture.height())
    }
}

impl be_wasm_guest_host::Presented for PresentedTexture {
    fn surface(&self) -> u32 {
        self.surface
    }
}

impl Runnable for App {
    type Presented = Infallible;

    fn start(&mut self) -> Result<Produced<Infallible>, String> {
        App::start(self)?;
        Ok(Produced::sent(self.take_outbound(), StepTime::default()))
    }

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<Infallible>, String> {
        self.take_wake();
        let (started, began) = (thread_time(), std::time::Instant::now());
        self.deliver(frames);
        App::step(self)?;
        let took = StepTime {
            step: thread_time().saturating_sub(started),
            wall: began.elapsed(),
            core: thread_core(),
            thread: be_wasm_thread_priority::thread(),
            ..StepTime::default()
        };
        Ok(Produced::sent(self.take_outbound(), took))
    }

    fn on_wake(&self, wake: HostWake) {
        App::on_wake(self, move || wake());
    }

    /// Ends its recording: what it was handed before is there, and the rest is not.
    fn stop_recording(&mut self) {
        self.state_mut().tape = None;
    }

    fn stop(&mut self) {
        App::stop(self);
    }
}

/// An app with a display, run on a thread of its own: each step reports what it presented, with
/// the time its gpu calls and submits took. The sandbox runs each instance granted a display so.
pub struct Presenting(pub App);

impl Runnable for Presenting {
    type Presented = PresentedTexture;

    fn start(&mut self) -> Result<Produced<PresentedTexture>, String> {
        let sent = Runnable::start(&mut self.0)?;
        Ok(self.produced(sent))
    }

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<PresentedTexture>, String> {
        let sent = Runnable::step(&mut self.0, frames)?;
        Ok(self.produced(sent))
    }

    fn on_wake(&self, wake: HostWake) {
        Runnable::on_wake(&self.0, wake);
    }

    fn stop_recording(&mut self) {
        self.0.stop_recording();
    }

    fn stop(&mut self) {
        self.0.stop();
    }
}

impl Presenting {
    /// What a step that `sent` produced, with the surfaces it presented, each once.
    fn produced(&mut self, sent: Produced<Infallible>) -> Produced<PresentedTexture> {
        let app = &mut self.0;
        let (gpu, submit) = app.take_gpu_time();
        let released = app.take_released();
        for error in app.take_logged() {
            eprintln!("an app's uncaught gpu error: {error}");
        }
        let mut presented: Vec<PresentedTexture> = Vec::new();
        for surface in app.take_presented() {
            let Some(shown) = app.presented_surface(surface) else {
                continue;
            };
            presented.retain(|held| held.surface != surface);
            presented.push(shown);
        }
        Produced {
            painted: !presented.is_empty(),
            outbound: sent.outbound,
            presented,
            released,
            follows: false,
            took: StepTime {
                gpu,
                submit,
                painted: app.take_painted(),
                ..sent.took
            },
        }
    }
}

/// Runs the module's `_initialize`, or else its constructors, when it has them.
fn initialize(
    scope: &mut v8::PinScope<'_, '_>,
    exports: v8::Local<v8::Object>,
) -> Result<(), String> {
    let (name, failure) = match instance::function(scope, exports, INITIALIZE) {
        Some(_) => (INITIALIZE, "the app could not initialize itself"),
        None => (CONSTRUCTORS, "the app could not run its constructors"),
    };
    match instance::call_export(scope, exports, name, &[]) {
        None | Some(Ok(_)) => Ok(()),
        Some(Err(())) => Err(failure.to_owned()),
    }
}

pub enum Stored {
    File(PathBuf),
    Bytes(Vec<u8>),
}

impl Stored {
    pub fn file(path: PathBuf) -> Result<Self, String> {
        match path.is_file() {
            true => Ok(Self::File(path)),
            false => Err(format!("{} is not a file", path.display())),
        }
    }

    pub fn into_bytes(self) -> Result<Vec<u8>, String> {
        match self {
            Self::File(path) => std::fs::read(&path)
                .map_err(|error| format!("{} could not be read: {error}", path.display())),
            Self::Bytes(bytes) => Ok(bytes),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Flavor {
    App,
    Pure,
}

/// The libraries compiled for every host of a flavor, so each is compiled once per process.
fn libraries(flavor: Flavor) -> Libraries {
    static LIBRARIES: Mutex<Vec<(Flavor, Libraries)>> = Mutex::new(Vec::new());
    let mut libraries = LIBRARIES.lock().unwrap_or_else(|held| held.into_inner());
    if let Some((_, found)) = libraries.iter().find(|(kind, _)| *kind == flavor) {
        return Arc::clone(found);
    }
    let made = Libraries::default();
    libraries.push((flavor, Arc::clone(&made)));
    made
}
