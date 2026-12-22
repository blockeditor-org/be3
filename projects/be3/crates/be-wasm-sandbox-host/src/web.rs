//! The sandbox in the browser: the same calls as `be_wasm_host::sandbox`, natively, but each
//! instance runs in a web worker of its own (be-wasm-guest-host's `WebGuest`). A staged app's
//! module is started from the URL it is staged at, with be-host's `worker.js` linking it as an
//! app is linked, and no display. A module from bytes is compiled on the page with
//! `WebAssembly.compile`, which never blocks it, once per page for the same bytes, with the
//! memory it defines imported instead, as natively; each instance of it is a plain worker the
//! page posts the compiled `WebAssembly.Module` to, which answers only its transport and makes
//! its memory, capped at the instance's limit (projects/be3/plans/host_as_platform_adapter.md, The sandbox
//! API).

use std::collections::VecDeque;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::{Rc, Weak},
    sync::{Arc, atomic::AtomicBool},
};

use be_wasm_dylink::DefinedMemory;
use be_wasm_guest_host::{
    Presented, Wake, Worker,
    web::{Pictures, WebGuest},
};
use js_sys::{Reflect, Uint8Array, WebAssembly};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;

/// A module, by the SHA-256 of the bytes it was compiled from.
pub type ModuleId = [u8; 32];

/// A compiled pure guest's module, which any number of instances run without compiling it again.
#[derive(Clone)]
pub struct Module {
    id: ModuleId,
    compiled: Rc<Compiled>,
}

/// A module as the page compiled it: with the memory it defines imported instead, so each
/// instance is given one capped at its own limit.
struct Compiled {
    module: WebAssembly::Module,
    memory: Option<DefinedMemory>,
}

impl Module {
    pub fn id(&self) -> ModuleId {
        self.id
    }
}

thread_local! {
    /// Every module compiled and still held, so the same bytes compile once. Only the page
    /// compiles, on its one thread.
    static COMPILED: RefCell<HashMap<ModuleId, Weak<Compiled>>> = RefCell::new(HashMap::new());
}

/// The only functions a pure guest may import beside its WASI (be_wasm_pure_wasi::ANSWERED): its
/// transport (be-wasm-guest-abi). The worker answers both itself. Its memory, which compiling
/// imports, is `env.memory`.
const TRANSPORT: [&str; 4] = ["host_send", "host_receive", "host_wake", "host_panic"];

/// A compile under way, which the browser finishes off the page's thread.
pub struct Compiling {
    done: Rc<RefCell<Option<Result<Module, String>>>>,
}

impl Compiling {
    /// The module, or why the bytes are not a pure guest's module, once compiled.
    pub fn done(&self) -> Option<Result<Module, String>> {
        self.done.borrow().clone()
    }
}

/// Compiles a pure guest's module (projects/be3/guides/app_libraries.md, Pure guests) from `bytes` with
/// `WebAssembly.compile`, or finds it compiled already by its SHA-256, which `crypto.subtle`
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
    pure(&module)?;
    let compiled = COMPILED.with(|held| {
        let mut held = held.borrow_mut();
        held.retain(|_, module| module.strong_count() > 0);
        // Two compiles of the same bytes may have raced: the first one kept is the one shared.
        match held.get(&id).and_then(Weak::upgrade) {
            Some(kept) => kept,
            None => {
                let compiled = Rc::new(Compiled { module, memory });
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
            && ((from == "be3_host" && TRANSPORT.contains(&name.as_str()))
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

/// The pages of the memory an instance of `memory` gets, initial and maximum, capped at
/// `limit` bytes, or why the module needs more than that from the start.
fn capped(memory: DefinedMemory, limit: usize) -> Result<(u64, u64), String> {
    let cap = limit as u64 / u64::from(be_wasm_dylink::PAGE_SIZE);
    if memory.initial > cap {
        return Err(format!(
            "the guest's memory starts at {} pages, past its limit of {cap}",
            memory.initial
        ));
    }
    Ok((
        memory.initial,
        memory.maximum.map_or(cap, |maximum| maximum.min(cap)),
    ))
}

/// How an instance runs.
pub struct Config {
    /// Its name, which says which instance could not start.
    pub name: String,
    /// The most bytes its memory may hold. A module from bytes gets a memory that grows no
    /// further; the browser cannot hold a staged app's worker to it, whose memory is the most its
    /// own declares.
    pub memory_limit: usize,
    /// Whether a staged app draws, on a device of its worker's own into the canvases the page
    /// hands it (`Instance::show`). A module from bytes never draws.
    pub display: bool,
    /// What it may do beside its frames: on the web, the network, timers and files so far.
    pub grants: Grants,
}

/// What an instance may do beside its frames (be_wasm_host::capabilities natively), answered in
/// its worker by the capabilities shim (be-wasm-capabilities-shim), and files by a files.js
/// worker of its own: everything but a platform extension, which the web host offers none of
/// yet.
#[derive(Default)]
pub struct Grants {
    pub net: Option<()>,
    pub timers: Option<Clock>,
    /// Sound, which the page plays over Web Audio (be-wasm-guest-host's `web::audio`).
    pub audio: bool,
    pub files: Option<std::path::PathBuf>,
    /// The sandbox, served in its worker as natively on its thread (`granted_sandbox`), with the
    /// staged modules it may spawn.
    pub sandbox: Option<crate::Spawnable>,
}

impl Grants {
    fn is_empty(&self) -> bool {
        self.net.is_none()
            && self.timers.is_none()
            && !self.audio
            && self.files.is_none()
            && self.sandbox.is_none()
    }
}

/// The sandbox an instance is granted, as its worker is handed it: the staged modules it may spawn
/// of each kind, each as its name, its URL and its bundle's.
fn sandbox_value(spawnable: &crate::Spawnable) -> JsValue {
    let kinds = js_sys::Array::new();
    for modules in [&spawnable.type_modules, &spawnable.workers] {
        let listed = js_sys::Array::new();
        for (name, staged) in modules.iter() {
            listed.push(&js_sys::Array::of3(
                &name.into(),
                &staged.url.as_str().into(),
                &staged.bundle.as_str().into(),
            ));
        }
        kinds.push(&listed);
    }
    kinds.into()
}

/// The sandbox an instance's worker was handed (`sandbox_value`), as the interface its
/// capabilities serve there (`granted_interface`), as natively they serve it on its thread.
pub fn granted_sandbox(
    value: &JsValue,
) -> Result<be_wasm_capabilities_host::MakeInterface, String> {
    fn array(value: &JsValue) -> Result<&js_sys::Array, String> {
        value
            .dyn_ref()
            .ok_or_else(|| "the sandbox granted is not lists of staged modules".to_owned())
    }
    fn modules(listed: &JsValue) -> Result<crate::StagedModules, String> {
        let mut modules = std::collections::BTreeMap::new();
        for module in array(listed)?.iter() {
            let module = array(&module)?;
            let (Some(name), Some(url), Some(bundle)) = (
                module.get(0).as_string(),
                module.get(1).as_string(),
                module.get(2).as_string(),
            ) else {
                return Err("a staged module granted is not a name and its URLs".to_owned());
            };
            modules.insert(name, Staged { url, bundle });
        }
        Ok(Arc::new(modules))
    }
    let kinds = array(value)?;
    Ok(crate::granted_interface(crate::Spawnable {
        type_modules: modules(&kinds.get(0))?,
        workers: modules(&kinds.get(1))?,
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

/// What an instance runs: a module compiled from bytes, its randomness drawn from `seed`, which
/// its spawner chooses, or a staged app's module.
pub enum Source {
    Module {
        module: Module,
        seed: [u8; 32],
    },
    App(Staged),
    /// A pure guest staged at a URL, with its randomness from `seed`: a type module.
    Pure {
        staged: Staged,
        seed: [u8; 32],
    },
}

/// A staged app's module, by the absolute URLs of it and of the bundle it is staged in, so an
/// instance's worker, which runs from a blob and has no base to resolve one against, may spawn it
/// too.
#[derive(Clone, Debug)]
pub struct Staged {
    url: String,
    /// The bundle's root, where its libraries and the scripts that link it lie.
    bundle: String,
}

impl Staged {
    /// The module staged at `url`, relative to the page, such as `workers/be3.map/tiles.wasm`,
    /// in the bundle beside the page.
    pub fn new(url: String) -> Self {
        Self {
            url: be_wasm_guest_host::web::absolute(&url),
            bundle: be_wasm_guest_host::web::absolute("./"),
        }
    }
}

/// The script that links a staged app's module in its web worker, at the bundle's root: with no
/// display, or, for one that draws, with a device of the worker's own.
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
        let Ok(pictures) =
            be_wasm_guest_host::web::get(report, "pictures").dyn_into::<js_sys::Array>()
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
}

/// A worker's answer to one message, on a port of its own, which it needs no step for.
pub(crate) struct Answered {
    port: web_sys::MessagePort,
    answer: Rc<RefCell<Option<JsValue>>>,
    _heard: Closure<dyn FnMut(web_sys::MessageEvent)>,
}

impl Answered {
    /// The answer, once it came.
    pub(crate) fn take(&self) -> Option<JsValue> {
        self.answer.borrow_mut().take()
    }
}

impl Drop for Answered {
    fn drop(&mut self) {
        self.port.set_onmessage(None);
        self.port.close();
    }
}

/// The pixels a worker answered of a picture read back: `[rgba, width, height]`, or null.
pub(crate) fn pixels(answer: &JsValue) -> Option<crate::Pixels> {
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
}

/// A grant given to a running instance, or taken back (`be3:sandbox`'s `instance.grant`).
pub enum Regrant {
    Net(bool),
    Audio(bool),
    /// The sandbox, given with the staged modules it may spawn, or taken back.
    Sandbox(Option<crate::Spawnable>),
}

/// Starts an instance of `source`, which calls `wake` whenever it has sent frames or stopped.
pub fn spawn(source: Source, config: Config, wake: Wake) -> Result<Instance, String> {
    let Grants {
        net,
        timers,
        audio,
        files,
        sandbox,
    } = &config.grants;
    // As natively, a module from bytes is granted nothing. A staged app's worker is handed its
    // grants, none or some, and serves them from the start, so grants given later join them.
    let granted = (matches!(source, Source::App(_)) || !config.grants.is_empty()).then_some(
        be_wasm_guest_host::web::Grants {
            net: net.is_some(),
            timers: timers.is_some(),
            audio: *audio,
            held_clock: timers.as_ref().and_then(|clock| clock.held),
            files: files
                .as_ref()
                .map(|directory| directory.to_string_lossy().into_owned()),
            sandbox: sandbox.as_ref().map(sandbox_value),
        },
    );
    if !config.grants.is_empty() && !matches!(source, Source::App(_)) {
        return Err(format!(
            "{} is a pure guest, which is granted nothing",
            config.name
        ));
    }
    let waiting = Arc::new(AtomicBool::new(false));
    let guest = match source {
        Source::Module { module, seed } => module
            .compiled
            .memory
            .map(|memory| capped(memory, config.memory_limit))
            .transpose()
            .and_then(|memory| {
                WebGuest::start_module(
                    &module.compiled.module,
                    memory,
                    seed,
                    wake,
                    Arc::clone(&waiting),
                )
            }),
        Source::Pure { staged, seed } => {
            WebGuest::start_pure(&staged.url, seed, wake, Arc::clone(&waiting))
        }
        Source::App(staged) => {
            let extension = match config.display {
                true => DISPLAY_EXTENSION,
                false => EXTENSION,
            };
            WebGuest::start(
                &staged.url,
                &format!("{}{extension}", staged.bundle),
                granted,
                wake,
                Arc::clone(&waiting),
            )
        }
    }
    .map_err(|error| format!("{} could not start: {error}", config.name))?;
    Ok(Instance {
        worker: Worker::new(guest, waiting),
        failure: None,
        held: RefCell::default(),
        shown: RefCell::default(),
        pictures: Vec::new(),
        regrants: VecDeque::new(),
        audio: *audio,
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
        let surfaces = js_sys::Array::new();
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
        let heard =
            Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
                *held.borrow_mut() = Some(event.data());
                wake();
            });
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
    /// import, ahead of any frame that names it. Answers its size, or None if it is no picture.
    pub(crate) fn offer_bitmap(&self, image: u64, bitmap: &JsValue) -> Option<[u32; 2]> {
        let size = bitmap
            .dyn_ref::<web_sys::ImageBitmap>()
            .map(|bitmap| [bitmap.width(), bitmap.height()])?;
        let message = be_wasm_guest_host::web::message("import");
        be_wasm_guest_host::web::set(&message, "image", &image.into());
        be_wasm_guest_host::web::set(&message, "bitmap", bitmap);
        self.worker
            .channel()
            .post(&message, Some(bitmap))
            .then_some(size)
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
            let (what, given) = match regrant {
                Regrant::Net(given) => ("net", given),
                Regrant::Audio(given) => {
                    if given == self.audio {
                        continue;
                    }
                    self.audio = given;
                    match self.worker.channel.regrant_audio(given) {
                        Ok(port) => transfer = port.map(JsValue::from),
                        Err(why) => {
                            self.failure.get_or_insert(why);
                            continue;
                        }
                    }
                    ("audio", given)
                }
                Regrant::Sandbox(spawnable) => {
                    if let Some(spawnable) = &spawnable {
                        be_wasm_guest_host::web::set(&message, "value", &sandbox_value(spawnable));
                    }
                    ("sandbox", spawnable.is_some())
                }
            };
            be_wasm_guest_host::web::set(&message, "what", &what.into());
            be_wasm_guest_host::web::set(&message, "given", &given.into());
            if let Some(port) = &transfer {
                be_wasm_guest_host::web::set(&message, "value", port);
            }
            self.worker.channel().post(&message, transfer.as_ref());
        }
    }

    /// Stops showing anything on the canvas `id` (`show`).
    pub fn forget(&self, id: u32) {
        if self.shown.borrow_mut().remove(&id).is_some() {
            self.export();
        }
    }

    /// How many steps it finished since last asked, and the longest one's wall time, as
    /// be-host's runtimes count their apps' (`drive frames`).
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
    /// or for a step, and no step on them is in flight. One that stopped has only what it sent
    /// before it stopped left.
    pub fn unsettled(&self) -> Option<&'static str> {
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
