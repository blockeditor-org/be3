use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, VecDeque},
    convert::Infallible,
    rc::Rc,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use wasm_bindgen::{JsCast, prelude::*};

mod audio;
pub use audio::Sound;

use crate::{Channel, Event, Presented, Produced, Received, StepTime, Wake};

const WORKER_SOURCE: &str = concat!(
    include_str!("fetch_module.js"),
    include_str!("guest.js"),
    "\nserve();\n"
);

/// What a worker answers at its instance's end beside its frames (`be3:capabilities`), with
/// the capabilities shim that `guest.js` loads for it.
#[derive(Clone, Default)]
pub struct Grants {
    /// The browser's WebSockets and `fetch`, from its worker.
    pub net: bool,
    /// Sleeping on the clock WASI reads to it as its monotonic one.
    pub timers: bool,
    /// Sound, played by the page over Web Audio (`audio`), and how this side reaches it.
    pub audio: Option<Sound>,
    /// Where the page holds that clock as it starts, in milliseconds, while its frame clock is
    /// stopped: the worker then reads it there until told otherwise (a `clock` message).
    pub held_clock: Option<f64>,
    /// The directory of the origin private file system its WASI reaches as `/data`, which the
    /// files.js worker of that directory answers (be-host's `web/files.js`, staged beside the
    /// extension that links it), shared by every guest granted it (`Files`), and how that worker
    /// is reached from here.
    pub files: Option<(String, ReachFiles)>,
    /// The sandbox, as be-wasm-sandbox-host hands it on (its `web::granted_sandbox`), which the
    /// shim serves with the rest.
    pub sandbox: Option<JsValue>,
}

/// The module a worker runs.
pub enum Code<'a> {
    /// The one at this URL, which the worker fetches and compiles, so the browser keeps its
    /// compiled code beside what it fetched, unless the page did ahead of it (`ahead`).
    Url(&'a str),
    /// One compiled already (be-wasm-sandbox-host's `compile`), and the pages, initial and
    /// maximum, of the memory it imports, if it does.
    Compiled {
        module: &'a js_sys::WebAssembly::Module,
        memory: Option<(u64, Option<u64>)>,
    },
}

/// How a worker runs its module.
pub enum Runs<'a> {
    /// As a pure guest (projects/be3/guides/app_libraries.md, Pure guests), which the worker
    /// instantiates as it is, its randomness drawn from this seed.
    Pure([u8; 32]),
    /// Linked by the script at the URL `extension`, such as be-host's `app.js`, with its
    /// capability calls answered as `grants` says.
    Linked { extension: &'a str, grants: Grants },
}

pub trait Pictures: Presented + Sized + 'static {
    fn read(report: &JsValue) -> Vec<Self>;
}

impl Pictures for Infallible {
    fn read(_report: &JsValue) -> Vec<Self> {
        Vec::new()
    }
}

struct Inbox<P> {
    events: VecDeque<Event<P>>,
    woken: bool,
    /// Whether the interfaces it was granted had work left as of its latest step.
    busy: bool,
    /// Whether its host heard that they had (`WebGuest::busy`), so it hears once they have not.
    awaited: bool,
}

impl<P> Default for Inbox<P> {
    fn default() -> Self {
        Self {
            events: VecDeque::new(),
            woken: false,
            busy: false,
            awaited: false,
        }
    }
}

pub struct WebGuest<P> {
    worker: web_sys::Worker,
    /// Its place among the guests the files.js worker of its directory answers, if it was
    /// granted files.
    files: Option<Files>,
    /// What plays its sound, if it was granted sound.
    audio: Option<audio::Served>,
    inbox: Rc<RefCell<Inbox<P>>>,
    _onmessage: Closure<dyn FnMut(web_sys::MessageEvent)>,
}

impl<P: Pictures> WebGuest<P> {
    /// Starts `code` in a worker of its own, its memory holding at most `memory_limit` bytes.
    pub fn start(
        code: Code<'_>,
        runs: Runs<'_>,
        memory_limit: usize,
        wake: Wake,
        waiting: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let message = message("start");
        set(&message, "limit", &(memory_limit as f64).into());
        let transfer = js_sys::Array::new();
        match code {
            Code::Url(url) => {
                let url = absolute(url);
                if let Some(compiled) = ahead(&url) {
                    let port = hand_on(compiled)?;
                    set(&message, "ahead", &port);
                    transfer.push(&port);
                }
                set(&message, "url", &url.into());
            }
            Code::Compiled { module, memory } => {
                set(&message, "module", module);
                if let Some((initial, maximum)) = memory {
                    let pages = js_sys::Object::new();
                    set(&pages, "initial", &(initial as f64).into());
                    if let Some(maximum) = maximum {
                        set(&pages, "maximum", &(maximum as f64).into());
                    }
                    set(&message, "memory", &pages);
                }
            }
        }
        let mut files = None;
        let mut audio = None;
        match runs {
            Runs::Pure(seed) => {
                set(
                    &message,
                    "seed",
                    &js_sys::Uint8Array::from(&seed[..]).into(),
                );
            }
            Runs::Linked { extension, grants } => {
                let extension = absolute(extension);
                set(&message, "extension", &extension.as_str().into());
                set(&message, LIBRARIES, &get(&js_sys::global(), LIBRARIES_HELD));
                let granted = js_sys::Object::new();
                set(&granted, "net", &grants.net.into());
                set(&granted, "timers", &grants.timers.into());
                if let Some(sound) = &grants.audio {
                    let (served, port) = serve_sound(sound)?;
                    audio = Some(served);
                    set(&granted, "audio", &port);
                    transfer.push(&port);
                }
                if let Some(held) = grants.held_clock {
                    set(&granted, "heldClock", &held.into());
                }
                if let Some((directory, reach)) = &grants.files {
                    let (joined, port) = Files::join(&extension, directory, reach)?;
                    set(&granted, "files", &port);
                    transfer.push(&port);
                    files = Some(joined);
                }
                if let Some(sandbox) = &grants.sandbox {
                    if let Some(files) = &files {
                        let port = files.nest(sandbox)?;
                        transfer.push(&port);
                    }
                    set(&granted, "sandbox", sandbox);
                }
                set(&message, "grants", &granted.into());
            }
        }
        // One that could not start leaves its files worker as it drops `files`.
        let mut started = Self::starting(&message, &transfer, Arc::clone(&wake), waiting)?;
        if let Some(files) = files {
            // A files worker that fails (one that could not load) fails the guest, whose start
            // waits for the channel it never sends.
            let inbox = Rc::clone(&started.inbox);
            files.on_failure(Box::new(move |why| {
                inbox.borrow_mut().events.push_back(Event::Failed(format!(
                    "the guest's files worker failed: {why}"
                )));
                wake();
            }));
            started.files = Some(files);
        }
        started.audio = audio;
        Ok(started)
    }

    fn starting(
        message: &js_sys::Object,
        transfer: &js_sys::Array,
        wake: Wake,
        waiting: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let worker = spawn()?;
        let inbox = Rc::new(RefCell::new(Inbox::default()));
        let onmessage = listen(&worker, Rc::clone(&inbox), wake, waiting);
        worker
            .post_message_with_transfer(message, transfer)
            .map_err(|_| "the guest's worker could not be started".to_owned())?;
        Ok(Self {
            worker,
            files: None,
            audio: None,
            inbox,
            _onmessage: onmessage,
        })
    }

    /// Gives the guest sound while it runs, or takes it back: the worker's end of a new channel
    /// to the page's Web Audio (`audio`) to hand it, or None as the page's end of the old one
    /// closes, with every stream it played.
    pub fn regrant_audio(
        &mut self,
        sound: Option<&Sound>,
    ) -> Result<Option<web_sys::MessagePort>, String> {
        self.audio = None;
        let Some(sound) = sound else {
            return Ok(None);
        };
        let (served, port) = serve_sound(sound)?;
        self.audio = Some(served);
        Ok(Some(port))
    }

    /// Has `sandbox`, the sandbox it is given while it runs, reach the files worker that answers
    /// it, if one does: the port to transfer with it (`Files::nest`).
    pub fn nest_files(&self, sandbox: &JsValue) -> Result<Option<web_sys::MessagePort>, String> {
        self.files
            .as_ref()
            .map(|files| files.nest(sandbox))
            .transpose()
    }

    /// Whether the interfaces the guest was granted had work left as of its latest step.
    /// Once it answered that they had, the guest wakes its host as they have none.
    pub fn busy(&self) -> bool {
        let mut inbox = self.inbox.borrow_mut();
        inbox.awaited |= inbox.busy;
        inbox.busy
    }

    pub fn post(&self, message: &js_sys::Object, transfer: Option<&JsValue>) -> bool {
        match transfer {
            Some(transfer) => self
                .worker
                .post_message_with_transfer(message, &js_sys::Array::of1(transfer)),
            None => self.worker.post_message(message),
        }
        .is_ok()
    }
}

impl<P> Drop for WebGuest<P> {
    fn drop(&mut self) {
        let _ = self.worker.post_message(&message("shutdown"));
        self.worker.terminate();
    }
}

/// What answers a worker's sound over `sound`, and the worker's end of its channel.
fn serve_sound(sound: &Sound) -> Result<(audio::Served, web_sys::MessagePort), String> {
    let channel = web_sys::MessageChannel::new()
        .map_err(|_| "the guest's sound could not be connected".to_owned())?;
    let served = audio::Served::new(sound, &channel.port1());
    Ok((served, channel.port2()))
}

/// What a guest whose files worker failed hears, with why.
type Failed = Box<dyn Fn(String)>;

/// A files.js worker and the guests it answers, by the id each is named by there.
struct FilesWorker {
    worker: web_sys::Worker,
    guests: Rc<RefCell<BTreeMap<u32, Option<Failed>>>>,
    next: u32,
    _failed: Closure<dyn FnMut(JsValue)>,
}

thread_local! {
    /// The files.js workers running, by the script and the directory each answers from: every
    /// guest granted a directory is answered by its one worker, so two live guests granted it
    /// reach the same files, as natively they reach the one directory.
    static FILES: RefCell<BTreeMap<(String, String), FilesWorker>> = RefCell::default();
    /// The ids given to the guests that joined through a port (`ReachFiles`).
    static JOINED: Cell<u32> = const { Cell::new(0) };
}

const FILES_PORT: &str = "filesPort";

/// How a guest spawned from here reaches the files worker that answers it. The page starts one
/// for each directory it grants; a guest's worker, whose guests are granted directories inside
/// its guest's own, has the worker that answers its guest answer them too, through the port the
/// sandbox came with (`Files::nest`).
#[derive(Clone, Default)]
pub struct ReachFiles(Option<web_sys::MessagePort>);

impl ReachFiles {
    /// As the guest handed `sandbox` does.
    pub fn from_sandbox(sandbox: &JsValue) -> Self {
        Self(get(sandbox, FILES_PORT).dyn_into().ok())
    }
}

/// A guest's place among those the files.js worker of its directory answers: the worker lets go
/// of what the guest held open once dropped, and ends with its last guest.
struct Files {
    /// The worker, among `FILES`, or the port it is reached through.
    worker: Result<web_sys::MessagePort, (String, String)>,
    guest: u32,
}

impl Files {
    /// Joins the files.js worker staged beside `extension` that answers from `directory` of the
    /// origin private file system as `/data`, reached as `reach` says and started if none runs,
    /// and answers the port the guest's worker is handed: files.js sends the channel it made
    /// (be-host's wasi.js, `bindFiles`) through it, so this side needs to know nothing of its
    /// shape.
    fn join(
        extension: &str,
        directory: &str,
        reach: &ReachFiles,
    ) -> Result<(Self, web_sys::MessagePort), String> {
        let joined = match &reach.0 {
            Some(port) => Self {
                worker: Ok(port.clone()),
                guest: JOINED.replace(JOINED.get().wrapping_add(1)),
            },
            None => {
                let url = web_sys::Url::new_with_base("./files.js", extension)
                    .map_err(|_| "the guest's files worker could not be addressed".to_owned())?
                    .href();
                let key = (url, directory.to_owned());
                let guest = FILES.with_borrow_mut(|running| {
                    if !running.contains_key(&key) {
                        running.insert(key.clone(), start_files(&key.0)?);
                    }
                    let files = running.get_mut(&key).expect("started above");
                    let guest = files.next;
                    files.next = files.next.wrapping_add(1);
                    files.guests.borrow_mut().insert(guest, None);
                    Ok::<_, String>(guest)
                })?;
                Self {
                    worker: Err(key),
                    guest,
                }
            }
        };
        let message = js_sys::Object::new();
        set(&message, "directory", &directory.into());
        set(&message, "preopen", &"/data".into());
        let port = joined.hand(&message, "port")?;
        Ok((joined, port))
    }

    /// Has the guests that `sandbox`, handed to this guest, spawns answered by its worker: the
    /// port they join through (`ReachFiles::from_sandbox`), set in `sandbox`, to transfer with it.
    fn nest(&self, sandbox: &JsValue) -> Result<web_sys::MessagePort, String> {
        let port = self.hand(&js_sys::Object::new(), "nest")?;
        set(sandbox.unchecked_ref(), FILES_PORT, &port);
        Ok(port)
    }

    /// Sends the worker `message` about this guest with one end of a new channel as `name`, and
    /// answers the other.
    fn hand(&self, message: &js_sys::Object, name: &str) -> Result<web_sys::MessagePort, String> {
        let refused = |_| "the guest's files worker could not be reached".to_owned();
        let channel = web_sys::MessageChannel::new().map_err(refused)?;
        set(message, name, &channel.port1());
        set(message, "guest", &self.guest.into());
        self.post(message, &js_sys::Array::of1(&channel.port1()))
            .map_err(refused)?;
        Ok(channel.port2())
    }

    fn post(&self, message: &js_sys::Object, transfer: &js_sys::Array) -> Result<(), JsValue> {
        match &self.worker {
            Ok(port) => port.post_message_with_transferable(message, transfer),
            Err(key) => FILES.with_borrow(|running| match running.get(key) {
                Some(files) => files.worker.post_message_with_transfer(message, transfer),
                None => Ok(()),
            }),
        }
    }

    /// Has `failed` hear it if its files worker fails, which one reached through a port fails the
    /// guest that handed the port for.
    fn on_failure(&self, failed: Failed) {
        let Err(key) = &self.worker else {
            return;
        };
        FILES.with_borrow(|running| {
            if let Some(files) = running.get(key)
                && let Some(heard) = files.guests.borrow_mut().get_mut(&self.guest)
            {
                *heard = Some(failed);
            }
        });
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let leave = js_sys::Object::new();
        set(&leave, "leave", &self.guest.into());
        let _ = self.post(&leave, &js_sys::Array::new());
        let Err(key) = &self.worker else {
            return;
        };
        let ended = FILES.with_borrow_mut(|running| {
            let files = running.get_mut(key)?;
            files.guests.borrow_mut().remove(&self.guest);
            let last = files.guests.borrow().is_empty();
            last.then(|| running.remove(key)).flatten()
        });
        if let Some(files) = ended {
            files.worker.set_onerror(None);
            files.worker.terminate();
        }
    }
}

/// Starts the files.js worker at `url`, which every guest that joins it (`Files::join`) names its
/// directory to, and fails each of them if it fails (it could not load).
fn start_files(url: &str) -> Result<FilesWorker, String> {
    let options = web_sys::WorkerOptions::new();
    options.set_type(web_sys::WorkerType::Module);
    let worker = web_sys::Worker::new_with_options(url, &options)
        .map_err(|_| "the guest's files worker could not be started".to_owned())?;
    let guests: Rc<RefCell<BTreeMap<u32, Option<Failed>>>> = Rc::default();
    let failed = Closure::<dyn FnMut(JsValue)>::new({
        let guests = Rc::clone(&guests);
        move |event: JsValue| {
            let why = get(&event, "message")
                .as_string()
                .unwrap_or_else(|| "it could not load".to_owned());
            for heard in guests.borrow().values().flatten() {
                heard(why.clone());
            }
        }
    });
    worker.set_onerror(Some(failed.as_ref().unchecked_ref()));
    Ok(FilesWorker {
        worker,
        guests,
        next: 0,
        _failed: failed,
    })
}

impl<P: Pictures> Channel for WebGuest<P> {
    type Presented = P;

    fn step(&mut self, frames: Vec<Vec<u8>>) -> bool {
        let buffers = js_sys::Array::new();
        for frame in frames {
            buffers.push(&js_sys::Uint8Array::from(frame.as_slice()).buffer());
        }
        let message = message("step");
        set(&message, "frames", &buffers);
        self.worker
            .post_message_with_transfer(&message, &buffers)
            .is_ok()
    }

    fn take_woken(&mut self) -> bool {
        std::mem::take(&mut self.inbox.borrow_mut().woken)
    }

    fn receive(&mut self) -> Received<P> {
        match self.inbox.borrow_mut().events.pop_front() {
            Some(event) => Received::Event(event),
            None => Received::Empty,
        }
    }
}

fn milliseconds(data: &JsValue, key: &str) -> Duration {
    Duration::from_secs_f64(get(data, key).as_f64().unwrap_or_default().max(0.0) / 1000.0)
}

fn produced<P: Pictures>(data: &JsValue) -> Produced<P> {
    Produced {
        outbound: js_sys::Array::from(&get(data, "frames"))
            .iter()
            .map(|frame| js_sys::Uint8Array::new(&frame).to_vec())
            .collect(),
        presented: P::read(data),
        // Only an app's extension reports the surfaces it let go of (be-host's app.js).
        released: get(data, "released")
            .dyn_ref::<js_sys::Array>()
            .map(|released| {
                released
                    .iter()
                    .filter_map(|surface| Some(surface.as_f64()? as u32))
                    .collect()
            })
            .unwrap_or_default(),
        // The page steps the guest for a wake of its own (`Channel::take_woken`).
        follows: false,
        painted: get(data, "painted").is_truthy(),
        took: StepTime {
            step: milliseconds(data, "step"),
            wall: milliseconds(data, "step"),
            core: None,
            gpu: milliseconds(data, "gpu"),
            submit: milliseconds(data, "submit"),
            painted: 0,
            thread: None,
        },
    }
}

fn listen<P: Pictures>(
    worker: &web_sys::Worker,
    inbox: Rc<RefCell<Inbox<P>>>,
    wake: Wake,
    waiting: Arc<AtomicBool>,
) -> Closure<dyn FnMut(web_sys::MessageEvent)> {
    let onmessage = Closure::wrap(Box::new(move |message: web_sys::MessageEvent| {
        let data = message.data();
        let kind = get(&data, "kind").as_string().unwrap_or_default();
        let event = match kind.as_str() {
            "wake" => {
                inbox.borrow_mut().woken = true;
                wake();
                return;
            }
            "ready" => {
                keep_libraries(&get(&data, LIBRARIES));
                Event::Ready(produced(&data))
            }
            "stepped" => Event::Stepped(produced(&data)),
            // A step the worker ran itself, with what its capability calls answered.
            "ran" => Event::Ran(produced(&data)),
            _ => Event::Failed(
                get(&data, "message")
                    .as_string()
                    .unwrap_or_else(|| "The guest's worker failed.".to_owned()),
            ),
        };
        let woken = get(&data, "woken").is_truthy();
        let busy = get(&data, "busy").is_truthy();
        let mut held = inbox.borrow_mut();
        // What its interfaces had left is done, which a host that asked waits for: to any other
        // it is nothing (a ping of the guest's own to its server, answered).
        held.busy = busy;
        let settles = !busy && std::mem::take(&mut held.awaited);
        let quiet = event.quiet(woken) && !settles;
        held.woken |= woken;
        held.events.push_back(event);
        drop(held);
        crate::pipe::heard(&get(&data, "crossed"));
        if crate::wakes(quiet, &waiting) {
            wake();
        }
    }) as Box<dyn FnMut(web_sys::MessageEvent)>);
    worker.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
    onmessage
}

/// The compiled libraries a worker is started with, and answers it had to fetch.
const LIBRARIES: &str = "libraries";

/// The global that holds, on the page and in each worker, the libraries linked guests share, by
/// identity: be-host's `web/dylink.js` links from it and adds what it fetches.
const LIBRARIES_HELD: &str = "be3Libraries";

/// Keeps the libraries a worker fetched for the ones started after it: the module is shared, not
/// copied, so each is fetched, hashed and compiled once.
fn keep_libraries(fetched: &JsValue) {
    let Some(fetched) = fetched.dyn_ref::<js_sys::Map>() else {
        return;
    };
    let global = js_sys::global();
    match get(&global, LIBRARIES_HELD).dyn_ref::<js_sys::Map>() {
        Some(held) => fetched.for_each(&mut |library, identity| {
            if !held.has(&identity) {
                held.set(&identity, &library);
            }
        }),
        None => set(&global, LIBRARIES_HELD, fetched),
    }
}

/// Takes the module at the absolute `url` that the page fetches and compiles ahead of what runs it
/// (be-host's app.js, `prepare`), if it does: a promise of its `module` and its `bytes`.
pub fn ahead(url: &str) -> Option<js_sys::Promise> {
    let held = get(&js_sys::global(), "be3Ahead");
    let held = held.dyn_ref::<js_sys::Map>()?;
    let compiled = held.get(&url.into()).dyn_into().ok()?;
    held.delete(&url.into());
    Some(compiled)
}

/// The port a worker hears what `compiled` (`ahead`) comes to on, or its `error`.
fn hand_on(compiled: js_sys::Promise) -> Result<web_sys::MessagePort, String> {
    let channel =
        web_sys::MessageChannel::new().map_err(|_| "the page has no MessageChannel".to_owned())?;
    let (port, failing) = (channel.port1(), channel.port1());
    let done = Closure::once_into_js(move |compiled: JsValue| {
        let moved = js_sys::Array::of1(&get(&compiled, "bytes"));
        let _ = port.post_message_with_transferable(&compiled, &moved);
    });
    let failed = Closure::once_into_js(move |error: JsValue| {
        let message = js_sys::Object::new();
        set(&message, "error", &get(&error, "message"));
        let _ = failing.post_message(&message);
    });
    let then: js_sys::Function = get(&compiled, "then").unchecked_into();
    then.call2(&compiled, &done, &failed)
        .map_err(|_| "the module the page compiles could not be waited for".to_owned())?;
    Ok(channel.port2())
}

fn spawn() -> Result<web_sys::Worker, String> {
    let source = js_sys::Array::of1(&WORKER_SOURCE.into());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("text/javascript");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&source, &options)
        .map_err(|_| "the guest's worker could not be assembled".to_owned())?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|_| "the guest's worker could not be addressed".to_owned())?;
    let options = web_sys::WorkerOptions::new();
    options.set_type(web_sys::WorkerType::Module);
    let worker = web_sys::Worker::new_with_options(&url, &options)
        .map_err(|_| "the guest's worker could not be started".to_owned());
    let _ = web_sys::Url::revoke_object_url(&url);
    worker
}

/// `url` made absolute against the page's base, or a worker's location.
pub fn absolute(url: &str) -> String {
    let base = match web_sys::window() {
        Some(window) => window
            .document()
            .and_then(|document| document.base_uri().ok().flatten())
            .unwrap_or_default(),
        None => js_sys::Reflect::get(&js_sys::global(), &"location".into())
            .and_then(|location| js_sys::Reflect::get(&location, &"href".into()))
            .ok()
            .and_then(|href| href.as_string())
            .unwrap_or_default(),
    };
    web_sys::Url::new_with_base(url, &base)
        .map(|url| url.href())
        .unwrap_or_else(|_| url.to_owned())
}

pub fn message(kind: &str) -> js_sys::Object {
    let message = js_sys::Object::new();
    set(&message, "kind", &kind.into());
    message
}

pub fn set(object: &js_sys::Object, key: &str, value: &JsValue) {
    let _ = js_sys::Reflect::set(object, &key.into(), value);
}

pub fn get(object: &JsValue, key: &str) -> JsValue {
    js_sys::Reflect::get(object, &key.into()).unwrap_or(JsValue::UNDEFINED)
}
