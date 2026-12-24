//! The sandbox in the browser: the same calls as `be_wasm_host::sandbox`, natively, but each
//! instance runs in a web worker of its own (be-wasm-guest-host's `WebGuest`). A module shipped with
//! the host is fetched and compiled in that worker from its URL, so this side never holds its
//! bytes and the browser keeps its compiled code. One from bytes is compiled here once for the
//! same bytes, with `WebAssembly.compile`, which never blocks the thread, and the memory it
//! defines imported instead, as natively, so each instance's is capped at its limit; the compiled
//! `WebAssembly.Module` is posted to the workers that run it, and to those of the instances it is
//! handed to. be-host's `app.js` or `worker.js` links either, and a pure guest needs neither
//! (projects/be3/decisions/a_guest_spawns_modules_it_holds.md).

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    rc::{Rc, Weak},
    sync::{Arc, atomic::AtomicBool},
};

use be_wasm_capabilities_host::{GivenExtension, Role};
use be_wasm_dylink::ImportedMemory;
use be_wasm_guest_host::{
    Presented, Wake, Worker,
    canonical::host::{MODULE, names},
    pipe::{Change, Handed},
    web::{Code, Pictures, Runs, Sound, WebGuest},
};
use js_sys::{Array, Object, Reflect, Uint8Array, WebAssembly};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;

use crate::{Extensions, Holds, Host, Modules};

/// A module, by the SHA-256 of the bytes it was compiled from.
pub type ModuleId = [u8; 32];

/// A compiled module, which any number of instances run without compiling it again.
#[derive(Clone)]
pub struct Module {
    id: ModuleId,
    compiled: Rc<Compiled>,
}

/// A module as the page compiled it: with the memory it defines imported instead, so each
/// instance is given one capped at its own limit.
struct Compiled {
    module: WebAssembly::Module,
    memory: Option<ImportedMemory>,
    /// Why it may not run as a pure guest, if it may not (`pure`).
    impure: Option<String>,
}

impl Module {
    pub fn id(&self) -> ModuleId {
        self.id
    }
}

thread_local! {
    /// Every module compiled and still held, so the same bytes compile once in this page or worker.
    static COMPILED: RefCell<HashMap<ModuleId, Weak<Compiled>>> = RefCell::new(HashMap::new());
}

/// The only functions a pure guest may import beside its WASI (be_wasm_pure_wasi::ANSWERED): its
/// transport (be-wasm-guest-abi). The worker answers both itself. Its memory, which compiling
/// imports, is `env.memory`.
const TRANSPORT: [&str; 4] = [names::SEND, names::RECEIVE, names::WAKE, names::PANIC];

/// A compile under way, which the browser finishes off the page's thread.
pub struct Compiling {
    done: Rc<RefCell<Option<Result<Module, String>>>>,
}

impl Compiling {
    /// The module, or why the bytes are no module, once compiled.
    pub fn done(&self) -> Option<Result<Module, String>> {
        self.done.borrow().clone()
    }
}

/// Compiles a module from `bytes` with `WebAssembly.compile`, or finds it compiled already by its SHA-256, which `crypto.subtle`
/// takes, and calls `wake` once it is done.
pub fn compile(bytes: Vec<u8>, wake: Wake) -> Compiling {
    let done = Rc::new(RefCell::new(None));
    let finishing = Rc::clone(&done);
    wasm_bindgen_futures::spawn_local(async move {
        let compiled = compiled(bytes).await;
        *finishing.borrow_mut() = Some(compiled);
        wake();
    });
    Compiling { done }
}

async fn compiled(bytes: Vec<u8>) -> Result<Module, String> {
    let bytes = Uint8Array::from(bytes.as_slice());
    let id = sha256(&bytes).await?;
    let kept = COMPILED.with(|held| held.borrow().get(&id).and_then(Weak::upgrade));
    if let Some(compiled) = kept {
        return Ok(Module { id, compiled });
    }
    let (bytes, memory) = be_wasm_dylink::importing_memory(&bytes.to_vec())?;
    let module: WebAssembly::Module =
        JsFuture::from(WebAssembly::compile(&Uint8Array::from(bytes.as_slice())))
            .await
            .map_err(|error| format!("the module is not valid: {}", describe(&error)))?
            .unchecked_into();
    let impure = pure(&module).err();
    let compiled = COMPILED.with(|held| {
        let mut held = held.borrow_mut();
        held.retain(|_, module| module.strong_count() > 0);
        // Two compiles of the same bytes may have raced: the first one kept is the one shared.
        match held.get(&id).and_then(Weak::upgrade) {
            Some(kept) => kept,
            None => {
                let compiled = Rc::new(Compiled {
                    module,
                    memory,
                    impure,
                });
                held.insert(id, Rc::downgrade(&compiled));
                compiled
            }
        }
    });
    Ok(Module { id, compiled })
}

/// The SHA-256 of `bytes`, from `crypto.subtle`, which hashes off the page's thread.
async fn sha256(bytes: &Uint8Array) -> Result<ModuleId, String> {
    let unavailable = |_| "this page cannot hash: it has no crypto.subtle".to_owned();
    let subtle = Reflect::get(&js_sys::global(), &"crypto".into())
        .and_then(|crypto| Reflect::get(&crypto, &"subtle".into()))
        .map_err(unavailable)?;
    let digest: js_sys::Function = Reflect::get(&subtle, &"digest".into())
        .map_err(unavailable)?
        .dyn_into()
        .map_err(|_| "this page cannot hash: it has no crypto.subtle".to_owned())?;
    let promise: js_sys::Promise = digest
        .call2(&subtle, &"SHA-256".into(), bytes)
        .map_err(|error| format!("the module could not be hashed: {}", describe(&error)))?
        .unchecked_into();
    let hashed = JsFuture::from(promise)
        .await
        .map_err(|error| format!("the module could not be hashed: {}", describe(&error)))?;
    Uint8Array::new(&hashed)
        .to_vec()
        .try_into()
        .map_err(|_| "the module's hash is not 32 bytes".to_owned())
}

/// Checks that `module` imports nothing but its transport, its WASI and its memory, as a pure
/// guest's module does once its memory is imported.
fn pure(module: &WebAssembly::Module) -> Result<(), String> {
    for wanted in WebAssembly::Module::imports(module).iter() {
        let field = |key: &str| {
            Reflect::get(&wanted, &key.into())
                .ok()
                .and_then(|value| value.as_string())
                .unwrap_or_default()
        };
        let (from, name, kind) = (field("module"), field("name"), field("kind"));
        let transport = kind == "function"
            && ((from == MODULE && TRANSPORT.contains(&name.as_str()))
                || be_wasm_pure_wasi::answers(&from, &name));
        let memory =
            from == be_wasm_dylink::ENV && name == be_wasm_dylink::MEMORY_NAME && kind == "memory";
        if !transport && !memory {
            return Err(format!(
                "the guest imports {from}.{name}, which a pure guest may not"
            ));
        }
    }
    Ok(())
}

fn describe(error: &JsValue) -> String {
    error
        .dyn_ref::<js_sys::Error>()
        .map(|error| String::from(error.message()))
        .or_else(|| error.as_string())
        .unwrap_or_else(|| "the browser refused it".to_owned())
}

/// How an instance runs.
pub struct Config {
    /// Its name, which says which instance could not start.
    pub name: String,
    /// The most bytes its memory may hold, which grows no further. A shipped pure guest's, which
    /// its module defines, does, and it stops as the step it outgrew this in ends
    /// (be-wasm-guest-host's `guest.js`).
    pub memory_limit: usize,
    /// Whether it draws, on a device of its worker's own into the canvases the page hands it
    /// (`Instance::show`). A pure guest never does.
    pub display: Option<crate::Display>,
    pub grants: Grants,
    /// Runs it as a pure guest (projects/be3/guides/app_libraries.md, Pure guests), its
    /// randomness drawn from this seed, which its spawner chooses.
    pub pure: Option<[u8; 32]>,
    /// Where the files shipped with the host lie, and how its sound is reached.
    pub host: Host,
}

/// Why a pure guest is granted nothing, as natively (be_wasm_host::sandbox).
pub const PURE_IS_GRANTED_NOTHING: &str = "a pure guest is granted nothing";

/// What an instance may do beside its frames (be_wasm_host::capabilities natively), answered in
/// its worker by the capabilities shim (be-wasm-capabilities-shim), and files by a files.js
/// worker of its own.
#[derive(Default)]
pub struct Grants {
    pub net: Option<()>,
    pub timers: Option<Clock>,
    /// Sound, which the page plays over Web Audio (be-wasm-guest-host's `web::audio`).
    pub audio: Option<()>,
    pub files: Option<std::path::PathBuf>,
    /// The sandbox, served in its worker as natively on its thread, of what it holds
    /// (`granted_sandbox`).
    pub sandbox: Option<Holds>,
    /// The platform's extensions, of which the web host offers nothing yet.
    pub extensions: Vec<String>,
}

impl Grants {
    fn is_empty(&self) -> bool {
        self.net.is_none()
            && self.timers.is_none()
            && self.audio.is_none()
            && self.files.is_none()
            && self.sandbox.is_none()
            && self.extensions.is_empty()
    }
}

/// How the sound an instance granted it plays reaches the page's Web Audio from here, or None
/// where it does not.
pub type ReachSound = fn() -> Option<Sound>;

/// The files shipped with the host, by the URL of the bundle's root: absolute, as a worker, which
/// runs from a blob, has no base to resolve one against.
#[derive(Clone, Debug)]
pub struct Shipped(String);

impl Shipped {
    /// Those beside the page.
    pub fn beside_page() -> Self {
        Self(be_wasm_guest_host::web::absolute("./"))
    }

    /// The URL of the file at `path`, which must be a plain relative path (`shipped_path`).
    pub fn url(&self, path: &str) -> Result<String, String> {
        be_wasm_guest_host::shipped_path(path)?;
        Ok(format!("{}{path}", self.0))
    }
}

/// The sandbox of an instance that holds `holds`, as its worker is handed it, compiled modules
/// and all, which `granted_sandbox` reads there.
fn sandbox_value(holds: &Holds) -> JsValue {
    let value = Object::new();
    let set = |key: &str, held: &JsValue| be_wasm_guest_host::web::set(&value, key, held);
    set("shipped", &holds.host.shipped.0.as_str().into());
    if let Modules::Handed(modules) = &holds.modules {
        let listed = Array::new();
        for (name, module) in modules {
            let named = Object::new();
            be_wasm_guest_host::web::set(&named, "name", &name.into());
            match module {
                Source::Shipped(path) => {
                    be_wasm_guest_host::web::set(&named, "path", &path.into());
                }
                Source::Compiled(Module { id, compiled }) => {
                    let set = |key: &str, held: &JsValue| {
                        be_wasm_guest_host::web::set(&named, key, held);
                    };
                    set("id", &Uint8Array::from(&id[..]).into());
                    set("module", &compiled.module);
                    set("impure", &compiled.impure.clone().into());
                    if let Some(memory) = compiled.memory {
                        set("initial", &(memory.initial as f64).into());
                        set("maximum", &memory.maximum.map(|pages| pages as f64).into());
                    }
                }
            }
            listed.push(&named);
        }
        set("modules", &listed);
    }
    set("instances", &holds.instances.into());
    set("memory", &(holds.memory as f64).into());
    set("net", &holds.net.is_some().into());
    set("audio", &holds.audio.is_some().into());
    set("timers", &holds.timers.into());
    set("held", &holds.clock.held.into());
    set(
        "files",
        &holds
            .files
            .as_ref()
            .map(|directory| directory.to_string_lossy().into_owned())
            .into(),
    );
    set("display", &holds.display.is_some().into());
    if let Extensions::Named(held) = &holds.extensions {
        let listed = held
            .iter()
            .map(|(name, shell)| Array::of2(&name.into(), &(*shell).into()))
            .collect::<Array>();
        set("extensions", &listed);
    }
    value.into()
}

/// The sandbox an instance's worker was handed (`sandbox_value`), as the interface its
/// capabilities serve there, as natively they serve it on its thread. `sound` reaches the page's
/// sound from there.
pub fn granted_sandbox(
    value: &JsValue,
    sound: ReachSound,
) -> Result<be_wasm_capabilities_host::MakeInterface, String> {
    let get = |key: &str| be_wasm_guest_host::web::get(value, key);
    let malformed = || "the sandbox granted cannot be read".to_owned();
    let listed = |key: &str| get(key).dyn_into::<Array>().map_err(|_| malformed());
    let number = |key: &str| get(key).as_f64().ok_or_else(malformed);
    let held = |key: &str| get(key).is_truthy().then_some(());
    let mut modules = BTreeMap::new();
    for named in listed("modules")?.iter() {
        let get = |key: &str| be_wasm_guest_host::web::get(&named, key);
        let name = get("name").as_string().ok_or_else(malformed)?;
        let module = match get("path").as_string() {
            Some(path) => Source::Shipped(path),
            None => Source::Compiled(Module {
                id: Uint8Array::new(&get("id"))
                    .to_vec()
                    .try_into()
                    .map_err(|_| malformed())?,
                compiled: Rc::new(Compiled {
                    module: get("module").unchecked_into(),
                    memory: get("initial").as_f64().map(|initial| ImportedMemory {
                        initial: initial as u64,
                        maximum: get("maximum").as_f64().map(|pages| pages as u64),
                    }),
                    impure: get("impure").as_string(),
                }),
            }),
        };
        modules.insert(name, module);
    }
    let mut extensions = BTreeMap::new();
    for held in listed("extensions")?.iter() {
        let held: Array = held.dyn_into().map_err(|_| malformed())?;
        let name = held.get(0).as_string().ok_or_else(malformed)?;
        extensions.insert(name, held.get(1).is_truthy());
    }
    Ok(crate::granted_interface(&Holds {
        host: Host {
            shipped: Shipped(get("shipped").as_string().ok_or_else(malformed)?),
            sound,
            files: be_wasm_guest_host::web::ReachFiles::from_sandbox(value),
        },
        modules: Modules::Handed(modules),
        instances: number("instances")? as u32,
        memory: number("memory")? as u64,
        net: held("net"),
        audio: held("audio"),
        clock: Clock::held_at(get("held").as_f64()),
        timers: held("timers").is_some(),
        files: get("files").as_string().map(Into::into),
        display: held("display"),
        extensions: Extensions::Named(extensions),
    }))
}

/// The page's frame clock as the instances granted timers follow it, best-effort: where the page
/// holds it, in milliseconds on the clock the workers read as their monotonic one (be-host's
/// `wasi.js`: the page's time origin plus `performance.now()`), which each worker hears of as it
/// starts and as it changes (`Instance::hold_clock`).
#[derive(Clone, Default)]
pub struct Clock {
    held: Option<f64>,
}

impl Clock {
    /// It, held at `held` or running, as this worker heard of it.
    pub(crate) fn held_at(held: Option<f64>) -> Self {
        Self { held }
    }

    /// Itself: a page counts no one's sleeps apart, as natively a clock does.
    pub(crate) fn owned_by(&self, _: &str) -> Self {
        self.clone()
    }

    /// Holds it at `at`, or lets it follow the monotonic clock: whether that changed it.
    pub(crate) fn hold(&mut self, at: Option<std::time::Instant>) -> bool {
        let held = at.map(milliseconds);
        let changed = held != self.held;
        self.held = held;
        changed
    }
}

/// `at` in milliseconds on the clock the workers read as their monotonic one.
fn milliseconds(at: std::time::Instant) -> f64 {
    let now = Reflect::get(&js_sys::global(), &"performance".into())
        .ok()
        .and_then(|performance| {
            let origin = Reflect::get(&performance, &"timeOrigin".into())
                .ok()?
                .as_f64()?;
            let now = Reflect::get(&performance, &"now".into())
                .ok()?
                .dyn_into::<js_sys::Function>()
                .ok()?
                .call0(&performance)
                .ok()?
                .as_f64()?;
            Some(origin + now)
        })
        .unwrap_or(0.0);
    let instant = std::time::Instant::now();
    let since = instant.saturating_duration_since(at);
    let ahead = at.saturating_duration_since(instant);
    now - since.as_secs_f64() * 1000.0 + ahead.as_secs_f64() * 1000.0
}

/// The module an instance runs.
#[derive(Clone)]
pub enum Source {
    /// One compiled from bytes.
    Compiled(Module),
    /// One shipped with the host, by its path.
    Shipped(String),
}

/// The script that links a module in its web worker, at the bundle's root: with no display, or,
/// for one that draws, with a device of the worker's own.
const EXTENSION: &str = "worker.js";
const DISPLAY_EXTENSION: &str = "app.js";

/// What an instance presented to one of the surfaces its page shows (`Instance::show`): the
/// picture its worker took of the present, which the page draws into the surface's canvas at its
/// own present. Closed when dropped, once a later present of the surface replaced it or the
/// page drew it (which leaves it empty).
pub struct SurfaceBitmap {
    pub surface: u32,
    pub bitmap: web_sys::ImageBitmap,
}

impl Presented for SurfaceBitmap {
    fn surface(&self) -> u32 {
        self.surface
    }
}

impl Pictures for SurfaceBitmap {
    /// A worker with no display (be-host's worker.js, a pure guest) reports no pictures.
    fn read(report: &JsValue) -> Vec<Self> {
        let Ok(pictures) = be_wasm_guest_host::web::get(report, "pictures").dyn_into::<Array>()
        else {
            return Vec::new();
        };
        pictures
            .iter()
            .filter_map(|picture| {
                Some(Self {
                    surface: be_wasm_guest_host::web::get(&picture, "surface").as_f64()? as u32,
                    bitmap: be_wasm_guest_host::web::get(&picture, "bitmap")
                        .dyn_into()
                        .ok()?,
                })
            })
            .collect()
    }
}

impl Drop for SurfaceBitmap {
    fn drop(&mut self) {
        self.bitmap.close();
    }
}

/// A picture asked of an instance's worker (`Server::offer_surface`, `read_surface`).
pub(crate) struct Asked {
    pub(crate) from: be_wasm_ops::OpId,
    pub(crate) answer: Answered,
    pub(crate) asks: Asks,
}

/// What a picture asked for is for, and the id its asker hears of it by.
pub(crate) enum Asks {
    /// To offer the instance `to` as `image`.
    Offer {
        id: u64,
        to: be_wasm_ops::OpId,
        image: u64,
    },
    Read {
        id: u64,
    },
    /// Nothing any more: withdrawn before its worker answered.
    Withdrawn,
}

/// A worker's answer to one message, on a port of its own, which it needs no step for.
pub(crate) struct Answered {
    port: web_sys::MessagePort,
    answer: Rc<RefCell<Option<JsValue>>>,
    _heard: Closure<dyn FnMut(web_sys::MessageEvent)>,
}

impl Answered {
    /// The answer, once it came. A picture is its taker's to close.
    pub(crate) fn take(&self) -> Option<JsValue> {
        self.answer.borrow_mut().take()
    }
}

impl Drop for Answered {
    fn drop(&mut self) {
        self.port.set_onmessage(None);
        self.port.close();
        if let Some(picture) = self.take().as_ref().and_then(picture) {
            picture.close();
        }
    }
}

/// The picture a worker answered, or none.
pub(crate) fn picture(answer: &JsValue) -> Option<&web_sys::ImageBitmap> {
    answer.dyn_ref()
}

/// The pixels a worker answered of a picture read back: `[rgba, width, height]`, or null.
pub(crate) fn pixels(answer: &JsValue) -> Option<be_wasm_gpu_host::Pixels> {
    let answer = answer.dyn_ref::<js_sys::Array>()?;
    let rgba = answer.get(0).dyn_into::<Uint8Array>().ok()?.to_vec();
    let side = |at| Some(answer.get(at).as_f64()? as u32);
    Some((rgba, side(1)?, side(2)?))
}

/// An instance in a web worker of its own. Dropping it terminates the worker.
pub struct Instance {
    worker: Worker<WebGuest<SurfaceBitmap>>,
    /// Why it stopped, once it did.
    failure: Option<String>,
    /// The surfaces the page shows that the instance has not let go of since (`show`).
    held: RefCell<HashSet<u32>>,
    /// The surface each of the page's canvases shows, by its id (`show`), whose presents the
    /// worker sends pictures of.
    shown: RefCell<HashMap<u32, u32>>,
    /// The pictures of the presents that came with the frames taken since the last
    /// `take_pictures`, the latest of each surface.
    pictures: Vec<SurfaceBitmap>,
    /// Each grant changed while it runs, with how many frames it was sent before: told to its
    /// worker once those are on their way (`regrant`).
    regrants: VecDeque<(u64, Regrant)>,
    /// Whether it holds sound now, as it was granted at spawn or since.
    audio: bool,
    sound: ReachSound,
}

/// A grant given to a running instance, or taken back (`be3:sandbox`'s `instance.grant`).
pub enum Regrant {
    Net(Option<()>),
    Audio(Option<()>),
    Sandbox(Option<Holds>),
    Extension(String, Option<GivenExtension>),
    Sibling(String, Role, Change<Handed>),
}

/// Starts an instance of `source`, which calls `wake` whenever it has sent frames or stopped.
pub fn spawn(source: Source, config: Config, wake: Wake) -> Result<Instance, String> {
    let Config {
        name,
        memory_limit,
        display,
        grants,
        pure,
        host,
    } = config;
    if pure.is_some() && !grants.is_empty() {
        return Err(PURE_IS_GRANTED_NOTHING.to_owned());
    }
    let sound = grants
        .audio
        .map(|()| (host.sound)().ok_or("the page's sound cannot be reached from here"))
        .transpose()?;
    let extension = host.shipped.url(match display {
        Some(()) => DISPLAY_EXTENSION,
        None => EXTENSION,
    })?;
    let runs = match pure {
        Some(seed) => Runs::Pure(seed),
        // Its worker serves its grants from the start, none or some, so those given later join
        // them.
        None => Runs::Linked {
            extension: &extension,
            grants: be_wasm_guest_host::web::Grants {
                net: grants.net.is_some(),
                timers: grants.timers.is_some(),
                audio: sound,
                held_clock: grants.timers.as_ref().and_then(|clock| clock.held),
                files: grants
                    .files
                    .as_ref()
                    .map(|directory| (directory.to_string_lossy().into_owned(), host.files)),
                sandbox: grants.sandbox.as_ref().map(sandbox_value),
            },
        },
    };
    let waiting = Arc::new(AtomicBool::new(false));
    let url;
    let code = match &source {
        Source::Shipped(path) => {
            url = host.shipped.url(path)?;
            Code::Url(&url)
        }
        Source::Compiled(Module { compiled, .. }) => {
            if let (Some(why), Some(_)) = (&compiled.impure, pure) {
                return Err(why.clone());
            }
            Code::Compiled {
                module: &compiled.module,
                memory: compiled
                    .memory
                    .map(|memory| (memory.initial, memory.maximum)),
            }
        }
    };
    let guest = WebGuest::start(code, runs, memory_limit, wake, Arc::clone(&waiting))
        .map_err(|error| format!("{name} could not start: {error}"))?;
    Ok(Instance {
        worker: Worker::new(guest, waiting),
        failure: None,
        held: RefCell::default(),
        shown: RefCell::default(),
        pictures: Vec::new(),
        regrants: VecDeque::new(),
        audio: grants.audio.is_some(),
        sound: host.sound,
    })
}

impl Instance {
    /// Shows on the page's canvas `id` what the instance presents to its surface `surface`: its
    /// worker sends a picture of each present of it, and of the last one now, with the frames
    /// that carry the present (`take_pictures`).
    pub fn show(&self, id: u32, surface: u32) -> Result<(), String> {
        self.shown.borrow_mut().insert(id, surface);
        if !self.export() {
            return Err("the instance's worker could not be told what to show".to_owned());
        }
        self.held.borrow_mut().insert(surface);
        Ok(())
    }

    /// Tells the worker which surfaces the page's canvases show, whose presents it sends
    /// pictures of.
    fn export(&self) -> bool {
        let surfaces = Array::new();
        let mut shown: Vec<u32> = self.shown.borrow().values().copied().collect();
        shown.sort_unstable();
        shown.dedup();
        for surface in shown {
            surfaces.push(&surface.into());
        }
        let message = be_wasm_guest_host::web::message("export");
        be_wasm_guest_host::web::set(&message, "surfaces", &surfaces);
        self.worker.channel().post(&message, None)
    }

    /// The pictures of the presents that came with the frames `receive` took since the last
    /// call, the latest of each surface.
    pub fn take_pictures(&mut self) -> Vec<SurfaceBitmap> {
        std::mem::take(&mut self.pictures)
    }

    /// Whether the instance still holds `surface`, which a canvas was handed for (`show`): it
    /// runs and has not let go of it since, so what it last drew there is still what it shows.
    /// A release still on its way from the worker when the surface is shown again takes it out
    /// once it arrives, so its canvas may leave the page rather than stay hidden later on, which
    /// costs only a fresh canvas when it is shown again.
    pub fn holds(&self, surface: u32) -> bool {
        self.failure.is_none() && self.held.borrow().contains(&surface)
    }

    /// Asks its worker for a picture of what its surface `surface` shows now, a bitmap, calling
    /// `wake` once it answers: null if the surface shows nothing.
    pub(crate) fn take_picture(&self, surface: u32, wake: Wake) -> Option<Answered> {
        let message = be_wasm_guest_host::web::message("picture");
        be_wasm_guest_host::web::set(&message, "surface", &surface.into());
        self.ask(&message, wake)
    }

    /// Asks its worker to read the `width` by `height` pixels at the top left of its surface
    /// `surface` back from its gpu, calling `wake` once it answers them (`pixels`).
    pub(crate) fn read_picture(
        &self,
        surface: u32,
        width: u32,
        height: u32,
        wake: Wake,
    ) -> Option<Answered> {
        let message = be_wasm_guest_host::web::message("read");
        be_wasm_guest_host::web::set(&message, "surface", &surface.into());
        be_wasm_guest_host::web::set(&message, "width", &width.into());
        be_wasm_guest_host::web::set(&message, "height", &height.into());
        self.ask(&message, wake)
    }

    fn ask(&self, message: &js_sys::Object, wake: Wake) -> Option<Answered> {
        let channel = web_sys::MessageChannel::new().ok()?;
        let answer = Rc::new(RefCell::new(None));
        let held = Rc::clone(&answer);
        let heard = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(
            move |event: web_sys::MessageEvent| {
                *held.borrow_mut() = Some(event.data());
                wake();
            },
        );
        let port = channel.port1();
        port.set_onmessage(Some(heard.as_ref().unchecked_ref()));
        be_wasm_guest_host::web::set(message, "port", &channel.port2());
        self.worker
            .channel()
            .post(message, Some(&channel.port2()))
            .then_some(Answered {
                port,
                answer,
                _heard: heard,
            })
    }

    /// Hands its worker `bitmap`, another worker's picture, as the image `image` for the app to
    /// import, ahead of any frame that names it. Whether it was handed over.
    pub(crate) fn offer_bitmap(&self, image: u64, bitmap: &web_sys::ImageBitmap) -> bool {
        let message = be_wasm_guest_host::web::message("import");
        be_wasm_guest_host::web::set(&message, "image", &image.into());
        be_wasm_guest_host::web::set(&message, "bitmap", bitmap);
        self.worker.channel().post(&message, Some(bitmap))
    }

    /// Hands its worker `rgba`, a picture kept, `width` by `height` pixels in rows of RGBA, as the
    /// image `image`, as `offer_bitmap` does. Whether it was handed over.
    pub(crate) fn offer_pixels(&self, image: u64, rgba: &[u8], width: u32, height: u32) -> bool {
        let rgba = Uint8Array::from(rgba);
        let buffer = rgba.buffer();
        let message = be_wasm_guest_host::web::message("import-pixels");
        be_wasm_guest_host::web::set(&message, "image", &image.into());
        be_wasm_guest_host::web::set(&message, "rgba", &rgba);
        be_wasm_guest_host::web::set(&message, "width", &width.into());
        be_wasm_guest_host::web::set(&message, "height", &height.into());
        self.worker.channel().post(&message, Some(&buffer))
    }

    /// Takes back the image `image` (`offer_bitmap`, `offer_pixels`).
    pub(crate) fn withdraw(&self, image: u64) {
        let message = be_wasm_guest_host::web::message("unimport");
        be_wasm_guest_host::web::set(&message, "image", &image.into());
        self.worker.channel().post(&message, None);
    }

    /// Tells its worker where the page holds the clock it sleeps on now (`Clock`), which only a
    /// worker granted timers follows.
    pub fn hold_clock(&self, clock: &Clock) {
        let message = be_wasm_guest_host::web::message("clock");
        let held = clock.held.map_or(JsValue::NULL, Into::into);
        be_wasm_guest_host::web::set(&message, "held", &held);
        self.worker.channel().post(&message, None);
    }

    /// Gives it a grant while it runs, or takes one back, once the frames sent to it so far are
    /// stepped: its worker is told after them, and the frames sent after go in a step of their
    /// own.
    pub fn regrant(&mut self, regrant: Regrant) {
        self.worker.barrier();
        self.regrants.push_back((self.worker.queued(), regrant));
        self.tell_regrants();
    }

    /// Tells its worker of each grant changed whose frames before it are on their way.
    fn tell_regrants(&mut self) {
        while let Some((after, _)) = self.regrants.front()
            && *after <= self.worker.sent()
        {
            let (_, regrant) = self.regrants.pop_front().expect("a grant changed");
            let message = be_wasm_guest_host::web::message("regrant");
            let mut transfer = None;
            let set = |key: &str, value: &JsValue| {
                be_wasm_guest_host::web::set(&message, key, value);
            };
            let (what, given) = match regrant {
                Regrant::Net(given) => ("net", given.is_some()),
                Regrant::Audio(given) => {
                    let given = given.is_some();
                    if given == self.audio {
                        continue;
                    }
                    self.audio = given;
                    let sound = given.then(|| (self.sound)()).flatten();
                    match self.worker.channel.regrant_audio(sound.as_ref()) {
                        Ok(port) => {
                            if let Some(port) = &port {
                                set("value", port);
                            }
                            transfer = port;
                        }
                        Err(why) => {
                            self.failure.get_or_insert(why);
                            continue;
                        }
                    }
                    ("audio", given)
                }
                Regrant::Sandbox(holds) => {
                    if let Some(holds) = &holds {
                        let sandbox = sandbox_value(holds);
                        match self.worker.channel.nest_files(&sandbox) {
                            Ok(port) => transfer = port,
                            Err(why) => {
                                self.failure.get_or_insert(why);
                                continue;
                            }
                        }
                        set("value", &sandbox);
                    }
                    ("sandbox", holds.is_some())
                }
                Regrant::Extension(name, given) => {
                    let shell = given.as_ref().is_some_and(|given| given.shell);
                    set("value", &Array::of2(&name.into(), &shell.into()));
                    ("extension", given.is_some())
                }
                Regrant::Sibling(name, role, change) => {
                    let serves = role == Role::Serves;
                    let value = Array::of2(&name.into(), &serves.into());
                    let given = match change {
                        Change::Given(Handed { port, end }) => {
                            value.push(&end.into());
                            value.push(&port);
                            transfer = Some(port);
                            true
                        }
                        Change::TakenBack { sent } => {
                            value.push(&sent.into());
                            false
                        }
                    };
                    set("value", &value);
                    ("sibling", given)
                }
            };
            set("what", &what.into());
            set("given", &given.into());
            let transfer = transfer.as_ref().map(AsRef::as_ref);
            if !self.worker.channel().post(&message, transfer) {
                self.failure
                    .get_or_insert_with(|| "its worker could not be told of a grant".to_owned());
            }
        }
    }

    /// Stops showing anything on the canvas `id` (`show`).
    pub fn forget(&self, id: u32) {
        if self.shown.borrow_mut().remove(&id).is_some() {
            self.export();
        }
    }

    /// How many steps it finished since last asked, and the longest one's time
    /// (`StepTime::step`), as be-host's runtimes count their apps' (`drive frames`).
    pub fn take_stepped(&mut self) -> (u64, std::time::Duration) {
        self.worker.take_stepped()
    }

    /// Whether it started: its module is loaded and linked, and it steps from now on, as its
    /// latest `receive` heard.
    pub fn started(&self) -> bool {
        self.worker.ready()
    }

    /// Why it is not settled, if it is not: settled means it has nothing left to do with what it
    /// was sent and nothing it sent waits to be taken (`receive`): no frames wait for it to start
    /// or for a step, no step on them is in flight, and the interfaces it was granted have no work
    /// left as of its latest step. One that stopped has only what it sent before it stopped left.
    pub fn unsettled(&self) -> Option<&'static str> {
        self.untaken().or_else(|| {
            let busy = self.failure.is_none() && self.worker.channel().busy();
            busy.then_some("what it was granted has work left")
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

    /// Queues `frames` for the instance, which is stepped with them as soon as it is free.
    pub fn send(&mut self, frames: Vec<Vec<u8>>) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        self.failure = self.worker.queue(frames);
        self.tell_regrants();
        self.failure.clone().map_or(Ok(()), Err)
    }

    /// The frames the instance sent since the last call, or, once it sent nothing more, why it
    /// stopped.
    pub fn receive(&mut self) -> Result<Vec<Vec<u8>>, String> {
        if self.failure.is_none() {
            self.failure = self.worker.poll();
            self.tell_regrants();
        }
        let mut held = self.held.borrow_mut();
        for surface in self.worker.take_released() {
            held.remove(&surface);
        }
        drop(held);
        let received = self.worker.take_received();
        // A present's picture came with the frames that carry it, which are taken now.
        if let Some((pictures, _)) = self.worker.take_presented() {
            for picture in pictures {
                self.pictures.retain(|held| held.surface != picture.surface);
                self.pictures.push(picture);
            }
        }
        match &self.failure {
            Some(failure) if received.is_empty() => Err(failure.clone()),
            _ => Ok(received),
        }
    }
}
