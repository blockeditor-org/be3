#![cfg(target_os = "android")]

mod clipboard;
mod hint_session;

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

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use accesskit_android::InjectingAdapter;
use jni::errors::{Error as JniError, LogErrorAndDefault};
use jni::objects::{JByteArray, JClass, JObject, JString, JValue};
use jni::refs::Global;
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::vm::JavaVM;
use jni::{Env, EnvUnowned, jni_sig, jni_str};
use ndk::asset::AssetManager;
use ndk::native_window::NativeWindow;
use raw_window_handle as rwh;

use be_lib_geometry::{Vec2, pos2, vec2};
use be_lib_ui_types::WindowId;
use be_lib_ui_types::clipboard::formats;
use be_lib_ui_types::{
    BackEdge, BackGesture, ImeArea, ImeEvent, ImeText, Input, Key, Keystroke, Modifiers, Pen,
    PenPhase, PointerButton, ScrollDelta, TouchId, TouchPhase,
};
use be_lib_ui_types::{ClipItem, FileSave};
use be_lib_ui_types::{DroppedFile, FilePick, FileSource};
use be_lib_ui_types::{MainPointer, Motion, PreferenceLayer, TextScale, ThemeKind};
use be_lib_window_system::app::{AccessibilityRequest, App, Lifecycle, SafeArea, Waker};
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
use be_lib_window_system::window::{Readiness, Refreshed, SystemBars, WindowState};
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
    View(Arc<Global<JObject<'static>>>),
    Surface {
        window: NativeWindow,
        lease: u64,
        width: u32,
        height: u32,
        density: f32,
    },
    SurfaceGone(SyncSender<()>),
    /// `surfaceRedrawNeededAsync`'s `drawingFinished`, run once a frame is on the
    /// surface.
    RedrawNeeded(Global<JObject<'static>>),
    Insets(SafeArea),
    Preferences(PreferenceLayer),
    Focus(bool),
    Lifecycle(Lifecycle),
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
    /// What is held as the touch, pen or scroll after it happens.
    Held(Modifiers),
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
    /// The display refreshes, as `Runner::ask_refresh` asked to hear, at its time now, of which
    /// Android's main thread told the program at `told`.
    Refresh {
        at: Instant,
        told: Instant,
        interval: Option<Duration>,
    },
    Wake,
}

struct Shared {
    sender: Sender<Message>,
    receiver: Mutex<Option<Receiver<Message>>>,
    /// Ended by `surfaceDestroyed`, which returns once the renderer has let the
    /// surface go.
    lease: Arc<SurfaceLease>,
    /// Set by the runner, under this lock, before its last look at the queue,
    /// so a message is either taken in or refused (`send`), never lost.
    stopped: Mutex<bool>,
}

static SHARED: OnceLock<Shared> = OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);
static ACTIVITY: Mutex<Option<Global<JObject<'static>>>> = Mutex::new(None);
static PICKS: Mutex<Vec<FilePickAnswer>> = Mutex::new(Vec::new());
static SAVES: Mutex<Vec<FileSaveAnswer>> = Mutex::new(Vec::new());

/// Logs a call into Java that failed, which scripts/android-emulator fails on.
pub fn java_failed(error: &JniError) {
    eprintln!("beui: a call into Java failed: {error}");
}

/// Calls accesskit's adapter in a frame of Java references of its own. The adapter makes one to the
/// view each time and leaves it to its thread's return to Java, which the program's never does: the
/// view, and its activity, would be held for ever.
fn in_frame(vm: &JavaVM, call: impl FnOnce()) {
    let called = vm.attach_current_thread(|_| -> Result<(), JniError> {
        call();
        Ok(())
    });
    if let Err(error) = called {
        java_failed(&error);
    }
}

/// Calls `call` with the program's activity, from any thread. What it holds is a reference of its
/// own: `nativeCreate` lets go of the last activity as it is made again, on Android's thread.
pub fn on_activity<T>(
    call: impl for<'local> FnOnce(&mut Env<'local>, &JObject<'local>) -> Result<T, JniError>,
) -> Result<T, JniError> {
    JavaVM::singleton()?.attach_current_thread_for_scope(|env| {
        let activity = {
            let current = ACTIVITY.lock().unwrap_or_else(PoisonError::into_inner);
            let current = current.as_ref().ok_or(JniError::NullPtr("the activity"))?;
            env.new_local_ref(current)?
        };
        call(env, &activity)
    })
}

fn shared() -> &'static Shared {
    SHARED.get_or_init(|| {
        let (sender, receiver) = mpsc::channel();
        Shared {
            sender,
            receiver: Mutex::new(Some(receiver)),
            lease: SurfaceLease::new(),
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

/// Android's window system: the activity's one surface, which the OS takes back as it pleases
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
            vm: JavaVM::singleton()?,
            view: None,
            accessibility: None,
            clipboard: Clipboard::new(),
            ime_serial: 0,
            sent_ime: None,
            keyboard_shown: std::cell::Cell::new(false),
            revealed: false,
            light_bars: None,
            redraws: Vec::new(),
            surface: None,
            hints: hint_session::Hints::default(),
        },
        window: None,
        density: 1.0,
        safe_area: SafeArea::default(),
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
    /// The surface the app draws into, and its lease.
    window: Option<(NativeWindow, u64)>,
    /// The surface's pixels per logical pixel, which its input is at.
    density: f32,
    safe_area: SafeArea,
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
    vm: JavaVM,
    view: Option<Arc<Global<JObject<'static>>>>,
    accessibility: Option<InjectingAdapter>,
    clipboard: Clipboard,
    ime_serial: u64,
    sent_ime: Option<(Option<ImeText>, u64)>,
    keyboard_shown: std::cell::Cell<bool>,
    /// Whether the activity was told that its window has something to show (`reveal`).
    revealed: bool,
    light_bars: Option<bool>,
    /// What Android waits on before it shows the surface (`Message::RedrawNeeded`).
    redraws: Vec<Global<JObject<'static>>>,
    /// The surface it was handed last, its lease and its size in pixels, while it lasts.
    surface: Option<(NativeWindow, u64, u32, u32)>,
    hints: hint_session::Hints,
}

impl PlatformHandle for AndroidPlatform {
    fn waker(&self) -> Option<Waker> {
        Some(waker())
    }

    fn surface(&self, window: WindowId) -> Option<Surface> {
        let (surface, handed, _, _) = self.surface.as_ref().filter(|_| window == WindowId::MAIN)?;
        Some(Surface::Leased {
            window: Arc::new(SurfaceWindow(surface.clone())) as Arc<dyn WindowHandle>,
            lease: Arc::clone(&shared().lease),
            handed: *handed,
        })
    }

    fn window_size(&self, window: WindowId) -> Option<(u32, u32)> {
        let (_, _, width, height) = self.surface.as_ref().filter(|_| window == WindowId::MAIN)?;
        Some((*width, *height))
    }

    fn copy(&mut self, clip: Clip) {
        self.clipboard.copy(clip);
    }

    fn paste(&mut self, formats: &[String], answer: PasteAnswer) {
        self.clipboard.paste(formats, answer);
    }

    fn share(&mut self, clip: Clip) {
        AndroidPlatform::share(self, &clip);
    }

    fn frame_worked(&mut self, threads: &[i32], worked: Duration, refresh: Duration) -> bool {
        self.hints.worked(threads, worked, refresh)
    }

    fn open_link(&mut self, url: &str) -> Result<(), Unopened> {
        let failed = |why: &str| Unopened::Failed(format!("Could not open a browser: {why}."));
        let view = self.view.as_ref().ok_or_else(|| failed("no window"))?;
        self.vm
            .attach_current_thread(|env| -> Result<(), JniError> {
                let url = env.new_string(url)?;
                env.call_method(
                    view.as_obj(),
                    jni_str!("openLink"),
                    jni_sig!("(Ljava/lang/String;)V"),
                    &[JValue::Object(&url)],
                )?;
                Ok(())
            })
            .map_err(|error| failed(&error.to_string()))
    }

    fn has_share_sheet(&self) -> bool {
        true
    }

    fn pick_file(&mut self, request: FilePickRequest, answer: FilePickAnswer) {
        AndroidPlatform::pick_file(self, request, answer);
    }

    fn save_file(&mut self, request: FileSaveRequest, answer: FileSaveAnswer) {
        AndroidPlatform::save_file(self, request, answer);
    }

    fn show_window(&mut self, window: &WindowState, shown: &WindowState) {
        if window.requests.handles_back != shown.requests.handles_back {
            self.set_back_handled(window.requests.handles_back);
        }
        self.sync_ime(window.requests.ime.as_ref());
        // What it is asked for: again once another field, or the same one unmasked, asks.
        let asks = |window: &WindowState| {
            let ime = window.requests.ime.as_ref();
            ime.filter(|area| area.keyboard.shown())
                .map(|area| (area.keyboard, area.masked, takes_images(window)))
        };
        let (wanted, asked) = (asks(window), asks(shown));
        if wanted != asked {
            self.set_keyboard(wanted.is_some(), window);
        }
        if window.requests.keyboard_toggles != shown.requests.keyboard_toggles {
            self.set_keyboard(!self.keyboard_shown.get(), window);
        }
    }

    fn shows_keyboard(&self) -> bool {
        true
    }

    fn publish_accessibility(&mut self, tree: &mut dyn FnMut() -> TreeUpdate) {
        let Some(accessibility) = &mut self.accessibility else {
            return;
        };
        in_frame(&self.vm, || {
            accessibility.update_if_active(|| {
                let update = tree();
                // accesskit panics on a duplicate child without saying whose: name both parents.
                debug_assert!(
                    be_lib_window_system::accessibility::duplicate_child(&update).is_none(),
                    "the tree update lists a child twice (child, first parent, second parent): {:?}",
                    be_lib_window_system::accessibility::duplicate_child(&update)
                );
                update
            });
        });
    }
}

/// Whether an image can be pasted where the focus is.
fn takes_images(window: &WindowState) -> bool {
    let mut pastes = window.requests.pastes.iter();
    pastes.any(|format| format == formats::PNG)
}

// unsafe(ffi)
impl AndroidPlatform {
    /// Calls into Java where nothing waits on what comes of it, and says whether that went.
    fn tell_java(&self, call: impl FnOnce(&mut Env) -> Result<(), JniError>) -> bool {
        let told = self.vm.attach_current_thread(call);
        if let Err(error) = &told {
            java_failed(error);
        }
        told.is_ok()
    }

    fn sync_ime(&mut self, ime: Option<&ImeArea>) {
        let sent = (ime.and_then(|area| area.text.clone()), self.ime_serial);
        if self.sent_ime.as_ref() != Some(&sent) {
            self.set_ime_text(sent.0.as_ref(), sent.1);
            self.sent_ime = Some(sent);
        }
    }

    /// Tells Android the surface has a frame on it, or that none is coming.
    fn drawn(&mut self) {
        if self.redraws.is_empty() {
            return;
        }
        let redraws = std::mem::take(&mut self.redraws);
        self.tell_java(|env| {
            for finished in &redraws {
                env.call_method(finished.as_obj(), jni_str!("run"), jni_sig!("()V"), &[])?;
            }
            Ok(())
        });
    }

    /// Lets the activity's window be drawn, over the system's splash screen, now that there is
    /// something in it (`BeuiActivity.keepUnseen`).
    fn reveal(&mut self) {
        if self.revealed {
            return;
        }
        let Some(view) = &self.view else {
            return;
        };
        self.revealed = self.tell_java(|env| {
            env.call_method(view.as_obj(), jni_str!("reveal"), jni_sig!("()V"), &[])?;
            Ok(())
        });
    }

    /// Shows the keyboard for what has the focus of `window`, or puts it away. It offers images
    /// (stickers, screenshots) where they can be pasted.
    fn set_keyboard(&self, shown: bool, window: &WindowState) {
        let ime = window.requests.ime.as_ref();
        self.keyboard_shown.set(shown);
        let Some(view) = &self.view else {
            return;
        };
        self.tell_java(|env| {
            env.call_method(
                view.as_obj(),
                jni_str!("setKeyboard"),
                jni_sig!("(ZZZ)V"),
                &[
                    JValue::Bool(shown),
                    JValue::Bool(ime.is_some_and(|area| area.masked)),
                    JValue::Bool(takes_images(window)),
                ],
            )?;
            Ok(())
        });
    }

    fn set_ime_text(&self, text: Option<&ImeText>, serial: u64) {
        let Some(view) = &self.view else {
            return;
        };
        let offset = |index: usize| jlong::try_from(index).unwrap_or(jlong::MAX);
        self.tell_java(|env| {
            let (start, value, selection, composing) = match text {
                Some(text) => (
                    offset(text.start),
                    env.new_string(&text.text)?,
                    (offset(text.selection.start), offset(text.selection.end)),
                    text.composing
                        .as_ref()
                        .map_or((-1, -1), |range| (offset(range.start), offset(range.end))),
                ),
                None => (0, env.new_string("")?, (0, 0), (-1, -1)),
            };
            env.call_method(
                view.as_obj(),
                jni_str!("setImeText"),
                jni_sig!("(JLjava/lang/String;JJJJJ)V"),
                &[
                    JValue::Long(start),
                    JValue::Object(&value),
                    JValue::Long(selection.0),
                    JValue::Long(selection.1),
                    JValue::Long(composing.0),
                    JValue::Long(composing.1),
                    JValue::Long(jlong::try_from(serial).unwrap_or(jlong::MAX)),
                ],
            )?;
            Ok(())
        });
    }

    fn sync_bars(&mut self, bars: SystemBars) {
        let light = bars == SystemBars::Light;
        if self.light_bars == Some(light) {
            return;
        }
        let Some(view) = &self.view else {
            return;
        };
        self.light_bars = Some(light);
        self.tell_java(|env| {
            env.call_method(
                view.as_obj(),
                jni_str!("setLightBars"),
                jni_sig!("(Z)V"),
                &[JValue::Bool(light)],
            )?;
            Ok(())
        });
    }

    fn set_back_handled(&self, handled: bool) {
        let Some(view) = &self.view else {
            return;
        };
        self.tell_java(|env| {
            env.call_method(
                view.as_obj(),
                jni_str!("setBackHandled"),
                jni_sig!("(Z)V"),
                &[JValue::Bool(handled)],
            )?;
            Ok(())
        });
    }

    /// Sends the clip's plain text with an `ACTION_SEND` intent, through the system's chooser.
    fn share(&self, clip: &Clip) {
        let (Some(view), Some(text)) = (&self.view, clip.plain_text()) else {
            return;
        };
        self.tell_java(|env| {
            let text = env.new_string(&text)?;
            env.call_method(
                view.as_obj(),
                jni_str!("share"),
                jni_sig!("(Ljava/lang/String;)V"),
                &[JValue::Object(&text)],
            )?;
            Ok(())
        });
    }

    fn finish_activity(&self) {
        let Some(view) = &self.view else {
            return;
        };
        self.tell_java(|env| {
            env.call_method(
                view.as_obj(),
                jni_str!("finishActivity"),
                jni_sig!("()V"),
                &[],
            )?;
            Ok(())
        });
    }

    fn pick_file(&self, request: FilePickRequest, answer: FilePickAnswer) {
        let Some(view) = &self.view else {
            answer.send(Err("Choosing a file is unavailable right now".into()));
            return;
        };
        let id = request.id;
        PICKS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(answer);
        let started = self
            .vm
            .attach_current_thread(|env| -> Result<(), JniError> {
                let mime_types = env.new_string(request.filter.mime_types.join(","))?;
                env.call_method(
                    view.as_obj(),
                    jni_str!("pickFile"),
                    jni_sig!("(JLjava/lang/String;)V"),
                    &[
                        JValue::Long(id.0.cast_signed()),
                        JValue::Object(&mime_types),
                    ],
                )?;
                Ok(())
            });
        if let Err(error) = started
            && let Some(answer) = take_pick(id)
        {
            answer.send(Err(format!("Could not open a file picker: {error}")));
        }
    }

    fn save_file(&self, request: FileSaveRequest, answer: FileSaveAnswer) {
        let Some(view) = &self.view else {
            answer.send(FileSave::Failed(
                "Saving a file is unavailable right now".into(),
            ));
            return;
        };
        let id = request.id;
        SAVES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(answer);
        let file = request.file;
        let started = self
            .vm
            .attach_current_thread(|env| -> Result<(), JniError> {
                let name = env.new_string(&file.name)?;
                let mime_type = env.new_string(&file.mime_type)?;
                let data = env.byte_array_from_slice(&file.data)?;
                env.call_method(
                    view.as_obj(),
                    jni_str!("saveFile"),
                    jni_sig!("(JLjava/lang/String;Ljava/lang/String;[B)V"),
                    &[
                        JValue::Long(id.0.cast_signed()),
                        JValue::Object(&name),
                        JValue::Object(&mime_type),
                        JValue::Object(&data),
                    ],
                )?;
                Ok(())
            });
        if let Err(error) = started
            && let Some(answer) = take_save(id)
        {
            answer.send(FileSave::Failed(format!(
                "Could not open a save dialog: {error}"
            )));
        }
    }

    fn attach_accessibility(&mut self) {
        let Some(view) = &self.view else {
            return;
        };
        let sender = shared().sender.clone();
        let adapter = self.vm.attach_current_thread(|env| -> Result<_, JniError> {
            let mut env = unsafe { accesskit_android::jni::JNIEnv::from_raw(env.get_raw().cast()) }
                .map_err(|_| JniError::NullPtr("JNIEnv"))?;
            let host =
                unsafe { accesskit_android::jni::objects::JObject::from_raw(view.as_raw().cast()) };
            Ok(InjectingAdapter::new(
                &mut env,
                &host,
                Activation(sender.clone()),
                Actions(sender),
            ))
        });
        match adapter {
            Ok(adapter) => self.accessibility = Some(adapter),
            Err(error) => eprintln!("beui: accessibility is unavailable: {error}"),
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
                Message::RedrawNeeded(finished) => self.platform.redraws.push(finished),
                Message::SurfaceGone(detached) => {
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

    /// Hands the app `input`, in the surface's pixels, as it happens now.
    fn push(&mut self, input: Input) {
        self.push_at(input, Instant::now());
    }

    /// Hands the app `input`, in the surface's pixels at its density, as it happened at `at`.
    fn push_at(&mut self, input: Input, at: Instant) {
        self.app.event(Event::Input {
            window: WindowId::MAIN,
            input,
            at,
            scale: self.density,
        });
    }

    /// Tells the app what is held, if that is not what it last heard: a moving finger's samples
    /// join only where nothing comes between them.
    fn hold(&mut self, modifiers: Modifiers) {
        if modifiers != self.held {
            self.held = modifiers;
            self.push(Input::Modifiers(modifiers));
        }
    }

    fn fail(&mut self, error: impl ToString) {
        self.error = Some(error.to_string());
        self.exit();
    }

    fn handle(&mut self, message: Message) {
        match message {
            Message::View(view) => {
                let platform = &mut self.platform;
                if let Some(accessibility) = platform.accessibility.take() {
                    in_frame(&platform.vm, || drop(accessibility));
                }
                platform.view = Some(view);
                platform.attach_accessibility();
                platform.ime_serial = 0;
                platform.sent_ime = None;
                platform.light_bars = None;
                let window = &self.app.windows()[0].state;
                let ime = window.requests.ime.as_ref();
                platform.sync_ime(ime);
                if ime.is_some_and(|area| area.keyboard.shown()) {
                    platform.set_keyboard(true, window);
                }
                if window.requests.handles_back {
                    platform.set_back_handled(true);
                }
            }
            Message::Surface {
                window,
                lease,
                width,
                height,
                density,
            } => self.surface(window, lease, width, height, density),
            Message::SurfaceGone(detached) => {
                self.last_frame();
                self.app.suspended();
                self.platform.surface = None;
                self.window = None;
                self.refreshes.awaited = false;
                let _ = detached.send(());
                self.platform.drawn();
            }
            Message::RedrawNeeded(finished) => {
                self.platform.redraws.push(finished);
                self.redraw = true;
            }
            Message::Insets(area) => {
                self.safe_area = area;
                self.redraw = true;
            }
            Message::Preferences(preferences) => {
                self.app.windows()[0]
                    .reports
                    .system_preferences(preferences);
                self.redraw = true;
            }
            Message::Focus(focused) => {
                self.push(Input::Focus(focused));
                if !focused {
                    self.held = Modifiers::NONE;
                }
                if focused {
                    self.app.lifecycle(Lifecycle::Focused);
                }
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
            Message::Touch {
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
            Message::Pen {
                phase,
                x,
                y,
                pen,
                at,
            } => {
                self.push_at(
                    Input::Pen {
                        phase,
                        pos: pos2(x, y),
                        pen,
                    },
                    at,
                );
            }
            // A soft keyboard may send Shift with a key and nothing once it lets go of it.
            Message::Held(modifiers) => self.hold(modifiers),
            Message::Scroll(delta) => self.push(Input::Scroll(ScrollDelta::Lines(delta))),
            Message::Key {
                key,
                pressed,
                repeat,
                evdev,
                modifiers,
                text,
            } => {
                self.hold(modifiers);
                self.push(Input::Key(Keystroke {
                    key,
                    pressed,
                    repeat,
                    evdev,
                    text,
                }));
            }
            Message::Ime { event, serial } => {
                self.platform.ime_serial = self.platform.ime_serial.max(serial);
                self.push(Input::Ime(event));
            }
            Message::Pasted(image) => self.push(Input::Paste(image)),
            Message::Back(gesture) => self.push(Input::Back(gesture)),
            Message::InitialTreeRequested => {
                self.app.accessibility(AccessibilityRequest::InitialTree);
                self.redraw = true;
            }
            Message::Action(request) => {
                self.app
                    .accessibility(AccessibilityRequest::Action(request));
                self.redraw = true;
            }
            Message::Refresh { at, told, interval } => {
                self.refreshes.asked = false;
                if let Some(interval) = interval
                    && self.refreshes.interval.replace(interval) != Some(interval)
                {
                    self.app.windows()[0].reports.refreshes_every(interval);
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

    fn surface(&mut self, window: NativeWindow, lease: u64, width: u32, height: u32, density: f32) {
        self.density = density;
        self.app.windows()[0].reports.scaled(density);
        self.app.windows()[0].reports.resized(width, height);
        self.redraw = true;
        if self.window.as_ref() == Some(&(window.clone(), lease)) {
            return;
        }
        if self.window.take().is_some() {
            self.app.suspended();
        }
        self.platform.surface = Some((window.clone(), lease, width, height));
        if let Err(error) = self.app.resumed(&mut self.platform) {
            return self.fail(error);
        }
        self.window = Some((window, lease));
    }

    fn frame(&mut self) {
        // Before the frame, so one that takes longer than a refresh still hears the next.
        self.ask_refresh();
        let redraw = std::mem::take(&mut self.redraw);
        let pending = self.update();
        if pending || redraw {
            match self.app.present() {
                true => self.redraw = true,
                // Android waits on while the window has nothing to show.
                false if self.window.is_some() && self.has_something_to_show() => {
                    self.platform.drawn();
                    self.platform.reveal();
                }
                false => {}
            }
        }
        self.refreshes.awaited = self.window.is_some() && self.refreshes.asked;
    }

    fn has_something_to_show(&mut self) -> bool {
        self.app.windows()[0].state.appearance.readiness != Readiness::Nothing
    }

    /// Runs the frame that is due before no more come: it hands the program what was typed as the
    /// app was left, which is dropped once there is no surface. Android takes the surface before it
    /// stops the activity, and waits for that.
    fn last_frame(&mut self) {
        if self.window.is_some() && self.due() {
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
        let Some(view) = self
            .platform
            .view
            .as_ref()
            .filter(|_| self.window.is_some() && !self.refreshes.asked)
        else {
            return;
        };
        self.refreshes.asked = self.platform.tell_java(|env| {
            env.call_method(view.as_obj(), jni_str!("askRefresh"), jni_sig!("()V"), &[])?;
            Ok(())
        });
    }

    fn update(&mut self) -> bool {
        self.app.windows()[0]
            .reports
            .utc_offset(be_lib_window_services::time_zone::utc_offset());
        for opened in self.openings.take() {
            self.app.event(Event::Opened(opened));
        }
        let Some(frame) = self.app.frame(&mut self.platform, self.safe_area) else {
            self.next_update = None;
            if self.app.exited() {
                self.platform.finish_activity();
            }
            return false;
        };
        self.next_update = frame
            .wait()
            .and_then(|wait| Instant::now().checked_add(wait));
        self.platform
            .sync_bars(self.app.windows()[0].state.appearance.system_bars);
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

struct Activation(Sender<Message>);

impl ActivationHandler for Activation {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let _ = self.0.send(Message::InitialTreeRequested);
        None
    }
}

struct Actions(Sender<Message>);

impl ActionHandler for Actions {
    fn do_action(&mut self, request: ActionRequest) {
        let _ = self.0.send(Message::Action(request));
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
    activity: JObject<'local>,
    view: JObject<'local>,
    assets: JObject<'local>,
    files: JString<'local>,
) {
    env.with_env(|env| -> Result<(), JniError> {
        let vm = env.get_java_vm()?;
        let activity = env.new_global_ref(&activity)?;
        let view = Arc::new(env.new_global_ref(&view)?);
        {
            let mut current = ACTIVITY.lock().unwrap_or_else(PoisonError::into_inner);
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
        send(Message::View(view));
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
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    focused: jboolean,
) {
    send(Message::Focus(focused));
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
    phase: jint,
    progress: jfloat,
    edge: jint,
) {
    if let Some(gesture) = back_gesture(phase, progress, edge) {
        send(Message::Back(gesture));
    }
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeSurfaceChanged<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    surface: JObject<'local>,
    width: jint,
    height: jint,
    density: jfloat,
) {
    env.with_env(|env| -> Result<(), JniError> {
        let window =
            unsafe { NativeWindow::from_surface(env.get_raw().cast(), surface.as_raw().cast()) };
        if let Some(window) = window {
            send(Message::Surface {
                window,
                lease: shared().lease.current(),
                width: count(width),
                height: count(height),
                density,
            });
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
) {
    // The runner detaches between frames, which destroys the swapchain before the
    // surface goes, as EGL wants. A long frame cannot hold Android up for it: the
    // lease then keeps the renderer off the surface from here on.
    let (detached, released) = mpsc::sync_channel(1);
    if send(Message::SurfaceGone(detached)) {
        let _ = released.recv_timeout(SURFACE_DETACH_WAIT);
    }
    shared().lease.revoke();
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeRedrawNeeded<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    finished: JObject<'local>,
) -> jboolean {
    env.with_env(|env| -> Result<bool, JniError> {
        let finished = env.new_global_ref(&finished)?;
        Ok(send(Message::RedrawNeeded(finished)))
    })
    .resolve::<LogErrorAndDefault>()
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeInsets<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    left: jint,
    top: jint,
    right: jint,
    bottom: jint,
    keyboard: jint,
) {
    send(Message::Insets(SafeArea {
        left: left as f32,
        top: top as f32,
        right: right as f32,
        bottom: bottom as f32,
        keyboard: keyboard as f32,
    }));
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
    device: jint,
    id: jint,
    phase: jint,
    x: jfloat,
    y: jfloat,
    pressure: jfloat,
    ago_nanos: jlong,
) {
    if let Some(phase) = touch_phase(phase) {
        send(Message::Touch {
            device,
            id,
            phase,
            x,
            y,
            force: pressure,
            at: monotonic(ago_nanos),
        });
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
    send(Message::Pen {
        phase,
        x,
        y,
        pen: Pen {
            pressure,
            tilt: vec2(tilt_x, tilt_y),
            eraser,
        },
        at: monotonic(ago_nanos),
    });
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeScroll<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    x: jfloat,
    y: jfloat,
) {
    send(Message::Scroll(vec2(x, y)));
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeKey<'local>(
    _env: EnvUnowned<'local>,
    _: JClass<'local>,
    code: jint,
    scan_code: jint,
    pressed: jboolean,
    repeat: jint,
    meta: jint,
    character: jint,
    layout_character: jint,
) -> jboolean {
    let character = unicode(character);
    let key = Key::from_typed(unicode(layout_character), key(code));
    let types = character.is_some_and(|character| !character.is_control());
    let handled = key.is_some() || types || is_modifier(code);
    let text = character.map(String::from);
    if handled {
        send(Message::Key {
            key,
            pressed,
            repeat: repeat > 0,
            evdev: u32::try_from(scan_code).ok().filter(|evdev| *evdev > 0),
            modifiers: modifiers(meta),
            text,
        });
    }
    handled
}

// unsafe(ffi)
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_be3_beui_BeuiView_nativeIme<'local>(
    env: EnvUnowned<'local>,
    _: JClass<'local>,
    kind: jint,
    first: jlong,
    second: jlong,
    text: JString<'local>,
    serial: jlong,
) {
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
    send(Message::Ime {
        event,
        serial: u64::try_from(serial).unwrap_or(0),
    });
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

/// Hands on the PNG that the image `id` was read as, if it was: to the paste it is for, or, one the
/// keyboard gave, to the focus.
fn image_read(id: jlong, png: Option<Vec<u8>>) {
    let image = png.map(ClipItem::png);
    let answer = {
        let mut images = IMAGES.lock().unwrap_or_else(PoisonError::into_inner);
        let index = images.1.iter().position(|(waiting, _)| *waiting == id);
        index.map(|index| images.1.swap_remove(index).1)
    };
    match (answer, image) {
        (Some(answer), image) => answer.send(image),
        (None, Some(image)) => {
            send(Message::Pasted(image));
        }
        (None, None) => {}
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
