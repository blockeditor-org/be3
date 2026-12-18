use std::{
    cell::RefCell,
    collections::{BTreeMap, VecDeque},
    convert::Infallible,
    rc::Rc,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use wasm_bindgen::{JsCast, prelude::*};

mod audio;

use crate::{Channel, Event, Presented, Produced, Received, StepTime, Wake};

const WORKER_SOURCE: &str = concat!(include_str!("guest.js"), "\nserve();\n");

/// What a staged app's worker answers at its end beside its frames (`be3:capabilities`), with
/// the capabilities shim that `guest.js` loads for it.
#[derive(Clone, Debug, Default)]
pub struct Grants {
    /// The browser's WebSockets and `fetch`, from its worker.
    pub net: bool,
    /// Sleeping on the clock WASI reads to it as its monotonic one.
    pub timers: bool,
    /// Sound, played by the page over Web Audio (`audio`).
    pub audio: bool,
    /// Where the page holds that clock as it starts, in milliseconds, while its frame clock is
    /// stopped: the worker then reads it there until told otherwise (a `clock` message).
    pub held_clock: Option<f64>,
    /// The directory of the origin private file system its WASI reaches as `/data`, which the
    /// files.js worker of that directory answers (be-host's `web/files.js`, staged beside the
    /// extension that links it), shared by every guest granted it (`Files`).
    pub files: Option<String>,
    /// The sandbox, as be-wasm-sandbox-host hands it on (its `web::granted_sandbox`), which the
    /// shim serves with the rest.
    pub sandbox: Option<JsValue>,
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
}

impl<P> Default for Inbox<P> {
    fn default() -> Self {
        Self {
            events: VecDeque::new(),
            woken: false,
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
    /// Starts the app at `url` in a worker of its own, instantiated by the script `extension`,
    /// such as be-host's `./app.js`; both are resolved against the page, wherever the app lies.
    pub fn start(
        url: &str,
        extension: &str,
        grants: Option<Grants>,
        wake: Wake,
        waiting: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let message = message("start");
        set(&message, "url", &absolute(url).into());
        set(&message, "extension", &absolute(extension).into());
        let mut files = None;
        let mut audio = None;
        let transfer = js_sys::Array::new();
        if let Some(grants) = grants {
            let granted = js_sys::Object::new();
            set(&granted, "net", &grants.net.into());
            set(&granted, "timers", &grants.timers.into());
            if grants.audio {
                let channel = web_sys::MessageChannel::new()
                    .map_err(|_| "the guest's sound could not be connected".to_owned())?;
                audio = Some(audio::Served::new(&channel.port1()));
                set(&granted, "audio", &channel.port2());
                transfer.push(&channel.port2());
            }
            if let Some(held) = grants.held_clock {
                set(&granted, "heldClock", &held.into());
            }
            if let Some(sandbox) = &grants.sandbox {
                set(&granted, "sandbox", sandbox);
            }
            if let Some(directory) = &grants.files {
                let (joined, port) = Files::join(extension, directory)?;
                set(&granted, "files", &port);
                transfer.push(&port);
                files = Some(joined);
            }
            set(&message, "grants", &granted.into());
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

    /// Starts the pure guest (projects/be3/guides/app_libraries.md, Pure guests) at `url`, such as a type
    /// module, in a worker of its own, which instantiates it itself and draws its randomness from
    /// `seed`.
    pub fn start_pure(
        url: &str,
        seed: [u8; 32],
        wake: Wake,
        waiting: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let message = message("start");
        set(&message, "url", &absolute(url).into());
        set(
            &message,
            "seed",
            &js_sys::Uint8Array::from(&seed[..]).into(),
        );
        Self::starting(&message, &js_sys::Array::new(), wake, waiting)
    }

    /// Starts a pure guest (projects/be3/guides/app_libraries.md, Pure guests) of `module`, which the page
    /// compiled, in a worker of its own: the worker instantiates it as it is, answering only its
    /// transport, its WASI with its randomness from `seed` and, if it imports one, a memory it
    /// makes of `memory`'s pages, initial and maximum, so it needs no extension and fetches
    /// nothing.
    pub fn start_module(
        module: &js_sys::WebAssembly::Module,
        memory: Option<(u64, u64)>,
        seed: [u8; 32],
        wake: Wake,
        waiting: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let message = message("start");
        set(&message, "module", module);
        set(
            &message,
            "seed",
            &js_sys::Uint8Array::from(&seed[..]).into(),
        );
        if let Some((initial, maximum)) = memory {
            let pages = js_sys::Object::new();
            set(&pages, "initial", &(initial as f64).into());
            set(&pages, "maximum", &(maximum as f64).into());
            set(&message, "memory", &pages);
        }
        Self::starting(&message, &js_sys::Array::new(), wake, waiting)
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
    pub fn regrant_audio(&mut self, given: bool) -> Result<Option<web_sys::MessagePort>, String> {
        self.audio = None;
        if !given {
            return Ok(None);
        }
        let channel = web_sys::MessageChannel::new()
            .map_err(|_| "the guest's sound could not be connected".to_owned())?;
        self.audio = Some(audio::Served::new(&channel.port1()));
        Ok(Some(channel.port2()))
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
}

/// A guest's place among those the files.js worker of its directory answers: the worker lets go
/// of what the guest held open once dropped, and ends with its last guest.
struct Files {
    key: (String, String),
    guest: u32,
}

impl Files {
    /// Joins the files.js worker staged beside `extension` that answers from `directory` of the
    /// origin private file system as `/data`, started if none runs, and answers the port the
    /// guest's worker is handed: files.js sends the channel it made (be-host's wasi.js,
    /// `bindFiles`) through it, so this side needs to know nothing of its shape.
    fn join(extension: &str, directory: &str) -> Result<(Self, web_sys::MessagePort), String> {
        let refused = |_| "the guest's files worker could not be started".to_owned();
        let url = web_sys::Url::new_with_base("./files.js", &absolute(extension))
            .map_err(|_| "the guest's files worker could not be addressed".to_owned())?
            .href();
        let key = (url, directory.to_owned());
        FILES.with_borrow_mut(|running| {
            if !running.contains_key(&key) {
                running.insert(key.clone(), start_files(&key.0)?);
            }
            let files = running.get_mut(&key).expect("started above");
            let guest = files.next;
            files.next = files.next.wrapping_add(1);
            let channel = web_sys::MessageChannel::new().map_err(refused)?;
            let message = js_sys::Object::new();
            set(&message, "port", &channel.port1());
            set(&message, "guest", &guest.into());
            set(&message, "directory", &JsValue::from_str(directory));
            set(&message, "preopen", &JsValue::from_str("/data"));
            files
                .worker
                .post_message_with_transfer(&message, &js_sys::Array::of1(&channel.port1()))
                .map_err(refused)?;
            files.guests.borrow_mut().insert(guest, None);
            Ok((
                Self {
                    key: key.clone(),
                    guest,
                },
                channel.port2(),
            ))
        })
    }

    /// Has `failed` hear it if its files worker fails.
    fn on_failure(&self, failed: Failed) {
        FILES.with_borrow(|running| {
            if let Some(files) = running.get(&self.key)
                && let Some(heard) = files.guests.borrow_mut().get_mut(&self.guest)
            {
                *heard = Some(failed);
            }
        });
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let ended = FILES.with_borrow_mut(|running| {
            let files = running.get_mut(&self.key)?;
            files.guests.borrow_mut().remove(&self.guest);
            let leave = js_sys::Object::new();
            set(&leave, "leave", &self.guest.into());
            let _ = files.worker.post_message(&leave);
            if !files.guests.borrow().is_empty() {
                return None;
            }
            running.remove(&self.key)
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
        painted: get(data, "painted").is_truthy(),
        took: StepTime {
            step: milliseconds(data, "step"),
            gpu: milliseconds(data, "gpu"),
            submit: milliseconds(data, "submit"),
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
            "ready" => Event::Ready(produced(&data)),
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
        let quiet = event.quiet(woken);
        let mut held = inbox.borrow_mut();
        held.woken |= woken;
        held.events.push_back(event);
        drop(held);
        if crate::wakes(quiet, &waiting) {
            wake();
        }
    }) as Box<dyn FnMut(web_sys::MessageEvent)>);
    worker.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
    onmessage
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
