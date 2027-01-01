//! The root entry in the browser (projects/be3/plans/host_as_platform_adapter.md, The root guest): the root
//! is instantiated on the page and stepped inline on its thread, where WebXR and
//! `requestAnimationFrame` run and from which no worker can be called synchronously. The page
//! never waits (projects/be3/decisions/the_web_page_never_waits.md), so a frame is not one call as natively:
//! `Root::frame`, called from `requestAnimationFrame`, steps the root as far as it goes, for a
//! slice of the thread at most (`SLICE`), and returns, and whatever the root waits on resumes it
//! later: an instance's worker answering, a compile finishing, the root waking itself, a timer
//! at the frame's deadline and at its patience past it, or, once its slice ran out, a task of its
//! own after the page's others. The frame is handed over once the root answers.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    rc::{Rc, Weak},
    sync::Arc,
    time::{Duration, Instant},
};

use be_wasm_canonical::{Budget, Handles, Owed};
use be_wasm_guest_host::{
    Wake,
    canonical::{exports::program, host},
};
use be_wasm_host_types::Notice;
use be_wasm_root_api::{
    FrameDone, FrameRequest,
    host::{LockState, PowerAction, StatisticRow},
};
use be_wasm_sandbox_host::{Holds, Server};
use js_sys::{Function, Object, Reflect, Uint8Array, WebAssembly};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::JsFuture;

use be_lib_ui_types::KeptStorage;

use crate::{Core, FileReply, Inline, Password, Progress, WindowScale};

/// What hears a drawn frame, or why the root drew none.
type Drawn = Box<dyn FnOnce(Result<FrameDone, String>)>;

/// Links a root against the app libraries as an app is linked in its worker: through the bundle's
/// app.js (`link`), whose gpu shim (be-wasm-gpu-shim) answers the root's be3:gpu on a device of
/// the page's own, with `host` (by module) answering what every guest calls and its WASI
/// (`wasi`), which hears the root's memory once it has one (`bind`).
#[wasm_bindgen(inline_js = r#"
export async function link_root(appUrl, bytes, module, host, wasi, bind, wake) {
    const app = await import(appUrl);
    let memory = null;
    const guest = {
        get memory() {
            return memory;
        },
        set memory(bound) {
            memory = bound;
            bind(bound);
        },
        bindRealloc(exported) {
            this.realloc = exported;
        },
    };
    const imports = (linked, answer) => {
        const resolved = { __proto__: null };
        for (const wanted of WebAssembly.Module.imports(linked)) {
            const answered = host[wanted.module]?.[wanted.name] ?? answer(wanted);
            if (answered === undefined) {
                throw new Error(`the root imports ${wanted.module}.${wanted.name}, which its host does not answer`);
            }
            (resolved[wanted.module] ??= { __proto__: null })[wanted.name] = answered;
        }
        return resolved;
    };
    const initialize = (exports) => {
        if (typeof exports._initialize === "function") {
            exports._initialize();
        } else {
            exports.__wasm_call_ctors?.();
        }
    };
    const shim = await app.link({ bytes, module, guest, imports, initialize, wake, wasi }, true);
    if (memory === null) guest.memory = guest.exports.memory;
    return [guest.exports, shim, guest.realloc];
}
"#)]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn link_root(
        app_url: &str,
        bytes: &JsValue,
        module: &WebAssembly::Module,
        host: &Object,
        wasi: &Object,
        bind: &Function,
        wake: &Function,
    ) -> Result<JsValue, JsValue>;
}

/// The root guest, run inline on the page. Dropping it stops the root and every instance it
/// spawned.
pub struct Root {
    shared: Rc<Shared>,
}

struct Shared {
    id: u64,
    core: RefCell<Core<PageGuest>>,
    /// What hears the frame being drawn.
    drawn: RefCell<Option<Drawn>>,
    /// Whether a task to resume the root is queued already.
    queued: Cell<bool>,
    /// The timer that resumes the root at the moment it waits for: the frame's deadline, or its
    /// patience past it.
    timer: RefCell<Option<Timer>>,
    /// Whether the root is being stepped, during which what rings is the step's to take.
    stepping: Cell<bool>,
    /// Resumes a root that used its slice of the page's thread, as a task of its own, after
    /// whatever input and rendering the page has waiting.
    after: web_sys::MessageChannel,
    _resumed: Closure<dyn FnMut(web_sys::MessageEvent)>,
    /// What the page asks to hear when the root has something to step for between frames
    /// (`Root::on_wake`).
    woken: RefCell<Option<Rc<dyn Fn()>>>,
}

/// The most of the page's thread a root steps for at once: one step at least, and others while
/// they fit. A root with more to do resumes after a task's turn, so a root busy for long, or one
/// stuck waking itself, never holds up the page's input and rendering.
const SLICE: Duration = Duration::from_millis(4);

thread_local! {
    /// Every root on the page by its number, which its wakes name since they may not hold it:
    /// a wake is `Send`, and the page's values are not.
    static ROOTS: RefCell<HashMap<u64, Weak<Shared>>> = RefCell::new(HashMap::new());
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

thread_local! {
    /// Whether a linked root runs on the page: the gpu shim that serves one holds what it serves
    /// for the page (be-wasm-gpu-shim's state is one per page), so a second waits for the first
    /// to stop.
    static LINKED: Cell<bool> = const { Cell::new(false) };
}

fn root(id: u64) -> Option<Rc<Shared>> {
    ROOTS.with(|roots| roots.borrow().get(&id).and_then(Weak::upgrade))
}

/// Something the root `id` waits on may have arrived: queues a microtask that resumes its frame.
/// This is the first wake after the root waited, so the root takes it before anything else; a
/// root that keeps stepping resumes as a task of its own instead (`SLICE`). What rings while the
/// root is stepped is the step's to take, from its own state.
fn ring(id: u64) {
    let Some(shared) = root(id) else {
        return;
    };
    if shared.stepping.get() || shared.queued.replace(true) {
        return;
    }
    let held = Rc::downgrade(&shared);
    let resume = Closure::once_into_js(move || {
        if let Some(shared) = held.upgrade() {
            shared.queued.set(false);
            shared.resume();
        }
    });
    // Queued, never run inline: a wake may come from inside a call into the root's host.
    let global = js_sys::global();
    if let Ok(queue) = Reflect::get(&global, &"queueMicrotask".into())
        && let Ok(queue) = queue.dyn_into::<Function>()
    {
        let _ = queue.call1(&global, &resume);
    }
}

impl Root {
    /// Offers the instance with the op `to` a picture from pixels, as the image `image`
    /// (be-wasm-sandbox-host's `Server::offer_pixels`).
    pub fn offer_pixels(&self, to: u64, image: u64, rgba: &[u8], width: u32, height: u32) -> bool {
        self.shared
            .core
            .borrow()
            .sandbox
            .offer_pixels(to, image, rgba, width, height)
    }

    /// Fetches the root guest from `path` among the files shipped with the host, compiles it as it
    /// streams, for which the browser keeps the compiled code, and starts it on the page, holding `holds`, as natively
    /// (`native::Root::start`). A root that imports more than a pure guest (the app libraries,
    /// be3:gpu: the real root) is linked as an app is (`link_root`), through the app.js beside
    /// it, and draws its own surfaces on a device of the page's own, which canvases show
    /// (`show_surface`, `paint`): one at a time on a page, since the gpu shim that serves it is
    /// one per page, so another is refused until it is dropped. A pure root that imports
    /// anything else (a malformed one) is linked too, and fails with what app.js says of it.
    pub async fn load(path: &str, holds: Holds) -> Result<Self, String> {
        let url = absolute(&holds.host.shipped.url(path)?)?;
        let (module, bytes) = compiled(&url).await?;
        if !pure(&module) {
            let app_js = web_sys::Url::new_with_base("app.js", &url)
                .map_err(|error| format!("{url} names no app.js: {}", describe(&error)))?
                .href();
            return Self::begin(holds, |id, wake| {
                PageGuest::link(id, &module, &bytes, &app_js, wake)
            })
            .await;
        }
        Self::start(&module, holds).await
    }

    /// Starts an instance of `module`, the root guest, a pure guest, on the page.
    pub async fn start(module: &WebAssembly::Module, holds: Holds) -> Result<Self, String> {
        Self::begin(holds, |id, wake| PageGuest::start(id, module, wake)).await
    }

    /// Starts the root `guest` starts, handed the number that names it on the page (`ROOTS`) and
    /// its wake.
    async fn begin<Started: std::future::Future<Output = Result<PageGuest, String>>>(
        holds: Holds,
        guest: impl FnOnce(u64, Wake) -> Started,
    ) -> Result<Self, String> {
        let id = NEXT.with(|next| next.replace(next.get() + 1));
        let wake: Wake = Arc::new(move || ring(id));
        let guest = guest(id, Arc::clone(&wake)).await?;
        let draws = holds.display.is_some();
        let core = Core::new(guest, Server::new(wake, holds), draws)?;
        let after = web_sys::MessageChannel::new().map_err(|error| {
            format!(
                "the root's page has no MessageChannel: {}",
                describe(&error)
            )
        })?;
        let resumed = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |_| {
            if let Some(shared) = root(id) {
                shared.resume();
            }
        });
        after
            .port1()
            .set_onmessage(Some(resumed.as_ref().unchecked_ref()));
        let shared = Rc::new(Shared {
            id,
            core: RefCell::new(core),
            drawn: RefCell::new(None),
            queued: Cell::new(false),
            timer: RefCell::new(None),
            stepping: Cell::new(false),
            after,
            _resumed: resumed,
            woken: RefCell::new(None),
        });
        ROOTS.with(|roots| roots.borrow_mut().insert(id, Rc::downgrade(&shared)));
        Ok(Self { shared })
    }

    /// Shows on `canvas` what the root presents to its own surface `surface`
    /// (`Surface::Root`), under the canvas's `id`, from the next `paint`: a linked root's
    /// alone, which draws on the page's device. A pure root draws nothing of its own.
    pub fn show_surface(&self, id: u32, canvas: &web_sys::OffscreenCanvas, surface: u32) {
        if let Some(shim) = self.shim() {
            call_shim(&shim, "show", &[id.into(), canvas.into(), surface.into()]);
        }
    }

    /// Shows on the page's canvas `id` what the app the root spawned as the instance `instance`
    /// presents to its surface `surface`, as the layer list names it (`Surface::Screen` and
    /// `Surface::Anchored`): the app's worker sends a picture of each present, and of the last
    /// one now, which the page draws at its own present once the root heard of it
    /// (`take_pictures`). Says why it cannot: an instance that stopped, or one of a pure root,
    /// whose apps draw nothing.
    pub fn show_app_surface(&self, id: u32, instance: u64, surface: u32) -> Result<(), String> {
        self.shared
            .core
            .borrow()
            .sandbox
            .show(instance, id, surface)
    }

    /// The pictures of what the apps the root spawned presented to the surfaces the page shows
    /// (`show_app_surface`), by instance, once the root was stepped with the frames that carry
    /// each present, the latest of each surface: a frame the root answers after taking a present
    /// in places it, so the page draws them as it shows that frame's layers, never a present
    /// under a layout from before it or the reverse.
    pub fn take_pictures(&self) -> Vec<(u64, be_wasm_sandbox_host::SurfaceBitmap)> {
        std::mem::take(&mut self.shared.core.borrow_mut().pictures)
    }

    /// Whether the app the root spawned as the instance `instance` runs and still holds its
    /// surface `surface`, which the page shows (`show_app_surface`): it has not let go
    /// of it since, as natively the sandbox keeps what it presented there until it does.
    pub fn holds_app_surface(&self, instance: u64, surface: u32) -> bool {
        self.shared.core.borrow().sandbox.holds(instance, surface)
    }

    /// Stops showing anything on the canvas `id` of the app the root spawned as `instance`.
    pub fn forget_app_surface(&self, id: u32, instance: u64) {
        self.shared.core.borrow().sandbox.forget(instance, id);
    }

    /// Stops showing anything on the canvas `id` (`show_surface`).
    pub fn forget_surface(&self, id: u32) {
        if let Some(shim) = self.shim() {
            call_shim(&shim, "forget", &[id.into()]);
        }
    }

    /// Draws what the root last presented to each surface a canvas shows (`show_surface`)
    /// onto it. Answers whether any changed, or why the root's gpu failed.
    pub fn paint(&self) -> Result<bool, String> {
        let Some(shim) = self.shim() else {
            return Ok(false);
        };
        let painted = call_shim(&shim, "paint", &[]).is_some_and(|painted| painted.is_truthy());
        match call_shim(&shim, "failure", &[]).and_then(|failure| failure.as_string()) {
            Some(failure) => Err(format!("the root's gpu failed: {failure}")),
            None => Ok(painted),
        }
    }

    fn shim(&self) -> Option<JsValue> {
        self.shared.core.borrow().guest.shim.clone()
    }

    /// Calls `wake` whenever the root has something to step for between frames: an instance it
    /// spawned sent frames or stopped, a compile finished, it woke itself, or the page answered
    /// what it waited on. A page that draws only on demand asks `requestAnimationFrame` for a
    /// frame, which steps the root with what arrived. It is called from a microtask of its own,
    /// never from inside a call into the root or its host, and never while a frame is drawn,
    /// whose wakes resume that frame instead; what arrived as a frame ended is heard once it has.
    /// A timer or a task that resumes a frame already drawn may call it with nothing to step
    /// for, which costs a page that draws on demand one frame more at most.
    pub fn on_wake(&self, wake: impl Fn() + 'static) {
        *self.shared.woken.borrow_mut() = Some(Rc::new(wake));
    }

    /// Holds the clock the instances the root granted timers sleep on at `at`, the page's frame
    /// clock while it is stopped, or lets it follow the monotonic clock; each worker follows it
    /// as it hears of it (`Server::hold_clock`).
    pub fn hold_clock(&self, at: Option<std::time::Instant>) {
        self.shared.core.borrow_mut().sandbox.hold_clock(at);
    }

    /// How long past a frame's deadline the root itself may take, `STEP_TIMEOUT` unless set.
    pub fn with_patience(self, patience: Duration) -> Self {
        self.shared.core.borrow_mut().patience = patience;
        self
    }

    /// The fonts the host bundles, which the root's `host.fonts` answers: be-sdk-api's `Fonts`
    /// in be-wasm-ops' encoding (`be_wasm_ops::encode`), as be-wasm crates use only be-wasm ones;
    /// none unless set.
    pub fn with_fonts(self, fonts: Vec<u8>) -> Self {
        self.shared.core.borrow_mut().fonts = fonts;
        self
    }

    /// The device the host runs on (`host.device`), as natively.
    pub fn with_device(self, device: be_wasm_root_api::Device) -> Self {
        self.shared.core.borrow_mut().device = device;
        self
    }

    /// What the page was opened with that the host does not know itself (`host.arguments`), as
    /// natively.
    pub fn with_arguments(self, arguments: Vec<String>, secret: Option<Password>) -> Self {
        {
            let mut core = self.shared.core.borrow_mut();
            core.arguments = arguments;
            core.secret = secret;
        }
        self
    }

    /// The apps the root starts ahead of their first use (`host.warm-apps`), as natively: none
    /// unless set.
    pub fn with_warm_apps(self, apps: Vec<String>) -> Self {
        self.shared.core.borrow_mut().warm_apps = apps;
        self
    }

    /// What the root last had the host keep on the device for it (`Root::take_kept`), which it
    /// starts from (`host.kept`): nothing unless set.
    pub fn with_kept(self, kept: Vec<u8>) -> Self {
        self.shared.core.borrow_mut().kept = kept;
        self
    }

    /// Whether the page delivers the paste shortcut as a paste itself, as input, from the
    /// browser's paste event (`host.paste-shortcut`), which a page does, so every page that
    /// runs a root sets it (be-wasm-root-web-testing's does): false unless set.
    pub fn with_paste_shortcut(self, delivers: bool) -> Self {
        self.shared.core.borrow_mut().paste_shortcut = delivers;
        self
    }

    /// Whether the page has the browser's share sheet (`host.share-sheet`, `navigator.share`),
    /// as its window's runner finds before each frame: false until set.
    pub fn set_share_sheet(&self, sheet: bool) {
        self.shared.core.borrow_mut().share_sheet = sheet;
    }

    /// Asks the root what its own surfaces painted, which it answers as it steps through the
    /// next frame (`take_paintings`). A root that stopped says why.
    pub fn ask_paintings(&self) -> Result<(), String> {
        self.shared.core.borrow_mut().ask_paintings()
    }

    /// Watches how what the root runs stands (`status.in-step`), each answer taken with
    /// `take_in_step`, until `let_go_in_step`, if it is not yet. A root that stopped says why.
    pub fn watch_in_step(&self) -> Result<(), String> {
        self.shared.core.borrow_mut().watch_in_step()
    }

    /// Ends `watch_in_step`: what the root runs then steps it for none of it.
    pub fn let_go_in_step(&self) {
        self.shared.core.borrow_mut().let_go_in_step();
    }

    /// What `watch_in_step` last heard since this was called, or why it could not be read.
    pub fn take_in_step(&self) -> Option<Result<be_wasm_host_types::InStep, String>> {
        self.shared.core.borrow_mut().take_in_step()
    }

    /// What the root answered `ask_paintings` with, once it did: be3:root's `paintings`.
    pub fn take_paintings(&self) -> Option<Vec<u8>> {
        self.shared.core.borrow_mut().take_paintings()
    }

    /// Asks the root which layer a mouse press at `x`, `y` in `window` would reach now
    /// (`paintings.hit`), which it answers as it steps (`take_hit`). A root that stopped says
    /// why.
    pub fn ask_hit(&self, window: Option<u64>, x: f32, y: f32) -> Result<(), String> {
        self.shared.core.borrow_mut().ask_hit(window, x, y)
    }

    /// What the root answered `ask_hit` with, once it did: the layer's id, or none.
    pub fn take_hit(&self) -> Option<Option<u64>> {
        self.shared.core.borrow_mut().take_hit()
    }

    /// Shows the person `shown`, the host's notices, oldest first, in place of those shown
    /// before: the root hears them from its `host.notices`, stepped for them at once if it waits
    /// on that.
    pub fn show_notices(&self, shown: Vec<Notice>) {
        let answered = self.shared.core.borrow_mut().show_notices(shown);
        if answered {
            ring(self.shared.id);
        }
    }

    /// Whether the root watches the host's statistics now (`host.watch-statistics`): while it
    /// does, the host measures them and shows them to it (`show_statistics`) as they change.
    pub fn watching_statistics(&self) -> bool {
        self.shared.core.borrow().watching_statistics
    }

    /// Shows the root the host's statistics (`host.statistics`), in place of those shown before:
    /// its debug panels' rows of the host's frames and steps (`performance`) and memory
    /// (`memory`), and the file the memory statistics are written to. If the root waits on them
    /// and they changed, it is stepped for them.
    pub fn show_statistics(
        &self,
        performance: Vec<StatisticRow>,
        memory: Vec<StatisticRow>,
        memory_file: Option<String>,
    ) {
        let answered =
            self.shared
                .core
                .borrow_mut()
                .show_statistics(performance, memory, memory_file);
        if answered {
            ring(self.shared.id);
        }
    }

    /// Whether the root answers `ask_close`: it waited for it once. One that never does, or has
    /// yet to, leaves a close to its host.
    pub fn hears_close(&self) -> bool {
        self.shared.core.borrow().hears_close
    }

    /// Tells the root the host was asked to close (`host.close-asked`): it asks the person about
    /// the changes not saved yet and closes the host (`host-command.close`). If the root waits
    /// on it, it is stepped for it.
    pub fn ask_close(&self) {
        if self.shared.core.borrow_mut().ask_close(false) {
            ring(self.shared.id);
        }
    }

    /// Shows the root what the host shows the person of itself (`host.core`), its generation the
    /// host's to count. If the root waits on it and it changed, it is stepped for it.
    pub fn show_core(&self, shown: be_wasm_root_api::HostView) {
        let answered = self.shared.core.borrow_mut().show_core(shown);
        if answered {
            ring(self.shared.id);
        }
    }

    /// Shows the root the host's memory over time (`host.memory-history`): the minutes'
    /// points, oldest first, and when the latest sample was taken, in seconds since the Unix
    /// epoch. If the root waits on it and it changed, it is stepped for it.
    pub fn show_memory_history(&self, points: Vec<be_wasm_root_api::MemoryPoint>, now: u64) {
        if self
            .shared
            .core
            .borrow_mut()
            .show_memory_history(points, now)
        {
            ring(self.shared.id);
        }
    }

    /// What the root asked of the host itself since the last call (`host.ask-host`), oldest
    /// first, which the host does.
    pub fn take_host_commands(&self) -> Vec<be_wasm_root_api::HostCommand> {
        self.shared.core.borrow_mut().take_host_commands()
    }

    /// Answers the root's calls for the host's performance report (`host.performance-report`)
    /// with `report`, which is made only if one waits.
    pub fn answer_reports(&self, report: impl FnOnce() -> String) {
        self.shared.core.borrow_mut().answer_reports(report);
    }

    /// The pages the root asked to open since the last call (`host.open-page`), oldest first,
    /// which the host opens with its own capability.
    pub fn take_pages(&self) -> Vec<String> {
        self.shared.core.borrow_mut().take_pages()
    }

    /// How large the root last asked the host's windows and its on-screen keyboard drawn, if it
    /// asked since the last call (`host.scale-windows`).
    pub fn take_window_scale(&self) -> Option<WindowScale> {
        self.shared.core.borrow_mut().take_window_scale()
    }

    /// What the root last asked the host to keep on the device for it, if it asked since the
    /// last call (`host.keep`), which a host starts it with again (`with_kept`).
    pub fn take_kept(&self) -> Option<Vec<u8>> {
        self.shared.core.borrow_mut().take_kept()
    }

    /// The file dialogs the root asked for an editor since the last call (`host.pick-file`,
    /// `host.save-file`), oldest first, each with the app it is for, which the host answers
    /// (`answer_save`, `answer_pick`).
    pub fn take_file_asks(&self) -> Vec<crate::FileAsk> {
        self.shared.core.borrow_mut().take_file_asks()
    }

    /// Answers the pick `id` with the file the host keeps for it (`crate::PickAnswer`). If the
    /// root waits on it, it is stepped for it.
    pub fn answer_pick(&self, id: u64, answer: crate::PickAnswer) {
        if self.shared.core.borrow_mut().answer_pick(id, answer) {
            ring(self.shared.id);
        }
    }

    /// Answers the save dialog `id` with `answer`, its `FileSave` as the app
    /// protocol encodes it. If the root waits on it, it is stepped for it.
    pub fn answer_save(&self, id: u64, answer: Vec<u8>) {
        if self.shared.core.borrow_mut().answer_save(id, answer) {
            ring(self.shared.id);
        }
    }

    /// The reads of files dropped on the window the root asked for since the last call
    /// (`host.read-dropped`), oldest first, which the host answers (`answer_dropped_read`).
    pub fn take_dropped_reads(&self) -> Vec<crate::DroppedRead> {
        self.shared.core.borrow_mut().take_dropped_reads()
    }

    /// Answers the read of a dropped file `id` with `read`. If the root waits on it, it is
    /// stepped for it.
    pub fn answer_dropped_read(&self, id: u64, read: Result<Vec<u8>, String>) {
        if self.shared.core.borrow_mut().answer_dropped_read(id, read) {
            ring(self.shared.id);
        }
    }

    /// The files dropped on the window the root let go of since the last call
    /// (`host.let-go-dropped`), which the host forgets.
    pub fn take_dropped_let_go(&self) -> Vec<u64> {
        self.shared.core.borrow_mut().take_dropped_let_go()
    }

    /// Asks the root `ask` of this device's pushes (`host.push-asks`), as the host's platform
    /// asks: answered by the id this answers with (`take_push_answers`). If the root waits on it,
    /// it is stepped for it.
    pub fn ask_push(&self, ask: be_wasm_root_api::PushAskKind) -> u64 {
        let (id, waited) = self.shared.core.borrow_mut().ask_push(ask);
        if waited {
            ring(self.shared.id);
        }
        id
    }

    /// How the root answered the host's push asks since the last call (`host.answer-push`), by
    /// their ids, oldest first.
    pub fn take_push_answers(&self) -> Vec<(u64, be_wasm_root_api::PushAnswer)> {
        self.shared.core.borrow_mut().take_push_answers()
    }

    /// What the root told the host to do of its pushes since the last call (`host.sync-push`),
    /// oldest first.
    pub fn take_push_syncs(&self) -> Vec<be_wasm_root_api::PushSync> {
        self.shared.core.borrow_mut().take_push_syncs()
    }

    /// The switches of the device's notifications the root asked for since the last call
    /// (`host.set-push-device`), each by its id and on, oldest first, which the host answers
    /// (`answer_push_device`).
    pub fn take_push_device_asks(&self) -> Vec<(u64, bool)> {
        self.shared.core.borrow_mut().take_push_device_asks()
    }

    /// Answers the switch `id` with how the host did it. If the root waits on it, it is stepped
    /// for it.
    pub fn answer_push_device(&self, id: u64, set: Result<(), String>) {
        if self.shared.core.borrow_mut().answer_push_device(id, set) {
            ring(self.shared.id);
        }
    }

    /// Tells the root what happened to the app (`host.lifecycle`), as the platform said. If the
    /// root waits on it, it is stepped for it.
    pub fn tell_lifecycle(&self, change: be_wasm_host_types::Lifecycle) {
        if self.shared.core.borrow_mut().tell_lifecycle(change) {
            ring(self.shared.id);
        }
    }

    /// Hands the root a link the page was opened at (`host.opened-links`).
    pub fn open_link(&self, link: be_wasm_root_api::host::Password) {
        if self.shared.core.borrow_mut().open_link(link) {
            ring(self.shared.id);
        }
    }

    /// The PNG pictures the root asked to offer since the last call (`host.offer-png`), each
    /// answered by its id with `answer_picture_offer`.
    pub fn take_png_offers(&self) -> Vec<crate::PngOffer> {
        self.shared.core.borrow_mut().take_png_offers()
    }

    /// The pictures the root asked to keep (`host.keep-picture`) that were read back since the last
    /// call, each with its pixels, or none if they could not be, answered by its id with `answer_keep`.
    pub fn take_picture_keeps(
        &self,
    ) -> Vec<(crate::PictureKeep, Option<be_wasm_gpu_host::Pixels>)> {
        self.shared.core.borrow_mut().take_picture_keeps()
    }

    /// Answers the root's `host.keep-picture` of `id` with the picture read back and offered, or
    /// why not.
    pub fn answer_keep(&self, id: u64, kept: Result<be_wasm_root_api::KeptPicture, String>) {
        if self.shared.core.borrow_mut().answer_keep(id, kept) {
            ring(self.shared.id);
        }
    }

    /// The pictures the root withdrew since the last call (`host.withdraw-picture`).
    pub fn take_withdrawn_pictures(&self) -> Vec<(u64, u64)> {
        self.shared.core.borrow_mut().take_withdrawn_pictures()
    }

    /// Answers the root's `host.offer-png` of `id` with the picture's size, or none.
    pub fn answer_picture_offer(&self, id: u64, offered: Option<be_wasm_host_types::PictureSize>) {
        if self
            .shared
            .core
            .borrow_mut()
            .answer_picture_offer(id, offered)
        {
            ring(self.shared.id);
        }
    }

    /// The name the root gave its sandbox's instance `instance`, while it runs.
    pub fn app_of(&self, instance: u64) -> Option<String> {
        self.shared.core.borrow().app_of(instance)
    }

    /// The staged apps the root's instances run: what `drive hold` may name.
    pub fn apps(&self) -> Vec<String> {
        self.shared.core.borrow().apps()
    }

    /// Tells `each` the steps the root's apps finished since last asked, by the name each app was
    /// spawned with: an app of several instances is told once an instance.
    pub fn each_app_steps(&self, each: impl FnMut(&str, be_wasm_guest_host::Steps)) {
        self.shared.core.borrow_mut().each_app_steps(each);
    }

    /// Shows the root whether the host asks the person to keep display settings that just
    /// changed (`host.displays`): the question, or none. If the root waits on it and it changed,
    /// it is stepped for it.
    pub fn show_displays(&self, asking: Option<be_wasm_root_api::DisplayQuestion>) {
        let answered = self.shared.core.borrow_mut().show_displays(asking);
        if answered {
            ring(self.shared.id);
        }
    }

    /// How the root answered the display questions since the last call (`host.answer-display`),
    /// oldest first: each round and whether it was kept, which the host does if it still asks
    /// that round.
    pub fn take_display_answers(&self) -> Vec<(u64, bool)> {
        self.shared.core.borrow_mut().take_display_answers()
    }

    /// Shows the root the session's screen lock (`host.lock`), in place of what it showed (its
    /// `generation` is ignored: the root counts the changes). If the root waits on it and it
    /// changed, it is stepped for it.
    pub fn show_lock(&self, shown: LockState) {
        let answered = self.shared.core.borrow_mut().show_lock(shown);
        if answered {
            ring(self.shared.id);
        }
    }

    /// Whether the root asked to lock the session (`host.lock-session`) since the last call,
    /// which the host does if it can.
    pub fn take_lock_asked(&self) -> bool {
        self.shared.core.borrow_mut().take_lock_asked()
    }

    /// The password the root handed over to unlock the session (`host.unlock`) since the last
    /// call, if it did: one at a time, only while the session is locked, nothing is being
    /// checked and the host makes no one wait (`retry-at`). The host checks it against the
    /// platform, drops it, which zeroes it, and shows the lock as it then stands
    /// (`show_lock`): unlocked, or refused with why, and the wait it imposes after a failure.
    /// That is all the root hears of it.
    pub fn take_unlock(&self) -> Option<Password> {
        self.shared.core.borrow_mut().take_unlock()
    }

    /// What the root chose on its lock screen besides unlocking (`host.lock-power`) since the
    /// last call, which the host does if the session is locked and offers it.
    pub fn take_lock_powers(&self) -> Vec<PowerAction> {
        self.shared.core.borrow_mut().take_lock_powers()
    }

    /// The host's notices the root dismissed since the last call (`host.dismiss-notice`), in
    /// order, having done what it offered where the person chose that, which the host lets go
    /// of.
    pub fn take_dismissed_notices(&self) -> Vec<u64> {
        self.shared.core.borrow_mut().take_dismissed_notices()
    }

    /// What the root copied since the last call (`host.copy`), oldest first: each copy's items,
    /// richest first, each be-lib-ui-types' `ClipItem` in be-wasm-ops' encoding.
    pub fn take_copies(&self) -> Vec<Vec<Vec<u8>>> {
        self.shared.core.borrow_mut().take_copies()
    }

    /// What the root shared since the last call (`host.share`), oldest first: each clip's items
    /// as `take_copies`' are, for the browser's share sheet.
    pub fn take_shares(&self) -> Vec<Vec<Vec<u8>>> {
        self.shared.core.borrow_mut().take_shares()
    }

    /// The pastes the root asked for since the last call (`host.paste`), oldest first: each its
    /// id and the formats it takes, preferred first, which the page answers (`answer_paste`).
    pub fn take_pastes(&self) -> Vec<(u64, Vec<String>)> {
        self.shared.core.borrow_mut().take_pastes()
    }

    /// Answers the paste `id` with the first of its formats the page's clipboard held, a
    /// `ClipItem` in be-wasm-ops' encoding, or none: the root is stepped for it at once if it
    /// waits on it.
    pub fn answer_paste(&self, id: u64, item: Option<Vec<u8>>) {
        let answered = self.shared.core.borrow_mut().answer_paste(id, item);
        if answered {
            ring(self.shared.id);
        }
    }

    /// Hands the root `window`'s input since the last call, in the window's physical pixels at
    /// `scale` to the root's point (be3:root's `input.deliver`): `events` is be-lib-ui-types'
    /// `input::encode`, and `window` the layer list's `WindowId`, by its number
    /// (`None`: the page's one window). The root takes it in with the frame being drawn, on its
    /// next resume, or else with the next `frame`, and routes it by the layers it drew last. A
    /// root that stopped says why.
    pub fn input(&self, window: Option<u64>, scale: f32, events: Vec<u8>) -> Result<(), String> {
        self.shared.core.borrow_mut().input(window, scale, events)
    }

    /// Hands the root an assistive technology's action on a node of its accessibility tree for
    /// `window` (`input.act`), in order with `input`.
    pub fn act(&self, window: Option<u64>, request: Vec<u8>) -> Result<(), String> {
        self.shared.core.borrow_mut().act(window, request)
    }

    /// Hands the root files dragged over `window` from outside it, in order with `input`.
    pub fn drag_files(
        &self,
        window: Option<u64>,
        drag: be_wasm_root_api::input::FileDrag,
    ) -> Result<(), String> {
        self.shared.core.borrow_mut().drag_files(window, drag)
    }

    /// Starts drawing a frame for `request`, called from `requestAnimationFrame`: steps the root
    /// inline as far as it goes, and resumes it from a task whenever something it waits on
    /// arrives, waiting for its children until `deadline` and for the root itself up to its
    /// patience past it. `drawn` hears the frame once the root answers, before this returns if
    /// it answered inline; a root that trapped, panicked or took longer says why, and draws
    /// nothing again. Answers false, and starts nothing, while an earlier frame is still being
    /// drawn.
    pub fn frame(
        &self,
        request: FrameRequest,
        deadline: Instant,
        drawn: impl FnOnce(Result<FrameDone, String>) + 'static,
    ) -> bool {
        let progress = {
            let mut core = self.shared.core.borrow_mut();
            if core.drawing() {
                return false;
            }
            match core.begin(request, deadline) {
                Ok(()) => {
                    *self.shared.drawn.borrow_mut() = Some(Box::new(drawn));
                    self.shared.stepping.set(true);
                    let progress = core.advance(Some(SLICE));
                    self.shared.stepping.set(false);
                    progress
                }
                Err(failure) => {
                    drop(core);
                    drawn(Err(failure));
                    return true;
                }
            }
        };
        self.shared.settle(progress);
        true
    }

    /// Why the apps the root spawned have something in flight, if they do (`Core::apps_unsettled`):
    /// on the page, frames waiting between the root and its host. What its apps owe the root its
    /// frames say (`frame-done.owes`). Its host is woken as these are taken (`on_wake`), so a
    /// driver waiting on it hears of the change rather than asking again.
    pub fn apps_unsettled(&self) -> Option<&'static str> {
        self.shared.core.borrow().apps_unsettled()
    }

    /// The awaited ops open between the root, its host and the instances it spawned
    /// (`Core::awaited`).
    pub fn awaited(&self, held: Option<&str>) -> Vec<String> {
        self.shared.core.borrow().awaited(held)
    }

    /// How many frames wait to go to the root. Read after the root's frame and again after the
    /// host served it, it grew by what serving sent, which be-host steps the root with again in
    /// the same host frame while the page's frame has time left (`RootShell::frame`).
    pub fn host_sent(&self) -> usize {
        self.shared.core.borrow().host_sent()
    }

    /// Whether a frame is being drawn: the root waits for its children, or for its deadline.
    pub fn drawing(&self) -> bool {
        self.shared.core.borrow().drawing()
    }
}

impl Shared {
    /// Steps the frame being drawn on from where it waited, if one is.
    fn resume(&self) {
        let progress = {
            let mut core = self.core.borrow_mut();
            if !core.drawing() {
                drop(core);
                // Between frames: the page draws one for what arrived.
                let woken = self.woken.borrow().clone();
                if let Some(woken) = woken {
                    woken();
                }
                return;
            }
            self.stepping.set(true);
            let progress = core.advance(Some(SLICE));
            self.stepping.set(false);
            progress
        };
        self.settle(progress);
    }

    /// Hands a drawn frame over, or sets the timer for the moment a pending one waits for.
    fn settle(&self, progress: Progress) {
        self.timer.borrow_mut().take();
        match progress {
            Progress::Drawn(drawn) => {
                let hears = self.drawn.borrow_mut().take();
                if let Some(hears) = hears {
                    hears(drawn);
                }
                // What arrived as the frame ended, or a wake of the root's own in the step that
                // answered it, which `ring` let pass while the root was stepped, waits for the
                // next frame: the page hears of it (`on_wake`), as natively.
                if self.core.borrow().owes_step() {
                    ring(self.id);
                }
            }
            Progress::Pending { until } => {
                let timer = Timer::at(until, self.id);
                *self.timer.borrow_mut() = timer;
            }
            Progress::Yielded => {
                let _ = self.after.port2().post_message(&JsValue::UNDEFINED);
            }
        }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        let _ = ROOTS.try_with(|roots| roots.borrow_mut().remove(&self.id));
        self.after.port1().set_onmessage(None);
        self.timer.get_mut().take();
        self.core.get_mut().guest.stop();
    }
}

/// A `setTimeout` that rings a root, cleared when dropped.
struct Timer {
    handle: JsValue,
    _ring: Closure<dyn FnMut()>,
}

impl Timer {
    fn at(until: Instant, id: u64) -> Option<Self> {
        let global = js_sys::global();
        let set: Function = Reflect::get(&global, &"setTimeout".into())
            .ok()?
            .dyn_into()
            .ok()?;
        let ring = Closure::<dyn FnMut()>::new(move || ring(id));
        // Rounded up, and a millisecond over, so the root is never resumed just before the moment
        // and left without a timer; one resumed early sets another.
        let left = until.saturating_duration_since(Instant::now());
        let milliseconds = (left.as_secs_f64() * 1000.0).ceil() + 1.0;
        let handle = set
            .call2(&global, ring.as_ref(), &milliseconds.into())
            .ok()?;
        Some(Self {
            handle,
            _ring: ring,
        })
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        let global = js_sys::global();
        if let Ok(clear) = Reflect::get(&global, &"clearTimeout".into())
            && let Ok(clear) = clear.dyn_into::<Function>()
        {
            let _ = clear.call1(&global, &self.handle);
        }
    }
}

/// What the root's transport and its host share: its memory, the frames each way, and whether
/// it woke itself or panicked.
struct Transport {
    memory: RefCell<Option<WebAssembly::Memory>>,
    /// The root's `cabi_realloc`, by which it finds room for a frame.
    realloc: RefCell<Option<Function>>,
    /// Whether it is finding room, during which it may call its host for nothing but to say it
    /// panicked.
    reallocating: Cell<bool>,
    inbox: RefCell<VecDeque<Vec<u8>>>,
    outbox: RefCell<Vec<Vec<u8>>>,
    woken: Cell<bool>,
    panicked: RefCell<Option<String>>,
    wake: Wake,
    /// Its WASI (projects/be3/guides/app_libraries.md, Pure guests): from the zero seed for a pure root (the
    /// testing root, which wants its runs alike), from the browser's randomness for a linked one,
    /// which shares no wasi.js with the page's own module.
    wasi: RefCell<be_wasm_pure_wasi::Wasi>,
    /// Whether it reads the page's clocks (`clock_time_get`): a linked root, which keeps time as
    /// an app does. A pure root has none.
    clocks: bool,
}

impl Transport {
    /// Answers a call of the root's (be-wasm-guest-abi's WIT), or says what to throw into it.
    fn answer(
        &self,
        name: &str,
        call: impl FnOnce(&mut Called<'_>) -> Result<(), String>,
    ) -> Result<(), JsValue> {
        let mut called = Called {
            transport: self,
            bytes: self.bytes(),
            handles: Handles::default(),
            budget: Budget::default(),
            owed: None,
        };
        let answered = match self.reallocating.get() && name != host::names::PANIC {
            true => Err("the app called its host from cabi_realloc".to_owned()),
            false => call(&mut called),
        };
        let answered = answered.and_then(|()| match called.owed.take() {
            Some(owed) => owed.pay(&mut called),
            None => Ok(()),
        });
        answered.map_err(|trap| {
            let error = js_sys::Error::new(&trap);
            self.panicked.borrow_mut().get_or_insert(trap);
            error.into()
        })
    }

    /// The root's memory as it is now.
    fn bytes(&self) -> Uint8Array {
        match &*self.memory.borrow() {
            Some(memory) => Uint8Array::new(&memory.buffer()),
            None => Uint8Array::new_with_length(0),
        }
    }
}

impl host::Host for &Transport {
    fn send(&mut self, frame: Vec<u8>) {
        self.outbox.borrow_mut().push(frame);
    }

    fn receive(&mut self) -> Option<Vec<u8>> {
        self.inbox.borrow_mut().pop_front()
    }

    fn wake(&mut self) {
        self.woken.set(true);
        (self.wake)();
    }

    fn panic(&mut self, message: String) {
        *self.panicked.borrow_mut() = Some(message);
    }
}

/// The root while a call of its is answered. Its bytes are copied straight between its memory
/// and this module's, never through the JS heap, which nothing could zero.
struct Called<'a> {
    transport: &'a Transport,
    bytes: Uint8Array,
    handles: Handles,
    budget: Budget,
    owed: Option<Owed>,
}

impl be_wasm_canonical::Memory for Called<'_> {
    fn size(&mut self) -> u64 {
        u64::from(self.bytes.length())
    }

    fn read(&mut self, at: u32, into: &mut [u8]) {
        self.bytes
            .subarray(at, at + into.len() as u32)
            .copy_to(into);
    }

    fn write(&mut self, at: u32, bytes: &[u8]) {
        self.bytes
            .subarray(at, at + bytes.len() as u32)
            .copy_from(bytes);
    }
}

impl<'a> be_wasm_canonical::Guest for Called<'a> {
    type Host = &'a Transport;

    fn handles(&mut self) -> &mut Handles {
        &mut self.handles
    }

    fn budget(&mut self) -> &mut Budget {
        &mut self.budget
    }

    fn host<R>(
        &mut self,
        _: &'static str,
        call: impl FnOnce(&mut Self::Host) -> R,
    ) -> Result<R, String> {
        let answer = call(&mut self.transport);
        // One that panicked stops where it says so.
        match &*self.transport.panicked.borrow() {
            Some(message) => Err(message.clone()),
            None => Ok(answer),
        }
    }

    fn owe(&mut self, owed: Owed) {
        self.owed = Some(owed);
    }
}

impl be_wasm_canonical::Realloc for Called<'_> {
    fn realloc(&mut self, align: u32, size: u32) -> Result<u32, String> {
        let realloc = self.transport.realloc.borrow().clone();
        let realloc = realloc.ok_or("the root exports no cabi_realloc")?;
        let arguments = js_sys::Array::of4(&0.into(), &0.into(), &align.into(), &size.into());
        self.transport.reallocating.set(true);
        let place = realloc.apply(&JsValue::UNDEFINED, &arguments);
        self.transport.reallocating.set(false);
        let place = place.map_err(|error| format!("the root trapped: {}", describe(&error)))?;
        self.bytes = self.transport.bytes();
        // An i32 that JavaScript reads as signed.
        Ok(place.as_f64().unwrap_or_default() as i32 as u32)
    }
}

/// `guest_calls`: what every guest calls its host by, as functions `transport` answers, and the
/// closures they hold.
macro_rules! guest_calls {
    ($($glue:path, $module:literal, $name:literal, $export:literal, $owes:literal, $pointers:literal,
        ($($argument:ident: $kind:ty),*);)*) => {
        fn guest_calls(transport: &Rc<Transport>) -> (Object, Vec<Box<dyn std::any::Any>>) {
            let calls = Object::new();
            let mut closures: Vec<Box<dyn std::any::Any>> = Vec::new();
            $({
                let held = Rc::clone(transport);
                let call = Closure::<dyn FnMut($($kind),*) -> Result<(), JsValue>>::new(
                    move |$($argument: $kind),*| {
                        held.answer($name, |guest| $glue(guest, $($argument),*))
                    },
                );
                let _ = Reflect::set(&calls, &$name.into(), call.as_ref());
                closures.push(Box::new(call));
            })*
            (calls, closures)
        }
    };
}

be_wasm_guest_host::guest_imports!(guest_calls);

/// The root's memory, as be-wasm-pure-wasi reads and writes it.
struct PageMemory(WebAssembly::Memory);

impl be_wasm_pure_wasi::Memory for PageMemory {
    fn size(&self) -> usize {
        Uint8Array::new(&self.0.buffer()).length() as usize
    }

    fn read(&self, at: u32, length: u32) -> Result<Vec<u8>, String> {
        let end = at
            .checked_add(length)
            .filter(|end| *end as usize <= self.size())
            .ok_or("the root named bytes outside its memory")?;
        Ok(Uint8Array::new(&self.0.buffer()).subarray(at, end).to_vec())
    }

    fn write(&mut self, at: u32, bytes: &[u8]) -> Result<(), String> {
        let fits = (at as usize)
            .checked_add(bytes.len())
            .is_some_and(|end| end <= self.size());
        if !fits {
            return Err("the root named bytes outside its memory".to_owned());
        }
        Uint8Array::new(&self.0.buffer()).set(&Uint8Array::from(bytes), at);
        Ok(())
    }
}

/// A WASI call's answer to the root, or the exception that stops it.
type WasiCall = dyn FnMut(JsValue, JsValue, JsValue, JsValue) -> Result<JsValue, JsValue>;

/// The WASI calls a pure guest is answered (be_wasm_pure_wasi::ANSWERED), as functions of the
/// root's `transport`.
fn wasi_calls(transport: &Rc<Transport>) -> Vec<(&'static str, Closure<WasiCall>)> {
    be_wasm_pure_wasi::ANSWERED
        .into_iter()
        .map(|name| {
            let held = Rc::clone(transport);
            let call =
                Closure::<WasiCall>::new(move |a: JsValue, b: JsValue, c: JsValue, d: JsValue| {
                    // Every argument a pure guest's call reads is an i32; the clock's i64 precision,
                    // a BigInt, is never read.
                    let words: Vec<u64> = [a, b, c, d]
                        .iter()
                        .map(|value| value.as_f64().map_or(0, |word| word as i64 as u32 as u64))
                        .collect();
                    // A linked root reads the page's clocks, as an app reads its worker's.
                    if held.clocks && name == "clock_time_get" {
                        return Ok(clock_time(&held, words[0], words[2] as u32).into());
                    }
                    let answered = match held.memory.borrow().clone() {
                        Some(memory) => held.wasi.borrow_mut().call(
                            name,
                            &words,
                            &mut PageMemory(memory),
                            &mut |line| {
                                web_sys::console::error_1(&format!("the root: {line}").into())
                            },
                        ),
                        None => Err(be_wasm_pure_wasi::Stopped::Fault(
                            "the root has no memory".to_owned(),
                        )),
                    };
                    match answered {
                        Ok(errno) => Ok(errno.into()),
                        Err(stopped) => {
                            let stopped = stopped.to_string();
                            *held.panicked.borrow_mut() = Some(stopped.clone());
                            Err(js_sys::Error::new(&stopped).into())
                        }
                    }
                });
            (name, call)
        })
        .collect()
}

/// The root guest instantiated on the page: a pure guest (projects/be3/guides/app_libraries.md, Pure guests),
/// whose only imports are its transport and a pure guest's WASI, which this answers as
/// be-wasm-guest-host's worker runtime (src/guest.js) answers them in a worker.
struct PageGuest {
    /// The root's number on the page (`ROOTS`).
    id: u64,
    exports: Object,
    transport: Rc<Transport>,
    /// The gpu shim's module a linked root draws through, on the page's device.
    shim: Option<JsValue>,
    /// The transport's imports, which live as long as the instance.
    _imports: Vec<Box<dyn std::any::Any>>,
    stopped: bool,
}

impl PageGuest {
    /// A linked root (`link_root`), with the app.js at `app_js` linking it.
    async fn link(
        id: u64,
        module: &WebAssembly::Module,
        bytes: &JsValue,
        app_js: &str,
        wake: Wake,
    ) -> Result<Self, String> {
        // The real root's WASI draws its randomness from the browser's, as an app's does.
        // Drawn into an array of its own: the page's memory is shared, which crypto refuses.
        let drawn = Uint8Array::new_with_length(32);
        web_sys::window()
            .and_then(|window| window.crypto().ok())
            .ok_or("the root's page has no crypto")?
            .get_random_values_with_array_buffer_view(&drawn)
            .map_err(|error| format!("the root's page drew no randomness: {}", describe(&error)))?;
        let mut seed = [0; 32];
        drawn.copy_to(&mut seed);
        if LINKED.replace(true) {
            return Err("a linked root already runs on this page".to_owned());
        }
        let linked = Self::linked(id, module, bytes, app_js, wake, seed).await;
        if linked.is_err() {
            LINKED.set(false);
        }
        linked
    }

    /// `link`, once the page has no other linked root.
    async fn linked(
        id: u64,
        module: &WebAssembly::Module,
        bytes: &JsValue,
        app_js: &str,
        wake: Wake,
        seed: [u8; 32],
    ) -> Result<Self, String> {
        let (transport, imports, mut held) = Self::transport(wake, Some(seed));
        let wasi = Object::new();
        let calls = wasi_calls(&transport);
        for (name, call) in &calls {
            let _ = Reflect::set(&wasi, &(*name).into(), call.as_ref());
        }
        let bound = Rc::clone(&transport);
        let bind = Closure::<dyn FnMut(JsValue)>::new(move |memory: JsValue| {
            *bound.memory.borrow_mut() = memory.dyn_into::<WebAssembly::Memory>().ok();
        });
        let ring = Rc::clone(&transport);
        let woken = Closure::<dyn FnMut()>::new(move || (ring.wake)());
        let linked = link_root(
            app_js,
            bytes,
            module,
            &imports,
            &wasi,
            bind.as_ref().unchecked_ref(),
            woken.as_ref().unchecked_ref(),
        )
        .await
        .map_err(|error| format!("the root could not be linked: {}", describe(&error)))?;
        let linked: js_sys::Array = linked.unchecked_into();
        *transport.realloc.borrow_mut() = linked.get(2).dyn_into().ok();
        if transport.memory.borrow().is_none() {
            call_shim(&linked.get(1), "stop", &[]);
            return Err("the root has no memory".to_owned());
        }
        held.push(Box::new(calls));
        held.push(Box::new(bind));
        held.push(Box::new(woken));
        let mut guest = Self {
            id,
            exports: linked.get(0).unchecked_into(),
            transport,
            shim: Some(linked.get(1)),
            _imports: held,
            stopped: false,
        };
        if let Err(failure) = guest.call(program::START) {
            // The shim lets go of what the root bound to it, as for a root that stopped.
            guest.stopped = true;
            guest.stop();
            return Err(failure);
        }
        Ok(guest)
    }

    /// The root's transport, the imports it answers, and the closures they hold. A
    /// linked root's WASI draws from `seed` and reads the page's clocks; a pure root's (none)
    /// from the zero seed, with no clocks.
    fn transport(
        wake: Wake,
        seed: Option<[u8; 32]>,
    ) -> (Rc<Transport>, Object, Vec<Box<dyn std::any::Any>>) {
        let transport = Rc::new(Transport {
            memory: RefCell::new(None),
            realloc: RefCell::new(None),
            reallocating: Cell::new(false),
            inbox: RefCell::new(VecDeque::new()),
            outbox: RefCell::new(Vec::new()),
            woken: Cell::new(false),
            panicked: RefCell::new(None),
            wake,
            wasi: RefCell::new(be_wasm_pure_wasi::Wasi::new(seed.unwrap_or([0; 32]))),
            clocks: seed.is_some(),
        });
        let (calls, held) = guest_calls(&transport);
        let imports = Object::new();
        let _ = Reflect::set(&imports, &host::MODULE.into(), &calls);
        (transport, imports, held)
    }

    /// A pure root, instantiated as it is, answered a pure guest's WASI.
    async fn start(id: u64, module: &WebAssembly::Module, wake: Wake) -> Result<Self, String> {
        let (transport, imports, mut held) = Self::transport(wake, None);
        let wasi = Object::new();
        let calls = wasi_calls(&transport);
        for (name, call) in &calls {
            let _ = Reflect::set(&wasi, &(*name).into(), call.as_ref());
        }
        let _ = Reflect::set(&imports, &be_wasm_pure_wasi::MODULE.into(), &wasi);
        let instance = JsFuture::from(WebAssembly::instantiate_module(module, &imports))
            .await
            .map_err(|error| format!("the root could not be instantiated: {}", describe(&error)))?;
        let instance: WebAssembly::Instance = instance.unchecked_into();
        let exports = instance.exports();
        let memory = Reflect::get(&exports, &"memory".into())
            .ok()
            .and_then(|memory| memory.dyn_into::<WebAssembly::Memory>().ok())
            .ok_or("the root exports no memory")?;
        *transport.memory.borrow_mut() = Some(memory);
        *transport.realloc.borrow_mut() = Reflect::get(&exports, &"cabi_realloc".into())
            .ok()
            .and_then(|realloc| realloc.dyn_into().ok());
        held.push(Box::new(calls));
        let mut guest = Self {
            id,
            exports,
            transport,
            shim: None,
            _imports: held,
            stopped: false,
        };
        // A standalone module's constructors, as guest.js runs them.
        if guest.has("_initialize") {
            guest.call("_initialize")?;
        } else if guest.has("__wasm_call_ctors") {
            guest.call("__wasm_call_ctors")?;
        }
        guest.call(program::START)?;
        Ok(guest)
    }

    fn export(&self, name: &str) -> Option<Function> {
        Reflect::get(&self.exports, &name.into())
            .ok()?
            .dyn_into()
            .ok()
    }

    fn has(&self, name: &str) -> bool {
        self.export(name).is_some()
    }

    /// Runs the export `name` to its end, or says why it trapped or panicked.
    fn call(&mut self, name: &str) -> Result<(), String> {
        if self.stopped {
            return Err("the root stopped".to_owned());
        }
        let export = self
            .export(name)
            .ok_or_else(|| format!("the root exports no {name}"))?;
        export
            .call0(&JsValue::UNDEFINED)
            .map(drop)
            .map_err(|error| {
                self.stopped = true;
                self.transport
                    .panicked
                    .borrow_mut()
                    .take()
                    .unwrap_or_else(|| format!("the root trapped: {}", describe(&error)))
            })
    }

    fn stop(&mut self) {
        if !self.stopped && self.has(program::SHUTDOWN) {
            let _ = self.call(program::SHUTDOWN);
        }
        self.stopped = true;
        // The shim lets go of its device, canvases, memory and wake, and the page may link
        // another root.
        if let Some(shim) = self.shim.take() {
            call_shim(&shim, "stop", &[]);
            LINKED.set(false);
        }
    }
}

impl Inline for PageGuest {
    fn deliver(&mut self, frames: Vec<Vec<u8>>) {
        self.transport.inbox.borrow_mut().extend(frames);
    }

    fn step(&mut self) -> Result<(), String> {
        self.call(program::STEP)
    }

    fn take_outbound(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut *self.transport.outbox.borrow_mut())
    }

    fn take_wake(&mut self) -> bool {
        self.transport.woken.replace(false)
    }

    fn woken(&self) -> bool {
        self.transport.woken.get()
    }

    fn read_file(core: &mut Core<Self>, path: &str, reply: FileReply) {
        let url = core.sandbox.host().shipped.url(path);
        let id = core.guest.id;
        wasm_bindgen_futures::spawn_local(async move {
            let read = match url {
                Ok(url) => fetched(&url).await,
                Err(why) => Err(why),
            };
            let read = read.map(|bytes| Uint8Array::new(&bytes).to_vec());
            if let Some(shared) = root(id) {
                reply.send(&mut shared.core.borrow_mut().connection, &read);
                ring(id);
            }
        });
    }

    fn keep_storage(core: &mut Core<Self>, ask: bool, reply: crate::Reply<KeptStorage>) {
        let id = core.guest.id;
        wasm_bindgen_futures::spawn_local(async move {
            let kept = match keep_storage(ask).await {
                true => KeptStorage::Kept,
                false => KeptStorage::MayGo,
            };
            if let Some(shared) = root(id) {
                reply.send(&mut shared.core.borrow_mut().connection, &kept);
                ring(id);
            }
        });
    }

    fn free_storage(core: &mut Core<Self>, reply: crate::Reply<Option<u64>>) {
        let id = core.guest.id;
        wasm_bindgen_futures::spawn_local(async move {
            let free = free_storage().await;
            if let Some(shared) = root(id) {
                reply.send(&mut shared.core.borrow_mut().connection, &free);
                ring(id);
            }
        });
    }
}

/// What the browser's storage object of this origin answers to its method `name`.
async fn of_storage(name: &str) -> Option<JsValue> {
    let storage = held(&held(&js_sys::global(), "navigator")?, "storage")?;
    let method = held(&storage, name)?.dyn_into::<js_sys::Function>().ok()?;
    let answer = method.call0(&storage).ok()?;
    let answer = answer.dyn_into::<js_sys::Promise>().ok()?;
    wasm_bindgen_futures::JsFuture::from(answer).await.ok()
}

fn held(of: &JsValue, name: &str) -> Option<JsValue> {
    Reflect::get(of, &JsValue::from_str(name))
        .ok()
        .filter(|value| !value.is_undefined() && !value.is_null())
}

/// How many bytes more the browser lets this origin keep (`estimate()`), about.
async fn free_storage() -> Option<u64> {
    let estimate = of_storage("estimate").await?;
    let bytes = |name: &str| held(&estimate, name)?.as_f64();
    Some((bytes("quota")? - bytes("usage")?).max(0.0) as u64)
}

/// Whether the browser keeps this origin's storage rather than evict it under pressure
/// (`navigator.storage.persisted()`), asking it to first if `ask` (`persist()`): false when it
/// refuses or cannot say.
async fn keep_storage(ask: bool) -> bool {
    let is = async |name| {
        let answered = of_storage(name).await;
        answered.and_then(|kept| kept.as_bool()).unwrap_or(false)
    };
    is("persisted").await || ask && is("persist").await
}

fn describe(error: &JsValue) -> String {
    error
        .dyn_ref::<js_sys::Error>()
        .map(|error| String::from(error.message()))
        .or_else(|| error.as_string())
        .unwrap_or_else(|| "the browser gave no reason".to_owned())
}

/// Whether `module` imports no more than a pure guest does: its transport and WASI.
fn pure(module: &WebAssembly::Module) -> bool {
    WebAssembly::Module::imports(module).iter().all(|wanted| {
        let module = Reflect::get(&wanted, &"module".into())
            .ok()
            .and_then(|module| module.as_string());
        matches!(
            module.as_deref(),
            Some(host::MODULE) | Some(be_wasm_pure_wasi::MODULE)
        )
    })
}

/// The answer to a fetch of `url`.
async fn answered(url: &str) -> Result<web_sys::Response, String> {
    let window = web_sys::window().ok_or("the root runs only on a page")?;
    let fetched = JsFuture::from(window.fetch_with_str(url))
        .await
        .map_err(|error| format!("{url} could not be fetched: {}", describe(&error)))?;
    let response: web_sys::Response = fetched.unchecked_into();
    if !response.ok() {
        return Err(format!("{url} could not be fetched: {}", response.status()));
    }
    Ok(response)
}

/// What `url` holds, as an ArrayBuffer.
async fn fetched(url: &str) -> Result<JsValue, String> {
    let unread = |error| format!("{url} could not be read: {}", describe(&error));
    let bytes = answered(url).await?.array_buffer().map_err(unread)?;
    JsFuture::from(bytes).await.map_err(unread)
}

/// The module at `url`, compiled as it streams, and its bytes, as an ArrayBuffer: the one the page
/// began to compile ahead (be-wasm-guest-host's `ahead`), if it did.
async fn compiled(url: &str) -> Result<(WebAssembly::Module, JsValue), String> {
    if let Some(ahead) = be_wasm_guest_host::web::ahead(url) {
        let ahead = JsFuture::from(ahead)
            .await
            .map_err(|error| describe(&error))?;
        let field = |key: &str| be_wasm_guest_host::web::get(&ahead, key);
        return Ok((field("module").unchecked_into(), field("bytes")));
    }
    let response = answered(url).await?;
    let bytes = response
        .clone()
        .and_then(|copy| copy.array_buffer())
        .map_err(|error| format!("{url} could not be read: {}", describe(&error)))?;
    let compiling = WebAssembly::compile_streaming(&js_sys::Promise::resolve(
        response.unchecked_ref::<JsValue>(),
    ));
    // Both read at once: a copy read after the other would hold it all until then.
    let read = JsFuture::from(js_sys::Promise::all(&js_sys::Array::of2(
        &bytes, &compiling,
    )))
    .await
    .map_err(|error| format!("{url} is not a valid module: {}", describe(&error)))?;
    let read: js_sys::Array = read.unchecked_into();
    Ok((read.get(1).unchecked_into(), read.get(0)))
}

/// `url` made absolute against the page's base address, as `fetch` resolves it.
fn absolute(url: &str) -> Result<String, String> {
    let base = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.base_uri().ok().flatten())
        .ok_or("the root runs only on a page")?;
    web_sys::Url::new_with_base(url, &base)
        .map(|url| url.href())
        .map_err(|error| format!("{url} is no address: {}", describe(&error)))
}

/// Calls the gpu shim's export `name` with `arguments`: what it answered, or nothing if it has
/// no such export or threw.
fn call_shim(shim: &JsValue, name: &str, arguments: &[JsValue]) -> Option<JsValue> {
    let export: Function = Reflect::get(shim, &name.into()).ok()?.dyn_into().ok()?;
    export
        .apply(shim, &arguments.iter().collect::<js_sys::Array>())
        .ok()
}

/// WASI's `clock_time_get` for a linked root: the time of the clock `id` (the wall clock, else
/// the page's monotonic one), in nanoseconds, written at `at` in its memory. Answers the errno.
fn clock_time(transport: &Transport, id: u64, at: u32) -> i32 {
    const REALTIME: u64 = 0;
    let milliseconds = match id {
        REALTIME => js_sys::Date::now(),
        _ => Reflect::get(&js_sys::global(), &"performance".into())
            .ok()
            .and_then(|performance| performance.dyn_into::<web_sys::Performance>().ok())
            .map_or(0.0, |performance| performance.now()),
    };
    let nanoseconds = (milliseconds * 1_000_000.0) as u64;
    let Some(memory) = transport.memory.borrow().clone() else {
        return be_wasm_pure_wasi::EBADF;
    };
    match be_wasm_pure_wasi::Memory::write(&mut PageMemory(memory), at, &nanoseconds.to_le_bytes())
    {
        Ok(()) => be_wasm_pure_wasi::SUCCESS,
        Err(_) => be_wasm_pure_wasi::EBADF,
    }
}
