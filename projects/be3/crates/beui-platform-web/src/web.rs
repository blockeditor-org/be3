use std::cell::{Cell, RefCell};
use std::error::Error;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;
use std::time::{Duration, Instant};

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;

use be_lib_geometry::{Pos2, pos2, vec2};
use be_lib_ui_types::ClipItem;
use be_lib_ui_types::WindowId;
use be_lib_ui_types::clipboard::{ClipFormat as _, formats};
use be_lib_ui_types::{
    CursorIcon, ImeArea, ImeEvent, Input, Modifiers, Pen, PenPhase, PointerButton, TouchId,
    TouchPhase,
};
use be_lib_ui_types::{DroppedFile, FileSource, Key, Keyboard};
use be_lib_window_system::app::{App, Lifecycle, SafeArea, Waker};
use be_lib_window_system::clip::{Clip, HeldClip};
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::event::Event;
use be_lib_window_system::event::FileDrag;
use be_lib_window_system::file_picker::{FilePickAnswer, FilePickRequest};
use be_lib_window_system::file_saver::{FileSaveAnswer, FileSaveRequest};
use be_lib_window_system::links::Unopened;
use be_lib_window_system::opened::Openings;
use be_lib_window_system::platform::{Platform, PlatformHandle, Running, Surface};
use be_lib_window_system::window::{Appearance, Readiness, WindowReports, WindowState};

use crate::lock::Lock;
use beui_web_input::ime_mirror::{ImeInput, ImeMirror};
use beui_web_input::keys::keystroke;
use beui_web_input::preferences::{MEDIA, preferences};
use beui_web_input::room::Room;
use beui_web_input::wheel::{Pinch, wheel};

/// The web page's window system: one window, the element with the id it is given, which it
/// draws into through a canvas in it (the element itself if it is one).
pub struct Web {
    element_id: String,
}

impl Web {
    pub fn new(element_id: impl Into<String>) -> Self {
        Self {
            element_id: element_id.into(),
        }
    }
}

impl Platform for Web {
    fn name(&self) -> &'static str {
        "web"
    }

    fn run(self: Box<Self>, app: Box<dyn App>) -> Running {
        Box::pin(async move { run(&self.element_id, app).await })
    }
}

struct Pending {
    inputs: RefCell<Vec<Event>>,
    scheduled: Cell<bool>,
}

thread_local! {
    static INPUT: Pending = const { Pending {
        inputs: RefCell::new(Vec::new()),
        scheduled: Cell::new(false),
    } };
    static RUNNER: RefCell<Option<Rc<RefCell<Runner>>>> = const { RefCell::new(None) };
    static FRAME: RefCell<Option<Closure<dyn FnMut()>>> = const { RefCell::new(None) };
    static TIMER: RefCell<Option<Closure<dyn FnMut()>>> = const { RefCell::new(None) };
    static TIMEOUT: Cell<Option<i32>> = const { Cell::new(None) };
    static MIRROR: RefCell<ImeMirror> = RefCell::new(ImeMirror::default());
    static ASKED: Cell<Asked> = const { Cell::new(Asked { presses: None, left: false }) };
    /// How far the screen's edges are covered (`watch_insets`).
    static INSETS: Cell<SafeArea> = Cell::new(SafeArea::default());
    /// Whether the on-screen keyboard lies over the page, which is as high as it leaves (`fit`).
    static OVER: Cell<bool> = const { Cell::new(false) };
    static ROOM: Cell<Room> = Cell::new(Room::default());
    /// How many presses and keys came that end a paste asked for before (`AskedPaste`).
    static PRESSES: Cell<u64> = const { Cell::new(0) };
    static AWAY: RefCell<Away> = const { RefCell::new(Away {
        since_blur: false,
        waiting: Vec::new(),
    }) };
    static LEAVING: Cell<bool> = const { Cell::new(false) };
    static CLIPBOARD_KEYS: Cell<bool> = const { Cell::new(false) };
    static PASTE_FORMATS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static PLAIN_PASTE: Cell<bool> = const { Cell::new(false) };
    static HELD: RefCell<HeldClip> = RefCell::new(HeldClip::default());
    static PINCH: RefCell<Pinch> = RefCell::new(Pinch::default());
    static LOCK: RefCell<Lock> = RefCell::new(Lock::default());
    static TOUCHES: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
}

/// What last brought up the on-screen keyboard.
#[derive(Clone, Copy)]
struct Asked {
    /// The presses that had asked for it (`Keyboard::Shown`), while the field with the focus wants
    /// it.
    presses: Option<u32>,
    /// Whether the page lost the focus since, as iOS's Done has it: the field that has it again
    /// after the next touch, wherever that is, did not ask anew.
    left: bool,
}

/// Whether the page lost the system's focus and no frame ran with it since, and what waits for it.
struct Away {
    since_blur: bool,
    waiting: Vec<futures_channel::oneshot::Sender<()>>,
}

/// A paste someone asked for just now.
///
/// A browser may ask them whether the page may read the clipboard, in a prompt that takes the
/// page's focus, and answers as the prompt goes, when nothing in the page has the keyboard for a
/// paste to land in yet. A press since, or a key as the page has its focus again, may have moved
/// the keyboard elsewhere: the page hears none of the prompt's own.
struct AskedPaste(u64);

impl AskedPaste {
    fn now() -> Self {
        Self(PRESSES.get())
    }

    /// Waits until a frame ran with the page's focus. Whether the paste may still land.
    async fn lands(self) -> bool {
        let back = AWAY.with_borrow_mut(|away| {
            away.since_blur.then(|| {
                let (sender, back) = futures_channel::oneshot::channel();
                away.waiting.push(sender);
                back
            })
        });
        if let Some(back) = back {
            // The browser may have told of no focus.
            schedule();
            let _ = back.await;
        }
        self.0 == PRESSES.get()
    }

    /// `item`, once the paste of it may land, if it still does.
    async fn landed(self, item: Option<ClipItem>) -> Option<ClipItem> {
        let item = item?;
        self.lands().await.then_some(item)
    }
}

/// What `clip` holds of the first of the `wanted` formats it has.
async fn resolved(clip: &Clip, wanted: &[String]) -> Option<ClipItem> {
    let (sender, item) = futures_channel::oneshot::channel();
    clip.resolve(wanted, move |item| {
        let _ = sender.send(item);
    });
    item.await.ok().flatten()
}

/// What a paste event's `DataTransfer` held, read while the event lasts.
struct Transferred {
    text: Option<String>,
    html: Option<String>,
    files: Vec<web_sys::File>,
}

/// A paste: the clip this page copied while its text is still the
/// clipboard's; otherwise the first of the focus's formats the browser has. be3
/// formats come from the async clipboard, as `web ` types, where the browser
/// carries them (Chromium).
fn paste_from(data: &web_sys::DataTransfer) {
    let mut wanted = PASTE_FORMATS.with(|pastes| pastes.borrow().clone());
    if PLAIN_PASTE.replace(false) {
        wanted.retain(|format| format == formats::TEXT);
    }
    let get = |kind: &str| data.get_data(kind).ok().filter(|text| !text.is_empty());
    let transferred = Transferred {
        text: get("text").map(be_lib_window_system::clip::text_from_system),
        html: get("text/html"),
        files: data
            .files()
            .map(|files| {
                (0..files.length())
                    .filter_map(|index| files.get(index))
                    .collect()
            })
            .unwrap_or_default(),
    };
    let held = HELD.with(|held| {
        let mut held = held.borrow_mut();
        let ours = held.wrote(transferred.text.as_deref());
        held.current(ours).cloned()
    });
    let asked = AskedPaste::now();
    wasm_bindgen_futures::spawn_local(async move {
        let item = match held {
            Some(clip) => resolved(&clip, &wanted).await,
            None => transferred_item(&wanted, transferred).await,
        };
        if let Some(item) = asked.landed(item).await {
            push(Input::Paste(item));
        }
    });
}

async fn transferred_item(wanted: &[String], transferred: Transferred) -> Option<ClipItem> {
    for format in wanted {
        let item = match format.as_str() {
            formats::TEXT => transferred.text.clone().map(ClipItem::text),
            formats::HTML => transferred
                .html
                .clone()
                .map(|html| ClipItem::new(formats::HTML, html.into_bytes())),
            formats::PNG => match transferred
                .files
                .iter()
                .find(|file| file.type_() == "image/png")
            {
                Some(file) => file_bytes(file).await.map(ClipItem::png),
                None => None,
            },
            formats::FILES if !transferred.files.is_empty() => {
                let mut files = Vec::new();
                for file in &transferred.files {
                    files.push(be_lib_ui_types::clipboard::ClipFile {
                        name: file.name(),
                        data: file_bytes(file).await?,
                    });
                }
                Some(be_lib_ui_types::clipboard::Files { files }.to_item())
            }
            format if formats::is_be3(format) => read_custom(format).await,
            _ => None,
        };
        if item.is_some() {
            return item;
        }
    }
    None
}

async fn file_bytes(file: &web_sys::File) -> Option<Vec<u8>> {
    let buffer = wasm_bindgen_futures::JsFuture::from(file.array_buffer())
        .await
        .ok()?;
    Some(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// `format` as the browser's `web ` custom type on the async clipboard.
async fn read_custom(format: &str) -> Option<ClipItem> {
    use js_sys::{Array, Function, Reflect};
    let web = format!("web {format}");
    if !supports(&web) {
        return None;
    }
    let clipboard = web_sys::window()?.navigator().clipboard();
    let read: Function = Reflect::get(&clipboard, &"read".into())
        .ok()?
        .dyn_into()
        .ok()?;
    let items = read.call0(&clipboard).ok()?;
    let items = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(items))
        .await
        .ok()?;
    for item in Array::from(&items).iter() {
        let types = Array::from(&Reflect::get(&item, &"types".into()).ok()?);
        if !types
            .iter()
            .any(|kind| kind.as_string().as_deref() == Some(&web))
        {
            continue;
        }
        let get: Function = Reflect::get(&item, &"getType".into())
            .ok()?
            .dyn_into()
            .ok()?;
        let blob = get.call1(&item, &web.as_str().into()).ok()?;
        let blob = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(blob))
            .await
            .ok()?;
        let buffer: Function = Reflect::get(&blob, &"arrayBuffer".into())
            .ok()?
            .dyn_into()
            .ok()?;
        let buffer = buffer.call0(&blob).ok()?;
        let buffer = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(buffer))
            .await
            .ok()?;
        return ClipItem::from_stored(format, &js_sys::Uint8Array::new(&buffer).to_vec());
    }
    None
}

/// Whether the browser's `ClipboardItem` takes the type `kind`.
fn supports(kind: &str) -> bool {
    use js_sys::{Function, Reflect};
    let Some(window) = web_sys::window() else {
        return false;
    };
    Reflect::get(&window, &"ClipboardItem".into())
        .ok()
        .and_then(|item| {
            let supports: Function = Reflect::get(&item, &"supports".into())
                .ok()?
                .dyn_into()
                .ok()?;
            supports.call1(&item, &kind.into()).ok()?.as_bool()
        })
        .unwrap_or(false)
}

fn push_event(event: Event) {
    INPUT.with(|pending| pending.inputs.borrow_mut().push(event));
    schedule();
}

/// Hands the app `input`, in CSS pixels, as it happens now.
fn push(input: Input) {
    push_at(input, Instant::now());
}

/// Hands the app `input`, in CSS pixels, as it happened at `at`: in the window's physical
/// pixels, at the device's pixel ratio.
fn push_at(input: Input, at: Instant) {
    let scale = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio()) as f32;
    push_event(Event::Input {
        window: WindowId::MAIN,
        input: match scale {
            1.0 => input,
            scale => input.scaled(scale),
        },
        at,
        scale,
    });
}

fn push_drag(drag: FileDrag) {
    push_event(Event::FileDrag {
        window: be_lib_ui_types::WindowId::MAIN,
        drag,
    });
}

fn push_sample(input: Input, sample: &web_sys::Event) {
    push_at(input, happened(sample));
}

fn happened(event: &web_sys::Event) -> Instant {
    let now = Instant::now();
    let ago = web_sys::window()
        .and_then(|window| window.performance())
        .map_or(0.0, |performance| performance.now() - event.time_stamp());
    match ago.is_finite() && ago > 0.0 {
        true => now
            .checked_sub(Duration::from_secs_f64(ago / 1000.0))
            .unwrap_or(now),
        false => now,
    }
}

fn schedule() {
    if INPUT.with(|input| input.scheduled.get()) {
        return;
    }
    let Some(window) = web_sys::window() else {
        return;
    };
    // A hidden page is given no animation frames, so what wakes it (an answer its program
    // waits on, a push its service worker asks about) runs on a task instead.
    let hidden = window.document().is_some_and(|document| document.hidden());
    let requested = FRAME.with(|frame| {
        frame.borrow().as_ref().is_some_and(|frame| match hidden {
            true => window
                .set_timeout_with_callback_and_timeout_and_arguments_0(
                    frame.as_ref().unchecked_ref(),
                    0,
                )
                .is_ok(),
            false => window
                .request_animation_frame(frame.as_ref().unchecked_ref())
                .is_ok(),
        })
    });
    INPUT.with(|input| input.scheduled.set(requested));
}

fn schedule_after(delay: Duration) {
    let Some(window) = web_sys::window() else {
        return;
    };
    if let Some(previous) = TIMEOUT.take() {
        window.clear_timeout_with_handle(previous);
    }
    let milliseconds = delay.as_millis().min(i32::MAX as u128) as i32;
    TIMER.with(|timer| {
        if let Some(timer) = timer.borrow().as_ref() {
            TIMEOUT.set(
                window
                    .set_timeout_with_callback_and_timeout_and_arguments_0(
                        timer.as_ref().unchecked_ref(),
                        milliseconds,
                    )
                    .ok(),
            );
        }
    });
}

/// The surface's box changed: draws at the new size before the page paints.
fn resized() {
    let runner = RUNNER.with(|runner| runner.borrow().clone());
    match runner {
        Some(runner) => match runner.try_borrow_mut() {
            Ok(mut runner) => runner.frame(),
            Err(_) => schedule(),
        },
        None => schedule(),
    }
}

fn run_frame() {
    INPUT.with(|input| input.scheduled.set(false));
    let runner = RUNNER.with(|runner| runner.borrow().clone());
    if let Some(runner) = runner {
        runner.borrow_mut().frame();
    }
}

struct Runner {
    app: Box<dyn App>,
    openings: Openings,
    platform: WebPlatform,
    size: (u32, u32),
    ratio: f32,
    /// Whether the page heard that the program is ready (`READY`).
    ready: bool,
    /// Hears how the program ended, once it did.
    ended: Option<futures_channel::oneshot::Sender<Result<(), String>>>,
}

/// What the page hears of the canvas once the program has all it says it waits for to show
/// (`Readiness::Ready`): a page may show that it loads over the canvas until then, for which it
/// need not hear that the program shows that too.
const READY: &str = "beui-ready";

/// What the page hears of the canvas once the program runs, showing something or not: what drive
/// asks is answered from here on.
const RUNNING: &str = "beui-running";

/// Writes the clip's ready representations the browser carries: plain text,
/// HTML and PNG everywhere, be3 formats as `web ` types holding their
/// `stored` bytes, refs and all, where supported.
fn write_clip(clip: &Clip) -> Result<(), wasm_bindgen::JsValue> {
    use js_sys::{Array, Function, Object, Reflect, Uint8Array};
    let window = web_sys::window().ok_or("no window")?;
    let Ok(item) = Reflect::get(&window, &"ClipboardItem".into())?.dyn_into::<Function>() else {
        let _ = window
            .navigator()
            .clipboard()
            .write_text(&clip.plain_text().unwrap_or_default());
        return Ok(());
    };
    let blob: Function = Reflect::get(&window, &"Blob".into())?.dyn_into()?;
    let record = Object::new();
    for ready in clip.ready_items() {
        let (kind, data) = match ready.format.as_str() {
            formats::TEXT | formats::HTML | formats::PNG => (ready.format.clone(), ready.data),
            format if formats::is_be3(format) && supports(&format!("web {format}")) => {
                (format!("web {format}"), ready.stored())
            }
            _ => continue,
        };
        let options = Object::new();
        Reflect::set(&options, &"type".into(), &kind.as_str().into())?;
        let parts = Array::of1(&Uint8Array::from(&data[..]));
        let data = Reflect::construct(&blob, &Array::of2(&parts, &options))?;
        Reflect::set(&record, &kind.as_str().into(), &data)?;
    }
    let item = Reflect::construct(&item, &Array::of1(&record))?;
    let clipboard = window.navigator().clipboard();
    let write: Function = Reflect::get(&clipboard, &"write".into())?.dyn_into()?;
    write.call1(&clipboard, &Array::of1(&item))?;
    Ok(())
}

struct WebPlatform {
    surface: web_sys::HtmlElement,
    /// What the page draws into: `surface` itself, or a canvas made in it.
    canvas: web_sys::HtmlCanvasElement,
    agent: web_sys::HtmlTextAreaElement,
    waker: Waker,
}

impl PlatformHandle for WebPlatform {
    fn waker(&self) -> Option<Waker> {
        Some(self.waker.clone())
    }

    fn surface(&self, window: WindowId) -> Option<Surface> {
        (window == WindowId::MAIN).then(|| Surface::Canvas(self.canvas.clone()))
    }

    fn window_size(&self, window: WindowId) -> Option<(u32, u32)> {
        (window == WindowId::MAIN).then(|| physical_size(&self.surface))
    }

    fn copy(&mut self, clip: Clip) {
        if let Err(error) = write_clip(&clip) {
            web_sys::console::warn_1(&error);
        }
        HELD.with(|held| held.borrow_mut().copy(clip));
    }

    fn share(&mut self, clip: Clip) {
        beui_web_input::share::share(&clip);
    }

    fn open_link(&mut self, url: &str) -> Result<(), Unopened> {
        beui_web_input::links::open(url)
    }

    fn has_share_sheet(&self) -> bool {
        beui_web_input::share::has_share_sheet()
    }

    fn paste(&mut self, wanted: &[String], answer: PasteAnswer) {
        let Some(window) = web_sys::window() else {
            return answer.send(None);
        };
        let read = window.navigator().clipboard().read_text();
        let wanted = wanted.to_vec();
        let asked = AskedPaste::now();
        wasm_bindgen_futures::spawn_local(async move {
            let text = wasm_bindgen_futures::JsFuture::from(read)
                .await
                .ok()
                .and_then(|text| text.as_string())
                .filter(|text| !text.is_empty())
                .map(be_lib_window_system::clip::text_from_system);
            let held = HELD.with(|held| {
                let mut held = held.borrow_mut();
                let ours = held.wrote(text.as_deref());
                held.current(ours).cloned()
            });
            let item = match held {
                Some(clip) => resolved(&clip, &wanted).await,
                None => {
                    let transferred = Transferred {
                        text,
                        html: None,
                        files: Vec::new(),
                    };
                    transferred_item(&wanted, transferred).await
                }
            };
            answer.send(asked.landed(item).await);
        });
    }

    fn shows_keyboard(&self) -> bool {
        true
    }

    fn delivers_paste_shortcut(&self) -> bool {
        true
    }

    fn pick_file(&mut self, request: FilePickRequest, answer: FilePickAnswer) {
        crate::file_picker::open(request, answer);
    }

    fn save_file(&mut self, request: FileSaveRequest, answer: FileSaveAnswer) {
        crate::file_saver::open(request, answer);
    }

    fn show_window(&mut self, _window: WindowId, state: &WindowState, shown: &WindowState) {
        CLIPBOARD_KEYS.set(state.requests.clipboard_keys);
        if state.requests.pastes != shown.requests.pastes {
            PASTE_FORMATS.with(|pastes| pastes.borrow_mut().clone_from(&state.requests.pastes));
        }
        if state.requests.cursor != shown.requests.cursor {
            let cursor = match state.requests.cursor {
                CursorIcon::Touch => {
                    be_lib_window_system::touch_cursor::css(CursorIcon::Touch.css())
                }
                cursor => cursor.css().to_owned(),
            };
            let _ = self.surface.style().set_property("cursor", &cursor);
        }
        if state.requests.pointer_locked != shown.requests.pointer_locked {
            LOCK.with(|lock| lock.borrow_mut().want(state.requests.pointer_locked));
            match state.requests.pointer_locked {
                true => self.surface.request_pointer_lock(),
                false => {
                    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
                        document.exit_pointer_lock();
                    }
                }
            }
        }
        self.mirror(state.requests.ime.as_ref());
        if state.requests.ime != shown.requests.ime {
            self.show_ime(state.requests.ime.as_ref());
        }
        if state.requests.keyboard_toggles != shown.requests.keyboard_toggles {
            self.toggle_keyboard();
        }
        if state.appearance != shown.appearance {
            show_appearance(&state.appearance);
        }
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        match fullscreen {
            true => {
                if let Some(root) = document.document_element() {
                    let _ = root.request_fullscreen();
                }
            }
            false => document.exit_fullscreen(),
        }
    }
}

impl WebPlatform {
    fn toggle_keyboard(&self) {
        show_keyboard(&self.agent, !keyboard_up(&self.agent));
    }

    /// Puts the hidden textarea at the caret, for the input method's window, and brings up the
    /// on-screen keyboard as a field asks for it, which goes once none does.
    fn show_ime(&self, ime: Option<&ImeArea>) {
        if let Some(area) = ime {
            let style = self.agent.style();
            let _ = style.set_property("left", &format!("{}px", area.cursor.min.x));
            let _ = style.set_property("top", &format!("{}px", area.cursor.max.y));
        }
        let presses = ime.and_then(|area| match area.keyboard {
            Keyboard::Shown { asks } => Some(asks),
            Keyboard::Held => None,
        });
        let asked = ASKED.get();
        if presses.is_none() && asked.left {
            return;
        }
        ASKED.set(Asked {
            presses,
            left: false,
        });
        if presses != asked.presses {
            show_keyboard(&self.agent, presses.is_some());
        }
    }

    fn mirror(&self, ime: Option<&ImeArea>) {
        let mirrored = MIRROR.with(|mirror| {
            let mut mirror = mirror.borrow_mut();
            let text = ime.and_then(|area| area.text.as_ref());
            mirror
                .sync(text)
                .then(|| (mirror.value().to_owned(), mirror.selection()))
        });
        if let Some((value, (start, end))) = mirrored {
            self.agent.set_value(&value);
            let _ = self.agent.set_selection_range(start, end);
        }
    }
}

impl Runner {
    fn frame(&mut self) {
        let Some(window) = web_sys::window() else {
            return;
        };
        if let Some(previous) = TIMEOUT.take() {
            window.clear_timeout_with_handle(previous);
        }
        let ratio = window.device_pixel_ratio() as f32;
        let (width, height) = physical_size(&self.platform.surface);
        let reports = &self.app.windows()[0].reports;
        if self.size != (width, height) {
            self.size = (width, height);
            reports.resized(width, height);
        }
        if self.ratio != ratio {
            self.ratio = ratio;
            reports.scaled(ratio);
        }
        reports.utc_offset(beui_web_input::time_zone::utc_offset());
        for opened in self.openings.take() {
            self.app.event(Event::Opened(opened));
        }
        for input in INPUT.with(|pending| pending.inputs.take()) {
            self.app.event(input);
        }
        // Asked of the page: a browser may miss telling of the focus it gave back.
        let returned = AWAY.with_borrow(|away| away.since_blur) && has_focus();
        let mut insets = INSETS.get();
        insets.keyboard = keyboard_over(&self.platform.agent) as f32 * self.ratio;
        if OVER.get() {
            // What covered the bottom edge is under the keyboard.
            insets.keyboard = (insets.keyboard - insets.bottom).max(0.0);
            insets.bottom = 0.0;
        }
        self.app.windows()[0].reports.covered(insets);
        let frame = self.app.frame(&mut self.platform);
        if returned {
            let waiting = AWAY.with_borrow_mut(|away| {
                away.since_blur = false;
                std::mem::take(&mut away.waiting)
            });
            for paste in waiting {
                let _ = paste.send(());
            }
        }
        let Some(frame) = frame else {
            if self.app.exited() {
                self.closed(&window);
            }
            return;
        };
        let presenting = frame.pending && self.app.present();
        let readiness = self.app.windows()[0].state.appearance.readiness;
        if !self.ready && !presenting && readiness == Readiness::Ready {
            self.ready = true;
            announce(&self.platform.surface, READY);
        }
        match frame.next(presenting) {
            // A timer counts in milliseconds.
            Some(wait) if wait.as_millis() == 0 => schedule(),
            Some(wait) => schedule_after(wait),
            None => {}
        }
    }
}

impl Runner {
    fn closed(&mut self, window: &web_sys::Window) {
        let outcome = self.app.outcome();
        let failed = outcome.is_err();
        if let Some(ended) = self.ended.take() {
            let _ = ended.send(outcome);
        }
        if !failed && !LEAVING.get() {
            let _ = window.close();
        }
    }
}

fn lifecycle(change: Lifecycle) {
    let runner = RUNNER.with(|runner| runner.borrow().clone());
    let Some(runner) = runner else {
        return;
    };
    let Ok(mut runner) = runner.try_borrow_mut() else {
        return;
    };
    runner.app.lifecycle(change);
    schedule();
}

fn close_requested(event: &web_sys::Event) {
    let runner = RUNNER.with(|runner| runner.borrow().clone());
    let Some(runner) = runner else {
        return;
    };
    // Borrowed as the event fires (it fired inside a frame): the program cannot be asked, so
    // the browser asks the person, as for a close the program would not allow.
    let leaves = runner
        .try_borrow_mut()
        .is_ok_and(|mut runner| runner.app.exited() || runner.app.close_requested());
    if leaves {
        LEAVING.set(true);
        return;
    }
    event.prevent_default();
    let _ = js_sys::Reflect::set(event, &"returnValue".into(), &"".into());
}

struct Wake {
    woken: AtomicBool,
    waker: futures_util::task::AtomicWaker,
}

struct Woken(Arc<Wake>);

impl Future for Woken {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut std::task::Context<'_>) -> Poll<()> {
        if self.0.woken.swap(false, Ordering::AcqRel) {
            return Poll::Ready(());
        }
        self.0.waker.register(context.waker());
        match self.0.woken.swap(false, Ordering::AcqRel) {
            true => Poll::Ready(()),
            false => Poll::Pending,
        }
    }
}

fn waker() -> Waker {
    let wake = Arc::new(Wake {
        woken: AtomicBool::new(false),
        waker: futures_util::task::AtomicWaker::new(),
    });
    let listened = wake.clone();
    wasm_bindgen_futures::spawn_local(async move {
        loop {
            Woken(listened.clone()).await;
            schedule();
        }
    });
    Waker::new(move || {
        wake.woken.store(true, Ordering::Release);
        wake.waker.wake();
    })
}

fn announce(surface: &web_sys::HtmlElement, event: &str) {
    let bubbles = web_sys::EventInit::new();
    bubbles.set_bubbles(true);
    if let Ok(event) = web_sys::Event::new_with_event_init_dict(event, &bubbles) {
        let _ = surface.dispatch_event(&event);
    }
}

fn show_appearance(appearance: &Appearance) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if let Some(title) = &appearance.title {
        document.set_title(title);
    }
    // Until then the page's own background shows.
    if appearance.readiness != Readiness::Nothing
        && let Some(body) = document.body()
    {
        let be_lib_window_system::window::Rgba([red, green, blue, alpha]) = appearance.clear_color;
        let color = format!("rgba({red},{green},{blue},{})", f32::from(alpha) / 255.0);
        let _ = body.style().set_property("background", &color);
        // What the system draws around the page: an installed one's title or status bar.
        let bars = document.query_selector("meta[name=theme-color]");
        if let Ok(Some(bars)) = bars {
            let _ = bars.set_attribute("content", &color);
        }
    }
}

pub fn request_frame() {
    schedule();
}

/// `element`'s size in physical pixels.
fn physical_size(element: &web_sys::HtmlElement) -> (u32, u32) {
    let ratio = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio()) as f32;
    let bounds = element.get_bounding_client_rect();
    let width = ((bounds.width() as f32) * ratio).round().max(1.0) as u32;
    let height = ((bounds.height() as f32) * ratio).round().max(1.0) as u32;
    (width, height)
}

/// The canvas `element` draws into: itself, or one made to fill it.
fn canvas_in(element: &web_sys::HtmlElement) -> Result<web_sys::HtmlCanvasElement, Box<dyn Error>> {
    if let Ok(canvas) = element.clone().dyn_into::<web_sys::HtmlCanvasElement>() {
        return Ok(canvas);
    }
    let canvas = element
        .owner_document()
        .ok_or("the element is not in a document")?
        .create_element("canvas")
        .map_err(|_| "could not create a canvas")?
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| "could not create a canvas")?;
    canvas
        .style()
        .set_css_text("display:block;width:100%;height:100%");
    element
        .append_child(&canvas)
        .map_err(|_| "could not add a canvas to the element")?;
    Ok(canvas)
}

async fn run(element_id: &str, mut app: Box<dyn App>) -> Result<(), Box<dyn Error>> {
    beui_web_input::keys::name_keys();
    let window = web_sys::window().ok_or("no browser window is available")?;
    let document = window
        .document()
        .ok_or("no browser document is available")?;
    let surface = document
        .get_element_by_id(element_id)
        .ok_or_else(|| format!("no element has the id {element_id}"))?
        .dyn_into::<web_sys::HtmlElement>()
        .map_err(|_| format!("the element {element_id} is not an html element"))?;
    let _ = surface.style().set_property("touch-action", "none");
    let agent = beui_web_input::text_agent(&document).ok_or("could not create the text input")?;
    document
        .body()
        .ok_or("the page has no body")?
        .append_child(&agent)
        .map_err(|_| "could not add the text input to the page")?;
    let canvas = canvas_in(&surface)?;
    let mut platform = WebPlatform {
        surface: surface.clone(),
        canvas,
        agent: agent.clone(),
        waker: waker(),
    };
    app.resumed(&mut platform)?;
    let reports = app.windows()[0].reports.clone();
    let (ended, end) = futures_channel::oneshot::channel();
    beui_web_input::opened::watch();
    let runner = Runner {
        app,
        openings: Openings::listen(platform.waker.clone()),
        platform,
        size: (0, 0),
        ratio: 0.0,
        ready: false,
        ended: Some(ended),
    };
    RUNNER.with(|slot| *slot.borrow_mut() = Some(Rc::new(RefCell::new(runner))));
    FRAME.with(|frame| *frame.borrow_mut() = Some(Closure::new(run_frame)));
    TIMER.with(|timer| {
        *timer.borrow_mut() = Some(Closure::new(|| {
            TIMEOUT.set(None);
            schedule();
        }))
    });
    listen(&window, &document, &surface, &agent, &reports)?;
    show_keyboard(&agent, false);
    let pointer = window.match_media("(pointer: fine)").ok().flatten();
    if pointer.is_some_and(|query| query.matches()) {
        let _ = agent.focus();
    }
    watch_preferences(&window, &reports)?;
    schedule();
    announce(&surface, RUNNING);
    Ok(end.await??)
}

/// The attribute the hidden textarea has, with `none`, while no field asks for the on-screen
/// keyboard. The textarea keeps the page's focus for a real keyboard's keys and the clipboard's
/// events all the same, and a browser brings up its keyboard for whatever text it focuses.
const KEYBOARD_KEPT_DOWN: &str = "inputmode";

/// Brings up the browser's on-screen keyboard for `agent`, or has it go. The focus is asked for
/// again though `agent` has it: that is what brings back in Chromium a keyboard the person closed.
/// iOS goes by the attribute alone.
fn show_keyboard(agent: &web_sys::HtmlTextAreaElement, shown: bool) {
    if shown {
        let _ = agent.remove_attribute(KEYBOARD_KEPT_DOWN);
        let _ = agent.focus();
    } else {
        let _ = agent.set_attribute(KEYBOARD_KEPT_DOWN, "none");
    }
}

/// Whether the on-screen keyboard is up for `agent`. Android's Back takes it down and tells the
/// page nothing but its new height: it covers some of the page's room (`Room`), which it takes from
/// the visual viewport alone on iOS, and on Android from the page
/// (`interactive-widget=resizes-content`).
fn keyboard_up(agent: &web_sys::HtmlTextAreaElement) -> bool {
    keyboard_over(agent) > 0.0
}

/// How much of the page's room the on-screen keyboard covers, in points: 0 where none is up
/// (`keyboard_up`).
fn keyboard_over(agent: &web_sys::HtmlTextAreaElement) -> f64 {
    let Some(seen) = web_sys::window().and_then(|window| window.visual_viewport()) else {
        return 0.0;
    };
    let mut room = ROOM.get();
    let (width, height) = (seen.width() * seen.scale(), seen.height() * seen.scale());
    let over = room.covered(width, height, !agent.has_attribute(KEYBOARD_KEPT_DOWN));
    ROOM.set(room);
    over
}

/// By how much a browser's two heights of a page may differ with nothing over it.
const ROUNDING: f64 = 10.0;

/// Fits the page into what the on-screen keyboard leaves of it, where the browser lays it over the
/// page rather than taking its room out of it (iOS), which nobody could pan to see the rest of. Such
/// a browser also moves the page to show the textarea the keyboard types into.
fn fit(agent: &web_sys::HtmlTextAreaElement) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let page = window.document().and_then(|page| page.document_element());
    let (Some(page), Some(seen)) = (page, window.visual_viewport()) else {
        return;
    };
    let height = seen.height() * seen.scale();
    // Learns the room as it changes.
    keyboard_up(agent);
    let laid_out = window.inner_height().ok();
    let laid_out = laid_out.and_then(|laid_out| laid_out.as_f64());
    let over = laid_out.is_some_and(|laid_out| laid_out - height > ROUNDING);
    let was = OVER.replace(over);
    let style = page.unchecked_ref::<web_sys::HtmlElement>().style();
    if over {
        let _ = style.set_property("height", &format!("{height}px"));
    } else {
        let _ = style.remove_property("height");
    }
    if over || was {
        window.scroll_to_with_x_and_y(0.0, 0.0);
    }
}

fn has_focus() -> bool {
    let document = web_sys::window().and_then(|window| window.document());
    document.is_some_and(|document| document.has_focus().unwrap_or(true))
}

fn focused(agent: &web_sys::HtmlTextAreaElement) -> bool {
    let agent: &web_sys::Element = agent;
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.active_element())
        .is_some_and(|active| &active == agent)
}

fn watch_preferences(
    window: &web_sys::Window,
    reports: &WindowReports,
) -> Result<(), Box<dyn Error>> {
    let report = {
        let (window, reports) = (window.clone(), reports.clone());
        move || reports.system_preferences(preferences(&window))
    };
    report();
    for media in MEDIA {
        let Some(list) = window.match_media(media).ok().flatten() else {
            continue;
        };
        let report = report.clone();
        on(&list, "change", move |_: web_sys::Event| {
            report();
            schedule();
        })?;
    }
    Ok(())
}

fn on<E: wasm_bindgen::convert::FromWasmAbi + 'static>(
    target: &web_sys::EventTarget,
    name: &str,
    handler: impl FnMut(E) + 'static,
) -> Result<(), Box<dyn Error>> {
    let closure = Closure::<dyn FnMut(E)>::new(handler);
    let options = web_sys::AddEventListenerOptions::new();
    options.set_passive(false);
    target
        .add_event_listener_with_callback_and_add_event_listener_options(
            name,
            closure.as_ref().unchecked_ref(),
            &options,
        )
        .map_err(|_| format!("could not listen for {name}"))?;
    closure.forget();
    Ok(())
}

fn position(surface: &web_sys::HtmlElement, event: &web_sys::Event) -> Pos2 {
    within(&surface.get_bounding_client_rect(), event)
}

fn within(bounds: &web_sys::DomRect, event: &web_sys::Event) -> Pos2 {
    let (x, y) = (
        client(event, "clientX").unwrap_or_default(),
        client(event, "clientY").unwrap_or_default(),
    );
    pos2((x - bounds.left()) as f32, (y - bounds.top()) as f32)
}

fn client(event: &web_sys::Event, axis: &str) -> Option<f64> {
    js_sys::Reflect::get(event, &axis.into()).ok()?.as_f64()
}

fn pointer_list(event: &web_sys::PointerEvent, method: &str) -> Vec<web_sys::PointerEvent> {
    let list = js_sys::Reflect::get(event, &method.into())
        .ok()
        .and_then(|function| function.dyn_into::<js_sys::Function>().ok())
        .and_then(|function| function.call0(event).ok());
    let Some(list) = list else {
        return Vec::new();
    };
    js_sys::Array::from(&list)
        .iter()
        .filter_map(|sample| sample.dyn_into().ok())
        .collect()
}

fn touching(id: i32, down: bool) {
    TOUCHES.with(|touches| {
        let mut touches = touches.borrow_mut();
        touches.retain(|touch| *touch != id);
        if down {
            touches.push(id);
        }
    });
}

fn modifiers_of(alt: bool, ctrl: bool, meta: bool, shift: bool) -> Modifiers {
    let modifiers = beui_web_input::keys::modifiers(alt, ctrl, meta, shift);
    push(Input::Modifiers(modifiers));
    modifiers
}

fn listen(
    window: &web_sys::Window,
    document: &web_sys::Document,
    surface: &web_sys::HtmlElement,
    agent: &web_sys::HtmlTextAreaElement,
    reports: &WindowReports,
) -> Result<(), Box<dyn Error>> {
    let surface_target: &web_sys::EventTarget = surface.as_ref();
    let agent_target: &web_sys::EventTarget = agent.as_ref();

    on(surface_target, "pointerdown", {
        let surface = surface.clone();
        let agent = agent.clone();
        move |event: web_sys::PointerEvent| {
            event.prevent_default();
            PRESSES.set(PRESSES.get() + 1);
            // Within the press, as iOS brings up a keyboard later only for a focus a press gave.
            if !focused(&agent) {
                let _ = agent.focus();
            }
            let _ = surface.set_pointer_capture(event.pointer_id());
            modifiers_of(
                event.alt_key(),
                event.ctrl_key(),
                event.meta_key(),
                event.shift_key(),
            );
            let pos = position(&surface, &event);
            if event.pointer_type() == "touch" {
                touching(event.pointer_id(), true);
            }
            if event.pointer_type() == "touch" {
                push_sample(touch(&event, TouchPhase::Start, pos), &event);
                return;
            }
            if event.pointer_type() == "pen" {
                if let Some(button) = pen_button(event.button()) {
                    push_sample(pen(&event, PenPhase::Down(button), pos), &event);
                }
                return;
            }
            if let Some(button) = pointer_button(event.button()) {
                if LOCK.with(|lock| lock.borrow_mut().press(button)) {
                    surface.request_pointer_lock();
                    return;
                }
                push_sample(button_event(pos, button, true), &event);
            }
        }
    })?;
    on(surface_target, "pointermove", {
        let surface = surface.clone();
        move |event: web_sys::PointerEvent| {
            if LOCK.with(|lock| lock.borrow().held()) {
                push(Input::PointerMotion(vec2(
                    event.movement_x() as f32,
                    event.movement_y() as f32,
                )));
                return;
            }
            let bounds = surface.get_bounding_client_rect();
            let mut samples = pointer_list(&event, "getCoalescedEvents");
            if samples.is_empty() {
                samples.push(event.clone());
            }
            for sample in &samples {
                let pos = within(&bounds, sample);
                let moved = match event.pointer_type().as_str() {
                    "touch" => touch(sample, TouchPhase::Move, pos),
                    "pen" => pen(sample, PenPhase::Move, pos),
                    _ => Input::PointerMoved(pos),
                };
                push_sample(moved, sample);
            }
            if event.buttons() != 0
                && let Some(predicted) = pointer_list(&event, "getPredictedEvents").last()
            {
                push(Input::Predicted(within(&bounds, predicted)));
            }
        }
    })?;
    for (name, cancelled) in [("pointerup", false), ("pointercancel", true)] {
        on(surface_target, name, {
            let surface = surface.clone();
            move |event: web_sys::PointerEvent| {
                let _ = surface.release_pointer_capture(event.pointer_id());
                modifiers_of(
                    event.alt_key(),
                    event.ctrl_key(),
                    event.meta_key(),
                    event.shift_key(),
                );
                let pos = position(&surface, &event);
                if event.pointer_type() == "touch" {
                    touching(event.pointer_id(), false);
                    let phase = match cancelled {
                        true => TouchPhase::Cancel,
                        false => TouchPhase::End,
                    };
                    push_sample(touch(&event, phase, pos), &event);
                    return;
                }
                if event.pointer_type() == "pen" {
                    let phase = match (cancelled, pen_button(event.button())) {
                        (false, Some(button)) => PenPhase::Up(button),
                        (false, None) => return,
                        (true, _) => PenPhase::Gone,
                    };
                    push_sample(pen(&event, phase, pos), &event);
                    return;
                }
                if let Some(button) = pointer_button(event.button()) {
                    if LOCK.with(|lock| lock.borrow_mut().release(button)) {
                        return;
                    }
                    push_sample(button_event(pos, button, false), &event);
                }
            }
        })?;
    }
    on(surface_target, "pointerleave", {
        let surface = surface.clone();
        move |event: web_sys::PointerEvent| match event.pointer_type().as_str() {
            "touch" => {}
            "pen" => {
                let pos = position(&surface, &event);
                push(pen(&event, PenPhase::Gone, pos));
            }
            _ => push(Input::PointerLeft),
        }
    })?;
    on(surface_target, "wheel", |event: web_sys::WheelEvent| {
        event.prevent_default();
        let delta = vec2(event.delta_x() as f32, event.delta_y() as f32);
        let input =
            PINCH.with(|pinch| wheel(delta, event.delta_mode(), event.ctrl_key(), &pinch.borrow()));
        if let Some(input) = input {
            push(input);
        }
    })?;
    on(surface_target, "gesturestart", {
        let surface = surface.clone();
        move |event: web_sys::Event| {
            event.prevent_default();
            PINCH.with(|pinch| pinch.borrow_mut().start());
            if TOUCHES.with(|touches| touches.borrow().is_empty()) {
                push(Input::PointerMoved(position(&surface, &event)));
            }
        }
    })?;
    on(surface_target, "gesturechange", |event: web_sys::Event| {
        event.prevent_default();
        let scale = client(&event, "scale").unwrap_or(1.0) as f32;
        let touching = TOUCHES.with(|touches| !touches.borrow().is_empty());
        if let Some(factor) = PINCH.with(|pinch| pinch.borrow_mut().change(scale, touching)) {
            push(Input::Zoom(factor));
        }
    })?;
    on(surface_target, "gestureend", |event: web_sys::Event| {
        event.prevent_default();
        PINCH.with(|pinch| pinch.borrow_mut().end());
    })?;
    on(
        surface_target,
        "contextmenu",
        |event: web_sys::MouseEvent| {
            event.prevent_default();
        },
    )?;
    // Files dragged over the page: where they are is the pointer's, as no pointer moves come
    // while the browser carries them.
    on(surface_target, "dragover", {
        let surface = surface.clone();
        move |event: web_sys::DragEvent| {
            event.prevent_default();
            push(Input::PointerMoved(position(&surface, &event)));
            push_drag(FileDrag::Hovered);
        }
    })?;
    on(surface_target, "dragleave", |_event: web_sys::DragEvent| {
        push_drag(FileDrag::Cancelled);
    })?;
    on(surface_target, "drop", {
        let surface = surface.clone();
        move |event: web_sys::DragEvent| {
            event.prevent_default();
            push(Input::PointerMoved(position(&surface, &event)));
            let Some(files) = event.data_transfer().and_then(|transfer| transfer.files()) else {
                push_drag(FileDrag::Cancelled);
                return;
            };
            if files.length() == 0 {
                push_drag(FileDrag::Cancelled);
                return;
            }
            let files: Vec<web_sys::File> = (0..files.length())
                .filter_map(|index| files.get(index))
                .collect();
            // Kept as the browser's files, which are read a range at a time.
            for file in files {
                push_drag(FileDrag::Dropped(DroppedFile {
                    name: file.name(),
                    source: FileSource::Kept(crate::kept::keep(file)),
                }));
            }
        }
    })?;

    on(agent_target, "keydown", |event: web_sys::KeyboardEvent| {
        if event.is_composing() {
            return;
        }
        let modifiers = modifiers_of(
            event.alt_key(),
            event.ctrl_key(),
            event.meta_key(),
            event.shift_key(),
        );
        let stroke = keystroke(&event, true);
        let key = stroke.key;
        // What is typed right after a paste belongs after it, unless the keyboard moved.
        if key == Some(Key::Tab) || AWAY.with_borrow(|away| away.since_blur) {
            PRESSES.set(PRESSES.get() + 1);
        }
        PLAIN_PASTE.set(key == Some(Key::V) && modifiers.shift && modifiers.ctrl);
        push(Input::Key(stroke));
        if beui_web_input::keys::prevents_default(
            key,
            &event.key(),
            modifiers,
            CLIPBOARD_KEYS.get(),
        ) {
            event.prevent_default();
        }
    })?;
    on(agent_target, "contextmenu", |event: web_sys::MouseEvent| {
        event.prevent_default();
    })?;
    on(agent_target, "keyup", |event: web_sys::KeyboardEvent| {
        if event.is_composing() {
            return;
        }
        modifiers_of(
            event.alt_key(),
            event.ctrl_key(),
            event.meta_key(),
            event.shift_key(),
        );
        push(Input::Key(keystroke(&event, false)));
    })?;
    on(agent_target, "input", {
        let agent = agent.clone();
        move |event: web_sys::InputEvent| {
            let value = agent.value();
            let input = ImeInput {
                value: &value,
                selection: agent_selection(&agent),
                composing: event.is_composing(),
                replacement: event.input_type() == "insertReplacementText",
            };
            mirror_events(|mirror, events| mirror.input(input, events));
        }
    })?;
    on(
        agent_target,
        "compositionstart",
        |_event: web_sys::CompositionEvent| {
            MIRROR.with(|mirror| mirror.borrow_mut().start_composition());
            push(Input::Ime(ImeEvent::Enabled));
        },
    )?;
    on(
        agent_target,
        "compositionend",
        |_event: web_sys::CompositionEvent| {
            mirror_events(|mirror, events| {
                mirror.end_composition(events);
                events.push(Input::Ime(ImeEvent::Disabled));
            });
        },
    )?;
    let selection_target: &web_sys::EventTarget = document.as_ref();
    on(selection_target, "selectionchange", {
        let agent = agent.clone();
        move |_event: web_sys::Event| {
            if focused(&agent) {
                let selection = agent_selection(&agent);
                mirror_events(|mirror, events| mirror.select(selection, events));
            }
        }
    })?;
    on(agent_target, "paste", |event: web_sys::ClipboardEvent| {
        event.prevent_default();
        if let Some(data) = event.clipboard_data() {
            paste_from(&data);
        }
    })?;
    on(agent_target, "focus", |_event: web_sys::FocusEvent| {
        push(Input::Focus(true));
    })?;
    on(agent_target, "blur", {
        let agent = agent.clone();
        move |_event: web_sys::FocusEvent| {
            ASKED.set(Asked {
                left: true,
                ..ASKED.get()
            });
            show_keyboard(&agent, false);
            push(Input::Focus(false));
        }
    })?;

    let document_target: &web_sys::EventTarget = document.as_ref();
    on(document_target, "pointerlockchange", {
        let document = document.clone();
        let surface: web_sys::Element = surface.clone().into();
        move |_event: web_sys::Event| {
            let locked = document
                .pointer_lock_element()
                .is_some_and(|element| element == surface);
            match LOCK.with(|lock| lock.borrow_mut().changed(locked)) {
                Some(lost) => push(lost),
                None => schedule(),
            }
        }
    })?;
    on(
        document_target,
        "pointerlockerror",
        |_event: web_sys::Event| {
            if let Some(refused) = LOCK.with(|lock| lock.borrow_mut().refused()) {
                push(refused);
            }
        },
    )?;
    on(document_target, "fullscreenchange", {
        let document = document.clone();
        let reports = reports.clone();
        move |_event: web_sys::Event| {
            reports.fullscreen(document.fullscreen_element().is_some());
            schedule();
        }
    })?;
    let window_target: &web_sys::EventTarget = window.as_ref();
    on(window_target, "resize", |_event: web_sys::Event| schedule())?;
    // The room there is without the keyboard is learnt before it first comes up.
    fit(&agent);
    if let Some(seen) = window.visual_viewport() {
        for moved in ["resize", "scroll"] {
            let agent = agent.clone();
            on(&seen, moved, move |_event: web_sys::Event| fit(&agent))?;
        }
    }
    on(window_target, "blur", |_event: web_sys::FocusEvent| {
        AWAY.with_borrow_mut(|away| away.since_blur = true);
        push(Input::PointersCancelled);
    })?;
    on(window_target, "focus", |_event: web_sys::FocusEvent| {
        lifecycle(Lifecycle::Focused);
    })?;
    on(window_target, "online", |_event: web_sys::Event| {
        lifecycle(Lifecycle::NetworkChanged);
    })?;
    on(window_target, "pagehide", |_event: web_sys::Event| {
        lifecycle(Lifecycle::Background { may_end: false });
    })?;
    on(document_target, "visibilitychange", {
        let document = document.clone();
        move |_event: web_sys::Event| {
            let hidden = document.hidden();
            lifecycle(match hidden {
                true => Lifecycle::Background { may_end: false },
                false => Lifecycle::Foreground,
            });
            // An animation frame asked for as the page hid comes only once it shows again:
            // what it was asked for runs on a task now (`schedule`).
            if hidden && INPUT.with(|input| input.scheduled.replace(false)) {
                schedule();
            }
        }
    })?;
    on(window_target, "beforeunload", |event: web_sys::Event| {
        close_requested(&event);
    })?;
    // A resize observer runs after the page's layout and before it paints, so the frame runs
    // here rather than at the next animation frame: the canvas's box has already changed, and
    // waiting would show a frame of its backing store cleared or scaled into the new box.
    let observer = web_sys::ResizeObserver::new(
        Closure::<dyn FnMut()>::new(resized)
            .into_js_value()
            .unchecked_ref(),
    )
    .map_err(|_| "could not watch the element's size")?;
    observer.observe(surface);
    std::mem::forget(observer);
    watch_insets(document)
}

/// Hears how far the screen's edges are covered, which only the page's styles say: two hidden
/// boxes as large as the insets are.
fn watch_insets(document: &web_sys::Document) -> Result<(), Box<dyn Error>> {
    let body = document.body().ok_or("the page has no body")?;
    let made = |across: &str, down: &str| {
        let corner = document.create_element("div").ok()?;
        let style = format!(
            "position:fixed;visibility:hidden;pointer-events:none;left:0;top:0;\
             width:env(safe-area-inset-{across},0px);height:env(safe-area-inset-{down},0px)"
        );
        corner.set_attribute("style", &style).ok()?;
        body.append_child(&corner).ok()?;
        Some(corner)
    };
    let corners = made("left", "top").zip(made("right", "bottom"));
    let (start, end) = corners.ok_or("could not add the insets' boxes to the page")?;
    let hear = {
        let (start, end) = (start.clone(), end.clone());
        move || {
            let ratio = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio());
            let [(left, top), (right, bottom)] = [&start, &end].map(|corner| {
                let bounds = corner.get_bounding_client_rect();
                let pixels = |points: f64| (points * ratio).round() as f32;
                (pixels(bounds.width()), pixels(bounds.height()))
            });
            INSETS.set(SafeArea {
                left,
                top,
                right,
                bottom,
                keyboard: 0.0,
            });
        }
    };
    hear();
    let changed = Closure::<dyn FnMut()>::new(move || {
        hear();
        resized();
    });
    let observer = web_sys::ResizeObserver::new(changed.into_js_value().unchecked_ref())
        .map_err(|_| "could not watch the page's insets")?;
    observer.observe(&start);
    observer.observe(&end);
    std::mem::forget(observer);
    Ok(())
}

fn agent_selection(agent: &web_sys::HtmlTextAreaElement) -> (u32, u32) {
    let start = agent.selection_start().ok().flatten().unwrap_or(0);
    let end = agent.selection_end().ok().flatten().unwrap_or(start);
    (start, end)
}

fn mirror_events(change: impl FnOnce(&mut ImeMirror, &mut Vec<Input>)) {
    let mut events = Vec::new();
    MIRROR.with(|mirror| change(&mut mirror.borrow_mut(), &mut events));
    for event in events {
        push(event);
    }
}

fn touch(event: &web_sys::PointerEvent, phase: TouchPhase, pos: Pos2) -> Input {
    Input::Touch {
        id: TouchId {
            device: 0,
            finger: event.pointer_id() as u64,
        },
        phase,
        pos,
        force: Some(event.pressure()),
    }
}

fn pen(event: &web_sys::PointerEvent, phase: PenPhase, pos: Pos2) -> Input {
    Input::Pen {
        phase,
        pos,
        pen: Pen {
            pressure: event.pressure(),
            tilt: vec2(event.tilt_x() as f32, event.tilt_y() as f32),
            eraser: event.buttons() & PEN_ERASER != 0 || event.button() == 5,
        },
    }
}

const PEN_ERASER: u16 = 32;

fn pen_button(button: i16) -> Option<PointerButton> {
    match button {
        5 => Some(PointerButton::Primary),
        button => pointer_button(button),
    }
}

fn pointer_button(button: i16) -> Option<PointerButton> {
    match button {
        0 => Some(PointerButton::Primary),
        1 => Some(PointerButton::Middle),
        2 => Some(PointerButton::Secondary),
        3 => Some(PointerButton::Back),
        4 => Some(PointerButton::Forward),
        _ => None,
    }
}

fn button_event(pos: Pos2, button: PointerButton, pressed: bool) -> Input {
    Input::PointerButton {
        pos,
        button,
        pressed,
    }
}
