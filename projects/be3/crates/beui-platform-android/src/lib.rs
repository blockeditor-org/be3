#![cfg(target_os = "android")]

mod activity;
mod clipboard;
mod hint_session;

use std::collections::BTreeMap;
use std::error::Error;
use std::ffi::CString;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::os::fd::FromRawFd;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use accesskit::{ActionRequest, TreeUpdate};
use jni::errors::{Error as JniError, LogErrorAndDefault};
use jni::objects::{JByteArray, JClass, JObject, JString, JValue};
use jni::refs::Global;
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::vm::JavaVM;
use jni::{Env, EnvUnowned, jni_sig, jni_str};
use ndk::asset::AssetManager;
use ndk::native_window::NativeWindow;
use raw_window_handle as rwh;

use activity::Shown;
use be_lib_geometry::{Vec2, pos2, vec2};
use be_lib_ui_types::WindowId;
use be_lib_ui_types::window::WindowReport;
use be_lib_ui_types::{
    BackEdge, BackGesture, ImeEvent, Input, Key, Keystroke, Modifiers, Pen, PenPhase,
    PointerButton, ScrollDelta, TouchId, TouchPhase,
};
use be_lib_ui_types::{ClipItem, FileSave};
use be_lib_ui_types::{DroppedFile, FilePick, FileSource};
use be_lib_ui_types::{MainPointer, Motion, PreferenceLayer, TextScale, ThemeKind};
use be_lib_window_system::app::{
    AccessibilityRequest, App, AppWindow, Lifecycle, SafeArea, Setup, Waker,
};
use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::event::Event;
use be_lib_window_system::file_picker::{FilePickAnswer, FilePickId, FilePickRequest};
use be_lib_window_system::file_saver::{FileSaveAnswer, FileSaveId, FileSaveRequest};
use be_lib_window_system::links::Unopened;
use be_lib_window_system::opened::{self, Opened, OpenedWith, Openings};
use be_lib_window_system::platform::{
    Platform, PlatformHandle, Running, Surface, SurfaceLease, WindowHandle,
};
use be_lib_window_system::top_level::TopLevels;
use be_lib_window_system::window::{Readiness, Refreshed, WindowState};
use clipboard::Clipboard;

const SURFACE_DETACH_WAIT: Duration = Duration::from_millis(100);

const META_SHIFT_ON: jint = 0x1;
const META_ALT_ON: jint = 0x2;
const META_CTRL_ON: jint = 0x1000;
const META_META_ON: jint = 0x10000;

// unsafe(ffi)
unsafe extern "Rust" {
    fn android_main(program: AndroidApp);
}

#[derive(Clone)]
pub struct AndroidApp(Arc<AppInner>);

struct AppInner {
    _assets: Global<JObject<'static>>,
    manager: NonNull<ndk_sys::AAssetManager>,
    files: PathBuf,
}

// unsafe(send-sync)
unsafe impl Send for AppInner {}
// unsafe(send-sync)
unsafe impl Sync for AppInner {}

// unsafe(ffi)
impl AndroidApp {
    /// The app whose Java `AssetManager` and files directory these are, with or without an activity.
    pub fn from_java(env: &mut Env, assets: &JObject, files: &JString) -> Result<Self, JniError> {
        let manager = unsafe {
            ndk_sys::AAssetManager_fromJava(env.get_raw().cast(), assets.as_raw().cast())
        };
        Ok(Self(Arc::new(AppInner {
            _assets: env.new_global_ref(assets)?,
            manager: NonNull::new(manager).ok_or(JniError::NullPtr("AAssetManager"))?,
            files: PathBuf::from(files.try_to_string(env)?),
        })))
    }

    pub fn asset_manager(&self) -> AssetManager {
        unsafe { AssetManager::from_ptr(self.0.manager) }
    }

    pub fn files(&self) -> &Path {
        &self.0.files
    }
}

enum Message {
    /// What happened in one of the windows.
    In(WindowId, Happened),
    Preferences(PreferenceLayer),
    Lifecycle(Lifecycle),
    /// What is held as the touch, pen or scroll after it happens.
    Held(Modifiers),
    /// The display refreshes, as `Runner::ask_refresh` asked to hear, at its time now, of which
    /// Android's main thread told the program at `told`.
    Refresh {
        at: Instant,
        told: Instant,
        interval: Option<Duration>,
    },
    Wake,
}

enum Happened {
    View(Arc<Global<JObject<'static>>>),
    /// The person closed it, its card or its activity, and nothing shows it.
    Closed,
    Surface(HandedSurface),
    SurfaceGone(SyncSender<()>),
    /// `surfaceRedrawNeededAsync`'s `drawingFinished`, run once a frame is on the
    /// surface.
    RedrawNeeded(Global<JObject<'static>>),
    Insets(SafeArea),
    Focus(bool),
    Touch {
        device: jint,
        id: jint,
        phase: TouchPhase,
        x: f32,
        y: f32,
        force: f32,
        at: Instant,
    },
    Pen {
        phase: PenPhase,
        x: f32,
        y: f32,
        pen: Pen,
        at: Instant,
    },
    Scroll(Vec2),
    Key {
        key: Option<Key>,
        pressed: bool,
        repeat: bool,
        evdev: Option<u32>,
        modifiers: Modifiers,
        text: Option<String>,
    },
    Ime {
        event: ImeEvent,
        serial: u64,
    },
    /// An image the keyboard gave.
    Pasted(ClipItem),
    Back(BackGesture),
    InitialTreeRequested,
    Action(ActionRequest),
}

/// A window's surface, as Android handed it over.
struct HandedSurface {
    surface: NativeWindow,
    /// Ended by `surfaceDestroyed`, which returns once the renderer has let the surface go.
    lease: Arc<SurfaceLease>,
    handed: u64,
    width: u32,
    height: u32,
    density: f32,
}

struct Shared {
    sender: Sender<Message>,
    receiver: Mutex<Option<Receiver<Message>>>,
    /// The lease of each window's surface.
    leases: Mutex<BTreeMap<WindowId, Arc<SurfaceLease>>>,
    /// Set by the runner, under this lock, before its last look at the queue,
    /// so a message is either taken in or refused (`send`), never lost.
    stopped: Mutex<bool>,
}

static SHARED: OnceLock<Shared> = OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);
/// The activity that shows the main window, and the one the person was in last.
static MAIN_ACTIVITY: Mutex<Option<Activity>> = Mutex::new(None);
static FRONT_ACTIVITY: Mutex<Option<Activity>> = Mutex::new(None);

type Activity = Arc<Global<JObject<'static>>>;
static PICKS: Mutex<Vec<FilePickAnswer>> = Mutex::new(Vec::new());
static SAVES: Mutex<Vec<FileSaveAnswer>> = Mutex::new(Vec::new());

/// Logs a call into Java that failed, which scripts/android-emulator fails on.
pub fn java_failed(error: &JniError) {
    eprintln!("beui: a call into Java failed: {error}");
}

/// Calls accesskit's adapter in a frame of Java references of its own. The adapter makes one to the
/// view each time and leaves it to its thread's return to Java, which the program's never does: the
/// view, and its activity, would be held for ever.
fn in_frame(call: impl FnOnce()) {
    let called = JavaVM::singleton().and_then(|vm| {
        vm.attach_current_thread(|_| -> Result<(), JniError> {
            call();
            Ok(())
        })
    });
    if let Err(error) = called {
        java_failed(&error);
    }
}

/// Calls `call` with the activity that shows the program's main window, whose class is the
/// program's, from any thread: seen or not, for what is the program's as one.
pub fn on_activity<T>(
    call: impl for<'local> FnOnce(&mut Env<'local>, &JObject<'local>) -> Result<T, JniError>,
) -> Result<T, JniError> {
    with_activity(&MAIN_ACTIVITY, call)
}

/// Calls `call` with the activity the person was in last, from any thread: for what opens over it
/// or beside it.
pub fn on_front_activity<T>(
    call: impl for<'local> FnOnce(&mut Env<'local>, &JObject<'local>) -> Result<T, JniError>,
) -> Result<T, JniError> {
    with_activity(&FRONT_ACTIVITY, call)
}

/// What it holds meanwhile is a reference of its own: Android's thread lets go of the last
/// activity as another takes its place.
fn with_activity<T>(
    activity: &Mutex<Option<Activity>>,
    call: impl for<'local> FnOnce(&mut Env<'local>, &JObject<'local>) -> Result<T, JniError>,
) -> Result<T, JniError> {
    let activity = lock(activity).clone();
    let activity = activity.ok_or(JniError::NullPtr("the activity"))?;
    JavaVM::singleton()?.attach_current_thread_for_scope(|env| {
        let activity = env.new_local_ref(activity.as_obj())?;
        call(env, &activity)
    })
}

fn lock<T>(held: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The lease of `window`'s surface, the same as long as the window is open.
fn lease(window: WindowId) -> Arc<SurfaceLease> {
    Arc::clone(lock(&shared().leases).entry(window).or_default())
}

fn shared() -> &'static Shared {
    SHARED.get_or_init(|| {
        let (sender, receiver) = mpsc::channel();
        Shared {
            sender,
            receiver: Mutex::new(Some(receiver)),
            leases: Mutex::default(),
            stopped: Mutex::new(false),
        }
    })
}

/// Whether the runner will take `message` in. When it will not, a caller waiting
/// on an answer gives it itself.
fn send(message: Message) -> bool {
    let shared = shared();
    let stopped = shared
        .stopped
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    !*stopped && shared.sender.send(message).is_ok()
}

/// Android's window system: an activity for each of the program's windows (`Shown`), the main one's
/// and a task for each other it opens (`TopLevels`), whose surface the OS takes back as it pleases
/// (`Surface::Leased`).
pub struct Android;

impl Platform for Android {
    fn name(&self) -> &'static str {
        "android"
    }

    fn run(self: Box<Self>, app: Box<dyn App>) -> Running {
        Box::pin(async move { run(app) })
    }
}

fn run(app: Box<dyn App>) -> Result<(), Box<dyn Error>> {
    let receiver = shared()
        .receiver
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .ok_or("the program is already running")?;
    let openings = Openings::listen(waker());
    let mut runner = Runner {
        app,
        openings,
        platform: AndroidPlatform {
            clipboard: Clipboard::new(),
            windows: vec![Shown::new(WindowId::MAIN)],
            front: WindowId::MAIN,
            hints: hint_session::Hints::default(),
        },
        focused: None,
        next_update: None,
        redraw: false,
        refreshes: Refreshes::default(),
        held: Modifiers::NONE,
        error: None,
    };
    runner.run(&receiver);
    match runner.error {
        Some(error) => Err(error.into()),
        None => Ok(runner.app.outcome()?),
    }
}

struct Runner {
    app: Box<dyn App>,
    openings: Openings,
    platform: AndroidPlatform,
    /// The window that has the keyboard, which none has while another app does.
    focused: Option<WindowId>,
    next_update: Option<Instant>,
    redraw: bool,
    refreshes: Refreshes,
    /// The modifiers the app last heard, which its runner lets go of as the window loses the
    /// keyboard or the app goes to the background.
    held: Modifiers,
    error: Option<String>,
}

/// A frame runs at once while none ran since the display last refreshed, and otherwise as it next
/// does, whatever asks for it: an animation, a finger's moves, an app's answer. Two in one refresh
/// would take the next one's.
#[derive(Default)]
struct Refreshes {
    /// The next refresh was asked for and has yet to come.
    asked: bool,
    /// The next frame waits for it.
    awaited: bool,
    interval: Option<Duration>,
}

fn waker() -> Waker {
    let sender = shared().sender.clone();
    Waker::new(move || {
        let _ = sender.send(Message::Wake);
    })
}

struct AndroidPlatform {
    clipboard: Clipboard,
    /// The app's windows that Android was asked to show: the main one first.
    windows: Vec<Shown>,
    /// The one the person was in last, which what opens over the program opens over.
    front: WindowId,
    hints: hint_session::Hints,
}

impl AndroidPlatform {
    fn shown(&self, window: WindowId) -> Option<&Shown> {
        self.windows.iter().find(|shown| shown.window == window)
    }

    fn shown_mut(&mut self, window: WindowId) -> Option<&mut Shown> {
        self.windows.iter_mut().find(|shown| shown.window == window)
    }

    fn front(&self) -> &Shown {
        self.shown(self.front).unwrap_or(&self.windows[0])
    }

    /// Opens a task for each window of `app`'s that is to be a top-level one, and closes those of
    /// the ones it no longer has.
    fn follow(&mut self, app: &dyn App) {
        let wanted =
            |window: &AppWindow| window.id.is_main() || window.placement == TopLevels::placement();
        let windows = app.windows();
        let gone = self.windows.extract_if(.., |shown| {
            let mut windows = windows.iter();
            !windows.any(|window| window.id == shown.window && wanted(window))
        });
        for shown in gone.collect::<Vec<_>>() {
            activity::close(shown.window);
            self.forget(shown);
        }
        for window in windows.iter().filter(|window| wanted(window)) {
            if self.shown(window.id).is_none() {
                self.windows.push(Shown::new(window.id));
                activity::show(window.id);
            }
        }
    }

    /// Lets go of what showed a window that is gone.
    fn forget(&mut self, shown: Shown) {
        lock(&shared().leases).remove(&shown.window);
        if self.front == shown.window {
            self.front = WindowId::MAIN;
        }
        shown.end();
    }

    /// Whether any window has a surface to draw into.
    fn seen(&self) -> bool {
        self.windows.iter().any(|shown| shown.surface.is_some())
    }

    fn drawn(&mut self) {
        for shown in &mut self.windows {
            shown.drawn();
        }
    }
}

impl PlatformHandle for AndroidPlatform {
    fn waker(&self) -> Option<Waker> {
        Some(waker())
    }

    fn surface(&self, window: WindowId) -> Option<Surface> {
        let handed = self.shown(window)?.surface.as_ref()?;
        Some(Surface::Leased {
            window: Arc::new(SurfaceWindow(handed.surface.clone())) as Arc<dyn WindowHandle>,
            lease: Arc::clone(&handed.lease),
            handed: handed.handed,
        })
    }

    fn window_size(&self, window: WindowId) -> Option<(u32, u32)> {
        let handed = self.shown(window)?.surface.as_ref()?;
        Some((handed.width, handed.height))
    }

    fn provide(&self, setup: &mut Setup) {
        setup.provide(TopLevels);
    }

    fn raise_window(&mut self, window: WindowId) {
        activity::show(window);
    }

    fn copy(&mut self, clip: Clip) {
        self.clipboard.copy(clip);
    }

    fn paste(&mut self, formats: &[String], answer: PasteAnswer) {
        self.clipboard.paste(formats, answer);
    }

    fn share(&mut self, clip: Clip) {
        self.front().share(&clip);
    }

    fn frame_worked(&mut self, threads: &[i32], worked: Duration, refresh: Duration) -> bool {
        self.hints.worked(threads, worked, refresh)
    }

    fn open_link(&mut self, url: &str) -> Result<(), Unopened> {
        self.front().open_link(url)
    }

    fn has_share_sheet(&self) -> bool {
        true
    }

    fn pick_file(&mut self, request: FilePickRequest, answer: FilePickAnswer) {
        self.front().pick_file(request, answer);
    }

    fn save_file(&mut self, request: FileSaveRequest, answer: FileSaveAnswer) {
        self.front().save_file(request, answer);
    }

    fn show_window(&mut self, window: WindowId, state: &WindowState, last: &WindowState) {
        if let Some(shown) = self.shown_mut(window) {
            shown.show(state, last);
        }
    }

    fn shows_keyboard(&self) -> bool {
        true
    }

    fn publish_accessibility(&mut self, window: WindowId, tree: &mut dyn FnMut() -> TreeUpdate) {
        if let Some(shown) = self.shown_mut(window) {
            shown.describe(tree);
        }
    }
}

impl Runner {
    fn run(&mut self, receiver: &Receiver<Message>) {
        while !self.app.exited() {
            let message = if !self.refreshes.awaited && self.due() {
                match receiver.try_recv() {
                    Ok(message) => Some(message),
                    Err(TryRecvError::Empty) => None,
                    Err(TryRecvError::Disconnected) => break,
                }
            } else {
                match self.next_update.filter(|_| !self.refreshes.awaited) {
                    Some(deadline) => {
                        match receiver
                            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                        {
                            Ok(message) => Some(message),
                            Err(RecvTimeoutError::Timeout) => None,
                            Err(RecvTimeoutError::Disconnected) => break,
                        }
                    }
                    None => match receiver.recv() {
                        Ok(message) => Some(message),
                        Err(_) => break,
                    },
                }
            };
            match message {
                Some(message) => self.handle(message),
                None => self.frame(),
            }
        }
        self.drain(receiver);
        self.exit();
    }

    /// Answers what still waits on the runner once it stops: Android waits on
    /// each `drawingFinished`, and `surfaceDestroyed` on the detach.
    fn drain(&mut self, receiver: &Receiver<Message>) {
        *shared()
            .stopped
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = true;
        while let Ok(message) = receiver.try_recv() {
            match message {
                Message::In(window, Happened::RedrawNeeded(finished)) => {
                    match self.platform.shown_mut(window) {
                        Some(shown) => shown.redraws.push(finished),
                        None => activity::finished(&[finished]),
                    }
                }
                Message::In(_, Happened::SurfaceGone(detached)) => {
                    let _ = detached.send(());
                }
                _ => {}
            }
        }
    }

    fn exit(&mut self) {
        self.app.exit();
        self.platform.drawn();
    }

    /// Hands the app `input` in `window`, in its surface's pixels, as it happens now.
    fn push(&mut self, window: WindowId, input: Input) {
        self.push_at(window, input, Instant::now());
    }

    /// Hands the app `input` in `window`, in its surface's pixels at its density, as it happened
    /// at `at`.
    fn push_at(&mut self, window: WindowId, input: Input, at: Instant) {
        let scale = self
            .platform
            .shown(window)
            .map_or(1.0, |shown| shown.density);
        self.app.event(Event::Input {
            window,
            input,
            at,
            scale,
        });
    }

    /// Tells the app what is held, if that is not what it last heard: a moving finger's samples
    /// join only where nothing comes between them.
    fn hold(&mut self, modifiers: Modifiers) {
        if modifiers != self.held {
            self.held = modifiers;
            self.push(self.platform.front, Input::Modifiers(modifiers));
        }
    }

    fn fail(&mut self, error: impl ToString) {
        self.error = Some(error.to_string());
        self.exit();
    }

    fn handle(&mut self, message: Message) {
        match message {
            Message::In(window, happened) => self.happened(window, happened),
            Message::Preferences(preferences) => {
                self.app.windows()[0]
                    .reports
                    .system_preferences(preferences);
                self.redraw = true;
            }
            Message::Lifecycle(change) => {
                if let Lifecycle::Background { .. } = change {
                    self.last_frame();
                    self.held = Modifiers::NONE;
                    // None of its threads is waited on.
                    self.platform.hints = hint_session::Hints::default();
                }
                self.app.lifecycle(change);
                self.redraw = true;
            }
            // A soft keyboard may send Shift with a key and nothing once it lets go of it.
            Message::Held(modifiers) => self.hold(modifiers),
            Message::Refresh { at, told, interval } => {
                self.refreshes.asked = false;
                if let Some(interval) = interval
                    && self.refreshes.interval.replace(interval) != Some(interval)
                {
                    for window in self.app.windows() {
                        window.reports.refreshes_every(interval);
                    }
                }
                self.refreshes.awaited = false;
                if self.due() {
                    self.app.windows()[0].reports.refreshed(Refreshed {
                        at,
                        told,
                        heard: Instant::now(),
                    });
                }
            }
            Message::Wake => self.redraw = true,
        }
    }

    fn happened(&mut self, window: WindowId, happened: Happened) {
        let Some(shown) = self.platform.shown_mut(window) else {
            // It closed meanwhile, which takes the activity away, but for one asked for before that
            // and made after it: shown again just as the person closed it.
            match happened {
                Happened::View(_) => activity::close(window),
                Happened::SurfaceGone(detached) => {
                    let _ = detached.send(());
                }
                Happened::RedrawNeeded(finished) => activity::finished(&[finished]),
                _ => {}
            }
            return;
        };
        match happened {
            Happened::View(view) => {
                let app = self.app.windows();
                let state = app.iter().find(|open| open.id == window);
                shown.shown_by(
                    view,
                    &state.map(|open| open.state.clone()).unwrap_or_default(),
                );
            }
            Happened::Closed => {
                self.let_go(window);
                let mut shown = self.platform.windows.iter();
                let index = shown.position(|shown| shown.window == window);
                if let Some(index) = index.filter(|_| !window.is_main()) {
                    let shown = self.platform.windows.remove(index);
                    self.platform.forget(shown);
                    self.app.event(WindowReport::Closed(window).into());
                    self.redraw = true;
                }
            }
            Happened::Surface(handed) => self.surface(window, handed),
            Happened::SurfaceGone(detached) => {
                self.last_frame();
                self.let_go(window);
                self.refreshes.awaited = false;
                let _ = detached.send(());
                if let Some(shown) = self.platform.shown_mut(window) {
                    shown.drawn();
                }
            }
            Happened::RedrawNeeded(finished) => {
                shown.redraws.push(finished);
                self.redraw = true;
            }
            Happened::Insets(area) => {
                let app = self.app.windows();
                if let Some(open) = app.iter().find(|open| open.id == window) {
                    open.reports.covered(area);
                }
                self.redraw = true;
            }
            Happened::Focus(focused) => self.focus(window, focused),
            Happened::Touch {
                device,
                id,
                phase,
                x,
                y,
                force,
                at,
            } => {
                let pos = pos2(x, y);
                self.push_at(
                    window,
                    Input::Touch {
                        id: TouchId {
                            device: u64::from(device.cast_unsigned()),
                            finger: u64::from(id.cast_unsigned()),
                        },
                        phase,
                        pos,
                        force: Some(force),
                    },
                    at,
                );
            }
            Happened::Pen {
                phase,
                x,
                y,
                pen,
                at,
            } => {
                self.push_at(
                    window,
                    Input::Pen {
                        phase,
                        pos: pos2(x, y),
                        pen,
                    },
                    at,
                );
            }
            Happened::Scroll(delta) => {
                self.push(window, Input::Scroll(ScrollDelta::Lines(delta)));
            }
            Happened::Key {
                key,
                pressed,
                repeat,
                evdev,
                modifiers,
                text,
            } => {
                self.hold(modifiers);
                self.push(
                    window,
                    Input::Key(Keystroke {
                        key,
                        pressed,
                        repeat,
                        evdev,
                        text,
                    }),
                );
            }
            Happened::Ime { event, serial } => {
                shown.ime_serial = shown.ime_serial.max(serial);
                self.push(window, Input::Ime(event));
            }
            Happened::Pasted(image) => self.push(window, Input::Paste(image)),
            Happened::Back(gesture) => self.push(window, Input::Back(gesture)),
            Happened::InitialTreeRequested => {
                self.app
                    .accessibility(window, AccessibilityRequest::InitialTree);
                self.redraw = true;
            }
            Happened::Action(request) => {
                self.app
                    .accessibility(window, AccessibilityRequest::Action(request));
                self.redraw = true;
            }
        }
    }

    /// Tells the app which of its windows has the keyboard, and that it has it or not. Android may
    /// give it to one before it takes it from another.
    fn focus(&mut self, window: WindowId, focused: bool) {
        let lost = match focused {
            true => self.focused.replace(window).filter(|last| *last != window),
            false => self.focused.take_if(|last| *last == window),
        };
        if let Some(window) = lost {
            self.push(window, Input::Focus(false));
            self.held = Modifiers::NONE;
            let focused = false;
            self.app
                .event(WindowReport::Focused { window, focused }.into());
        }
        if focused {
            self.platform.front = window;
            self.app
                .event(WindowReport::Focused { window, focused }.into());
            self.push(window, Input::Focus(true));
            self.app.lifecycle(Lifecycle::Focused);
        }
    }

    fn surface(&mut self, window: WindowId, handed: HandedSurface) {
        let app = self.app.windows();
        if let Some(open) = app.iter().find(|open| open.id == window) {
            open.reports.scaled(handed.density);
            open.reports.resized(handed.width, handed.height);
        }
        self.redraw = true;
        let Some(shown) = self.platform.shown_mut(window) else {
            return;
        };
        shown.density = handed.density;
        let last = shown.surface.as_mut();
        if let Some(last) = last.filter(|last| last.is(&handed)) {
            *last = handed;
            return;
        }
        self.let_go(window);
        if let Some(shown) = self.platform.shown_mut(window) {
            shown.take_surface(handed);
        }
        if window.is_main()
            && let Err(error) = self.app.resumed(&mut self.platform)
        {
            self.fail(error);
        }
    }

    /// Has the app draw no more into the surface `window` had, if it had one.
    fn let_go(&mut self, window: WindowId) {
        let shown = self.platform.shown_mut(window);
        if shown.and_then(|shown| shown.surface.take()).is_some() {
            self.app.suspended(window);
        }
    }

    fn frame(&mut self) {
        // Before the frame, so one that takes longer than a refresh still hears the next.
        self.ask_refresh();
        let redraw = std::mem::take(&mut self.redraw);
        let pending = self.update();
        if pending || redraw {
            match self.app.present() {
                true => self.redraw = true,
                // Android waits on while a window has nothing to show.
                false => {
                    for window in self.app.windows() {
                        let readiness = window.state.appearance.readiness;
                        if let Some(shown) = self.platform.shown_mut(window.id)
                            && shown.surface.is_some()
                            && readiness != Readiness::Nothing
                        {
                            shown.drawn();
                            shown.reveal();
                            if readiness == Readiness::Ready {
                                shown.say_ready();
                            }
                        }
                    }
                }
            }
        }
        self.refreshes.awaited = self.platform.seen() && self.refreshes.asked;
    }

    /// Runs the frame that is due before no more come: it hands the program what was typed as the
    /// app was left, which is dropped once there is no surface. Android takes the surface before it
    /// stops the activity, and waits for that.
    fn last_frame(&mut self) {
        if self.platform.seen() && self.due() {
            self.frame();
        }
    }

    /// Whether something wants a frame now.
    fn due(&self) -> bool {
        self.redraw
            || self.app.has_events()
            || self
                .next_update
                .is_some_and(|deadline| deadline <= Instant::now())
    }

    /// Asks to hear as the display next refreshes (`Message::Refresh`). Where Java can't be asked,
    /// no frame waits for it.
    fn ask_refresh(&mut self) {
        if self.refreshes.asked {
            return;
        }
        let mut windows = self.platform.windows.iter();
        if let Some(shown) = windows.find(|shown| shown.surface.is_some()) {
            self.refreshes.asked = shown.ask_refresh();
        }
    }

    fn update(&mut self) -> bool {
        self.app.windows()[0]
            .reports
            .utc_offset(be_lib_window_services::time_zone::utc_offset());
        for opened in self.openings.take() {
            self.app.event(Event::Opened(opened));
        }
        let Some(frame) = self.app.frame(&mut self.platform) else {
            self.next_update = None;
            if self.app.exited() {
                for shown in &self.platform.windows {
                    shown.finish_activity();
                }
            }
            return false;
        };
        self.platform.follow(&*self.app);
        self.next_update = frame
            .wait()
            .and_then(|wait| Instant::now().checked_add(wait));
        for window in self.app.windows() {
            if let Some(shown) = self.platform.shown_mut(window.id) {
                shown.sync_appearance(&window.state.appearance);
            }
        }
        frame.pending
    }
}

struct SurfaceWindow(NativeWindow);

// unsafe(ffi)
impl rwh::HasWindowHandle for SurfaceWindow {
    fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> {
        let handle = rwh::AndroidNdkWindowHandle::new(self.0.ptr().cast());
        Ok(unsafe { rwh::WindowHandle::borrow_raw(rwh::RawWindowHandle::AndroidNdk(handle)) })
    }
}

impl rwh::HasDisplayHandle for SurfaceWindow {
    fn display_handle(&self) -> Result<rwh::DisplayHandle<'_>, rwh::HandleError> {
        Ok(rwh::DisplayHandle::android())
    }
}

fn modifiers(meta: jint) -> Modifiers {
    Modifiers {
        alt: meta & META_ALT_ON != 0,
        ctrl: meta & META_CTRL_ON != 0,
        shift: meta & META_SHIFT_ON != 0,
        logo: meta & META_META_ON != 0,
    }
}

fn unicode(character: jint) -> Option<char> {
    u32::try_from(character)
        .ok()
        .filter(|character| *character > 0)
        .and_then(char::from_u32)
}

fn is_modifier(code: jint) -> bool {
    matches!(code, 57..=60 | 113 | 114 | 117 | 118)
}

fn key(code: jint) -> Option<Key> {
    let key = match code {
        7 | 144 => Key::Zero,
        8 | 145 => Key::One,
        9 | 146 => Key::Two,
        10 | 147 => Key::Three,
        11 | 148 => Key::Four,
        12 | 149 => Key::Five,
        13 | 150 => Key::Six,
        14 | 151 => Key::Seven,
        15 | 152 => Key::Eight,
        16 | 153 => Key::Nine,
        19 => Key::ArrowUp,
        20 => Key::ArrowDown,
        21 => Key::ArrowLeft,
        22 => Key::ArrowRight,
        29 => Key::A,
        30 => Key::B,
        31 => Key::C,
        32 => Key::D,
        33 => Key::E,
        34 => Key::F,
        35 => Key::G,
        36 => Key::H,
        37 => Key::I,
        38 => Key::J,
        39 => Key::K,
        40 => Key::L,
        41 => Key::M,
        42 => Key::N,
        43 => Key::O,
        44 => Key::P,
        45 => Key::Q,
        46 => Key::R,
        47 => Key::S,
        48 => Key::T,
        49 => Key::U,
        50 => Key::V,
        51 => Key::W,
        52 => Key::X,
        53 => Key::Y,
        54 => Key::Z,
        55 => Key::Comma,
        56 | 158 => Key::Period,
        61 => Key::Tab,
        62 => Key::Space,
        66 | 160 => Key::Enter,
        67 => Key::Backspace,
        68 => Key::Backtick,
        69 | 156 => Key::Minus,
        70 | 81 | 157 => Key::Plus,
        71 => Key::BracketLeft,
        72 => Key::BracketRight,
        73 => Key::Backslash,
        74 => Key::Semicolon,
        75 => Key::Quote,
        76 | 154 => Key::Slash,
        82 => Key::ContextMenu,
        92 => Key::PageUp,
        93 => Key::PageDown,
        111 => Key::Escape,
        112 => Key::Delete,
        122 => Key::Home,
        123 => Key::End,
        124 => Key::Insert,
        131 => Key::F1,
        132 => Key::F2,
        133 => Key::F3,
        134 => Key::F4,
        135 => Key::F5,
        136 => Key::F6,
        137 => Key::F7,
        138 => Key::F8,
        139 => Key::F9,
        140 => Key::F10,
        141 => Key::F11,
        142 => Key::F12,
        57 | 58 => Key::Alt,
        59 | 60 => Key::Shift,
        113 | 114 => Key::Ctrl,
        117 | 118 => Key::Logo,
        _ => return None,
    };
    Some(key)
}

fn back_gesture(phase: jint, progress: f32, edge: jint) -> Option<BackGesture> {
    let edge = match edge {
        0 => BackEdge::Left,
        1 => BackEdge::Right,
        _ => BackEdge::None,
    };
    Some(match phase {
        0 => BackGesture::Started { edge },
        1 => BackGesture::Progressed(progress),
        2 => BackGesture::Cancelled,
        3 => BackGesture::Invoked,
        _ => return None,
    })
}

fn touch_phase(phase: jint) -> Option<TouchPhase> {
    Some(match phase {
        0 => TouchPhase::Start,
        1 => TouchPhase::Move,
        2 => TouchPhase::End,
        3 => TouchPhase::Cancel,
        _ => return None,
    })
}

fn read(mut env: EnvUnowned<'_>, text: &JString<'_>) -> String {
    env.with_env(|env| text.try_to_string(env))
        .resolve::<LogErrorAndDefault>()
}

// unsafe(ffi)
/// Has the process's log lines reach logcat, once: the activity's start asks for it, and so does
/// what runs without one.
pub fn forward_stdio_to_logcat() {
    static FORWARDED: AtomicBool = AtomicBool::new(false);
    if FORWARDED.swap(true, Ordering::SeqCst) {
        return;
    }
    let mut pipe = [0; 2];
    let reader = unsafe {
        if libc::pipe2(pipe.as_mut_ptr(), libc::O_CLOEXEC) != 0 {
            return;
        }
        libc::dup2(pipe[1], libc::STDOUT_FILENO);
        libc::dup2(pipe[1], libc::STDERR_FILENO);
        libc::close(pipe[1]);
        File::from_raw_fd(pipe[0])
    };
    let _ = std::thread::Builder::new()
        .name("stdio-to-logcat".to_owned())
        .spawn(move || {
            // Behind the threads a frame waits on, whose priority it took on: nobody waits for it.
            unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10) };
            for line in BufReader::new(reader).lines().map_while(Result::ok) {
                let Ok(text) = CString::new(line) else {
                    continue;
                };
                unsafe {
                    ndk_sys::__android_log_write(
                        ndk_sys::android_LogPriority::ANDROID_LOG_INFO.0 as _,
                        c"RustStdoutStderr".as_ptr(),
                        text.as_ptr(),
                    );
                }
            }
        });
}

fn count(value: jint) -> u32 {
    value.max(0).cast_unsigned()
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeCreate<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
    activity: JObject<'local>,
    view: JObject<'local>,
    assets: JObject<'local>,
    files: JString<'local>,
) {
    let window = WindowId::from_raw(window.cast_unsigned());
    env.with_env(|env| -> Result<(), JniError> {
        let vm = env.get_java_vm()?;
        let activity = Arc::new(env.new_global_ref(&activity)?);
        let view = Arc::new(env.new_global_ref(&view)?);
        *lock(&FRONT_ACTIVITY) = Some(Arc::clone(&activity));
        if window.is_main() {
            let mut current = lock(&MAIN_ACTIVITY);
            unsafe {
                if current.is_some() {
                    ndk_context::release_android_context();
                }
                ndk_context::initialize_android_context(
                    vm.get_raw().cast(),
                    activity.as_raw().cast(),
                );
            }
            *current = Some(activity);
        }
        send(Message::In(window, Happened::View(view)));
        if STARTED.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        forward_stdio_to_logcat();
        let program = AndroidApp::from_java(env, &assets, &files)?;
        std::thread::Builder::new()
            .name("beui".to_owned())
            .spawn(move || {
                let _ = vm.attach_current_thread(|_| Ok::<_, JniError>(()));
                let main = std::panic::AssertUnwindSafe(|| unsafe { android_main(program) });
                // The thread would end alone, and the activity stay with nothing to draw it.
                if std::panic::catch_unwind(main).is_err() {
                    std::process::abort();
                }
            })
            .expect("the program's thread starts");
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeClosed<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
) {
    let window = WindowId::from_raw(window.cast_unsigned());
    send(Message::In(window, Happened::Closed));
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeLifecycle<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    change: jint,
) {
    let change = match change {
        0 => Lifecycle::Background { may_end: true },
        1 => Lifecycle::Foreground,
        _ => Lifecycle::NetworkChanged,
    };
    send(Message::Lifecycle(change));
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeFocus<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
    activity: JObject<'local>,
    focused: jboolean,
) {
    let window = WindowId::from_raw(window.cast_unsigned());
    if focused {
        let held = env
            .with_env(|env| env.new_global_ref(&activity).map(Some))
            .resolve::<LogErrorAndDefault>();
        *lock(&FRONT_ACTIVITY) = held.map(Arc::new);
    }
    send(Message::In(window, Happened::Focus(focused)));
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeRefresh<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    nanoseconds_ago: jlong,
    rate: jfloat,
) {
    let ago = Duration::from_nanos(u64::try_from(nanoseconds_ago).unwrap_or(0));
    let told = Instant::now();
    send(Message::Refresh {
        at: told.checked_sub(ago).unwrap_or(told),
        told,
        interval: (rate > 0.0).then(|| Duration::from_secs_f32(1.0 / rate)),
    });
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeBack<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
    phase: jint,
    progress: jfloat,
    edge: jint,
) {
    let window = WindowId::from_raw(window.cast_unsigned());
    if let Some(gesture) = back_gesture(phase, progress, edge) {
        send(Message::In(window, Happened::Back(gesture)));
    }
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeSurfaceChanged<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
    surface: JObject<'local>,
    width: jint,
    height: jint,
    density: jfloat,
) {
    let window = WindowId::from_raw(window.cast_unsigned());
    env.with_env(|env| -> Result<(), JniError> {
        let surface =
            unsafe { NativeWindow::from_surface(env.get_raw().cast(), surface.as_raw().cast()) };
        if let Some(surface) = surface {
            let lease = lease(window);
            let handed = HandedSurface {
                surface,
                handed: lease.current(),
                lease,
                width: count(width),
                height: count(height),
                density,
            };
            send(Message::In(window, Happened::Surface(handed)));
        }
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeSurfaceDestroyed<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
) {
    let window = WindowId::from_raw(window.cast_unsigned());
    // The runner detaches between frames, which destroys the swapchain before the
    // surface goes, as EGL wants. A long frame cannot hold Android up for it: the
    // lease then keeps the renderer off the surface from here on.
    let lease = lock(&shared().leases).get(&window).cloned();
    let (detached, released) = mpsc::sync_channel(1);
    if send(Message::In(window, Happened::SurfaceGone(detached))) {
        let _ = released.recv_timeout(SURFACE_DETACH_WAIT);
    }
    if let Some(lease) = lease {
        lease.revoke();
    }
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeRedrawNeeded<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
    finished: JObject<'local>,
) -> jboolean {
    let window = WindowId::from_raw(window.cast_unsigned());
    env.with_env(|env| -> Result<bool, JniError> {
        let finished = env.new_global_ref(&finished)?;
        Ok(send(Message::In(window, Happened::RedrawNeeded(finished))))
    })
    .resolve::<LogErrorAndDefault>()
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeInsets<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
    left: jint,
    top: jint,
    right: jint,
    bottom: jint,
    keyboard: jint,
) {
    let window = WindowId::from_raw(window.cast_unsigned());
    let area = SafeArea {
        left: left as f32,
        top: top as f32,
        right: right as f32,
        bottom: bottom as f32,
        keyboard: keyboard as f32,
    };
    send(Message::In(window, Happened::Insets(area)));
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativePreferences<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    dark: jboolean,
    light: jboolean,
    reduce_motion: jboolean,
    font_scale: jfloat,
) {
    send(Message::Preferences(PreferenceLayer {
        theme: match (dark, light) {
            (true, _) => Some(ThemeKind::Dark),
            (false, true) => Some(ThemeKind::Light),
            (false, false) => None,
        },
        motion: reduce_motion.then_some(Motion::Instant),
        system_text: Some(TextScale::new(font_scale)),
        pointer: Some(MainPointer::Coarse),
        ..PreferenceLayer::EMPTY
    }));
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeHeld<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    meta: jint,
) {
    send(Message::Held(modifiers(meta)));
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeTouch<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
    device: jint,
    id: jint,
    phase: jint,
    x: jfloat,
    y: jfloat,
    pressure: jfloat,
    ago_nanos: jlong,
) {
    let window = WindowId::from_raw(window.cast_unsigned());
    if let Some(phase) = touch_phase(phase) {
        send(Message::In(
            window,
            Happened::Touch {
                device,
                id,
                phase,
                x,
                y,
                force: pressure,
                at: monotonic(ago_nanos),
            },
        ));
    }
}

fn monotonic(ago_nanos: jlong) -> Instant {
    let now = Instant::now();
    let ago = Duration::from_nanos(u64::try_from(ago_nanos).unwrap_or(0));
    now.checked_sub(ago).unwrap_or(now)
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativePen<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
    phase: jint,
    button: jint,
    x: jfloat,
    y: jfloat,
    pressure: jfloat,
    tilt_x: jfloat,
    tilt_y: jfloat,
    eraser: jboolean,
    ago_nanos: jlong,
) {
    let window = WindowId::from_raw(window.cast_unsigned());
    let button = match button {
        1 => PointerButton::Secondary,
        _ => PointerButton::Primary,
    };
    let phase = match phase {
        0 => PenPhase::Move,
        1 => PenPhase::Down(button),
        2 => PenPhase::Up(button),
        3 => PenPhase::Gone,
        _ => return,
    };
    send(Message::In(
        window,
        Happened::Pen {
            phase,
            x,
            y,
            pen: Pen {
                pressure,
                tilt: vec2(tilt_x, tilt_y),
                eraser,
            },
            at: monotonic(ago_nanos),
        },
    ));
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeScroll<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
    x: jfloat,
    y: jfloat,
) {
    let window = WindowId::from_raw(window.cast_unsigned());
    send(Message::In(window, Happened::Scroll(vec2(x, y))));
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeKey<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
    code: jint,
    scan_code: jint,
    pressed: jboolean,
    repeat: jint,
    meta: jint,
    character: jint,
    layout_character: jint,
) -> jboolean {
    let window = WindowId::from_raw(window.cast_unsigned());
    let character = unicode(character);
    let key = Key::from_typed(unicode(layout_character), key(code));
    let types = character.is_some_and(|character| !character.is_control());
    let handled = key.is_some() || types || is_modifier(code);
    let text = character.map(String::from);
    if handled {
        send(Message::In(
            window,
            Happened::Key {
                key,
                pressed,
                repeat: repeat > 0,
                evdev: u32::try_from(scan_code).ok().filter(|evdev| *evdev > 0),
                modifiers: modifiers(meta),
                text,
            },
        ));
    }
    handled
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeIme<'local>(
    env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
    kind: jint,
    first: jlong,
    second: jlong,
    text: JString<'local>,
    serial: jlong,
) {
    let window = WindowId::from_raw(window.cast_unsigned());
    let index = |value: jlong| usize::try_from(value).unwrap_or(0);
    let string = || match text.is_null() {
        true => String::new(),
        false => read(env, &text),
    };
    let event = match kind {
        0 => ImeEvent::SetComposingText(string()),
        1 => ImeEvent::CommitText(string()),
        2 => ImeEvent::FinishComposing,
        3 => ImeEvent::SetComposingRegion(index(first)..index(second)),
        4 => ImeEvent::ReplaceText {
            range: index(first)..index(second),
            text: string(),
        },
        5 => ImeEvent::DeleteSurrounding {
            before: index(first),
            after: index(second),
        },
        6 => ImeEvent::SetSelection {
            anchor: index(first),
            focus: index(second),
        },
        _ => return,
    };
    send(Message::In(
        window,
        Happened::Ime {
            event,
            serial: u64::try_from(serial).unwrap_or(0),
        },
    ));
}

/// The activity was opened with `file` if it is one, of the name `text`, or else with `text`: what a
/// `notification` opens, or a link's address.
// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeOpened<'local>(
    env: EnvUnowned<'local>,
    _: JClass<'local>,
    notification: jboolean,
    text: JString<'local>,
    file: jint,
) {
    // It closes with whoever holds it last.
    // unsafe(ffi)
    let file = (file >= 0).then(|| unsafe { std::fs::File::from_raw_fd(file) });
    let text = read(env, &text);
    let with = match file {
        Some(file) => OpenedWith::File(DroppedFile {
            name: text,
            source: FileSource::Open(file.into()),
        }),
        None if notification => OpenedWith::Notification(text),
        None => OpenedWith::Link(text),
    };
    opened::send(Opened {
        window: Some(WindowId::MAIN),
        with: vec![with],
    });
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeFilePicked<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    id: jlong,
    name: JString<'local>,
    file: jint,
    error: JString<'local>,
) {
    // The activity opened it and handed it over: it closes with whoever holds it last, a pick
    // nobody waits for among them.
    let file = (file >= 0).then(|| unsafe { std::fs::File::from_raw_fd(file) });
    let pick = env
        .with_env(|env| -> Result<FilePick, JniError> {
            if !error.is_null() {
                return Ok(Err(error.try_to_string(env)?));
            }
            let Some(file) = file else {
                return Ok(Ok(None));
            };
            let name = match name.is_null() {
                true => String::new(),
                false => name.try_to_string(env)?,
            };
            // Read by the descriptor alone: Android lets the app read another's file, not open
            // it again (`/proc/self/fd`).
            Ok(Ok(Some(DroppedFile {
                name,
                source: FileSource::Open(file.into()),
            })))
        })
        .into_outcome();
    let pick = match pick {
        jni::Outcome::Ok(pick) => pick,
        jni::Outcome::Err(_) | jni::Outcome::Panic(_) => {
            Err("The chosen file could not be read".to_owned())
        }
    };
    if let Some(answer) = take_pick(FilePickId(id.cast_unsigned())) {
        answer.send(pick);
    }
}

/// The pastes that wait for `read_image`, and the number of the last.
static IMAGES: Mutex<(jlong, Vec<(jlong, PasteAnswer)>)> = Mutex::new((0, Vec::new()));

/// Answers a paste with the image at the URI `image`, once it is read (`BeuiImages`).
fn read_image(image: &Global<JObject<'static>>, answer: PasteAnswer) {
    let id = {
        let mut images = IMAGES.lock().unwrap_or_else(PoisonError::into_inner);
        images.0 += 1;
        let id = images.0;
        images.1.push((id, answer));
        id
    };
    let read = on_activity(|env, activity| {
        env.call_method(
            activity,
            jni_str!("readImage"),
            jni_sig!("(JLandroid/net/Uri;)V"),
            &[JValue::Long(id), JValue::Object(image.as_obj())],
        )?;
        Ok(())
    });
    if let Err(error) = read {
        java_failed(&error);
        image_read(id, None);
    }
}

/// Hands on the PNG that the image `id` was read as, if it was, to the paste it is for.
fn image_read(id: jlong, png: Option<Vec<u8>>) {
    let image = png.map(ClipItem::png);
    let answer = {
        let mut images = IMAGES.lock().unwrap_or_else(PoisonError::into_inner);
        let index = images.1.iter().position(|(waiting, _)| *waiting == id);
        index.map(|index| images.1.swap_remove(index).1)
    };
    if let Some(answer) = answer {
        answer.send(image);
    }
}

/// Tells the person `text` in the system's own passing notice, from any thread.
fn notice(text: &str) {
    let told = on_activity(|env, activity| {
        let text = env.new_string(text)?;
        env.call_method(
            activity,
            jni_str!("notice"),
            jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&text)],
        )?;
        Ok(())
    });
    if let Err(error) = &told {
        java_failed(error);
    }
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeImageGiven<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    window: jlong,
    png: JByteArray<'local>,
) {
    let png = env
        .with_env(|env| env.convert_byte_array(&png).map(Some))
        .resolve::<LogErrorAndDefault>();
    if let Some(png) = png {
        let window = WindowId::from_raw(window.cast_unsigned());
        send(Message::In(window, Happened::Pasted(ClipItem::png(png))));
    }
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeImageRead<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    id: jlong,
    png: JByteArray<'local>,
) {
    let png = env
        .with_env(|env| -> Result<_, JniError> {
            match png.is_null() {
                true => Ok(None),
                false => Ok(Some(env.convert_byte_array(&png)?)),
            }
        })
        .resolve::<LogErrorAndDefault>();
    image_read(id, png);
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeFileSaved<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    id: jlong,
    saved: jboolean,
    error: JString<'local>,
) {
    let save = env
        .with_env(|env| -> Result<FileSave, JniError> {
            if !error.is_null() {
                return Ok(FileSave::Failed(error.try_to_string(env)?));
            }
            Ok(match saved {
                true => FileSave::Saved,
                false => FileSave::Cancelled,
            })
        })
        .into_outcome();
    let save = match save {
        jni::Outcome::Ok(save) => save,
        jni::Outcome::Err(_) | jni::Outcome::Panic(_) => {
            FileSave::Failed("The file could not be saved".to_owned())
        }
    };
    if let Some(answer) = take_save(FileSaveId(id.cast_unsigned())) {
        answer.send(save);
    }
}

fn take_save(id: FileSaveId) -> Option<FileSaveAnswer> {
    let mut saves = SAVES.lock().unwrap_or_else(PoisonError::into_inner);
    let index = saves.iter().position(|answer| answer.id() == id)?;
    Some(saves.swap_remove(index))
}

fn take_pick(id: FilePickId) -> Option<FilePickAnswer> {
    let mut picks = PICKS.lock().unwrap_or_else(PoisonError::into_inner);
    let index = picks.iter().position(|answer| answer.id() == id)?;
    Some(picks.swap_remove(index))
}
