//! What shows a window: an activity, its view and surface, its keyboard, its back gesture and its
//! accessibility tree, and the calls into Java that change them.

use std::sync::{Arc, PoisonError};

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use accesskit_android::InjectingAdapter;
use be_lib_ui_types::clipboard::formats;
use be_lib_ui_types::{FileSave, ImeArea, ImeText, WindowId};
use be_lib_window_system::clip::Clip;
use be_lib_window_system::file_picker::{FilePickAnswer, FilePickRequest};
use be_lib_window_system::file_saver::{FileSaveAnswer, FileSaveRequest};
use be_lib_window_system::links::Unopened;
use be_lib_window_system::window::{Appearance, Icon, Rgba, SystemBars, WindowState};
use jni::errors::Error as JniError;
use jni::objects::{JObject, JValue};
use jni::refs::Global;
use jni::sys::{jint, jlong};
use jni::vm::JavaVM;
use jni::{Env, jni_sig, jni_str};

use crate::{
    HandedSurface, Happened, Message, PICKS, SAVES, in_frame, java_failed, on_front_activity,
    shared, take_pick, take_save,
};

impl HandedSurface {
    pub(crate) fn is(&self, other: &Self) -> bool {
        self.surface == other.surface && self.handed == other.handed
    }
}

/// Brings `window` before the person: in the task that shows it, or else in one of its own.
pub(crate) fn show(window: WindowId) {
    ask_front(window, |env, activity, window| {
        env.call_method(
            activity,
            jni_str!("showWindow"),
            jni_sig!("(J)V"),
            &[window],
        )?;
        Ok(())
    });
}

/// Takes away the task that shows `window`.
pub(crate) fn close(window: WindowId) {
    ask_front(window, |env, activity, window| {
        env.call_method(
            activity,
            jni_str!("closeWindow"),
            jni_sig!("(J)V"),
            &[window],
        )?;
        Ok(())
    });
}

fn ask_front(
    window: WindowId,
    call: impl for<'a> FnOnce(&mut Env<'a>, &JObject<'a>, JValue<'_>) -> Result<(), JniError>,
) {
    let window = JValue::Long(window.raw().cast_signed());
    if let Err(error) = on_front_activity(|env, activity| call(env, activity, window)) {
        java_failed(&error);
    }
}

fn in_java(call: impl FnOnce(&mut Env) -> Result<(), JniError>) -> Result<(), JniError> {
    JavaVM::singleton()?.attach_current_thread(call)
}

/// Calls into Java where nothing waits on what comes of it, and says whether that went.
fn tell_java(call: impl FnOnce(&mut Env) -> Result<(), JniError>) -> bool {
    let told = in_java(call);
    if let Err(error) = &told {
        java_failed(error);
    }
    told.is_ok()
}

/// Runs each `drawingFinished`: the surface has a frame on it, or none is coming.
pub(crate) fn finished(redraws: &[Global<JObject<'static>>]) {
    tell_java(|env| {
        for finished in redraws {
            env.call_method(finished.as_obj(), jni_str!("run"), jni_sig!("()V"), &[])?;
        }
        Ok(())
    });
}

/// Whether an image can be pasted where the focus is.
fn takes_images(window: &WindowState) -> bool {
    let mut pastes = window.requests.pastes.iter();
    pastes.any(|format| format == formats::PNG)
}

/// `color` as Android writes one.
fn argb(Rgba([red, green, blue, alpha]): Rgba) -> jint {
    jint::from_be_bytes([alpha, red, green, blue])
}

/// A window as Android shows it. Its activity comes after it was asked for, and another takes that
/// one's place as the system ends it and the person comes back.
pub(crate) struct Shown {
    pub(crate) window: WindowId,
    view: Option<Arc<Global<JObject<'static>>>>,
    accessibility: Option<InjectingAdapter>,
    pub(crate) ime_serial: u64,
    sent_ime: Option<(Option<ImeText>, u64)>,
    keyboard_shown: bool,
    /// Whether the activity was told that its window has something to show (`reveal`).
    revealed: bool,
    light_bars: Option<bool>,
    /// What its task was last called, and the icon it was given.
    described: Option<(Option<String>, Option<Icon>)>,
    /// What Android waits on before it shows the surface (`Happened::RedrawNeeded`).
    pub(crate) redraws: Vec<Global<JObject<'static>>>,
    /// The surface it was handed last, while it lasts.
    pub(crate) surface: Option<HandedSurface>,
    /// Whether the log says that the surface shows the window (`say_ready`).
    said_ready: bool,
    /// The surface's pixels per logical pixel, which its input is at.
    pub(crate) density: f32,
}

impl Shown {
    pub(crate) fn new(window: WindowId) -> Self {
        Self {
            window,
            view: None,
            accessibility: None,
            ime_serial: 0,
            sent_ime: None,
            keyboard_shown: false,
            revealed: false,
            light_bars: None,
            described: None,
            redraws: Vec::new(),
            surface: None,
            said_ready: false,
            density: 1.0,
        }
    }

    /// Lets go of what Android still waits on, as the window is gone.
    pub(crate) fn end(mut self) {
        self.stop_describing();
        self.drawn();
    }

    fn stop_describing(&mut self) {
        if let Some(accessibility) = self.accessibility.take() {
            in_frame(|| drop(accessibility));
        }
    }

    /// Another activity shows it now, which is told all that `state` asks for.
    pub(crate) fn shown_by(&mut self, view: Arc<Global<JObject<'static>>>, state: &WindowState) {
        self.stop_describing();
        self.view = Some(view);
        self.attach_accessibility();
        self.ime_serial = 0;
        self.sent_ime = None;
        self.light_bars = None;
        self.described = None;
        let ime = state.requests.ime.as_ref();
        self.sync_ime(ime);
        if ime.is_some_and(|area| area.keyboard.shown()) {
            self.set_keyboard(true, state);
        }
        if state.requests.handles_back {
            self.set_back_handled(true);
        }
    }

    pub(crate) fn show(&mut self, state: &WindowState, last: &WindowState) {
        if state.requests.handles_back != last.requests.handles_back {
            self.set_back_handled(state.requests.handles_back);
        }
        self.sync_ime(state.requests.ime.as_ref());
        // What it is asked for: again once another field, or the same one unmasked, asks.
        let asks = |window: &WindowState| {
            let ime = window.requests.ime.as_ref();
            ime.filter(|area| area.keyboard.shown())
                .map(|area| (area.keyboard, area.masked, takes_images(window)))
        };
        let (wanted, asked) = (asks(state), asks(last));
        if wanted != asked {
            self.set_keyboard(wanted.is_some(), state);
        }
        if state.requests.keyboard_toggles != last.requests.keyboard_toggles {
            self.set_keyboard(!self.keyboard_shown, state);
        }
    }

    pub(crate) fn describe(&mut self, tree: &mut dyn FnMut() -> TreeUpdate) {
        let Some(accessibility) = &mut self.accessibility else {
            return;
        };
        in_frame(|| {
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

    /// Has the system's bars, and its list of recent apps, show the window as `appearance` says.
    pub(crate) fn sync_appearance(&mut self, appearance: &Appearance) {
        if self.view.is_none() {
            return;
        }
        self.sync_bars(appearance.system_bars);
        // The main one is called what the app is.
        let named = self.described.as_ref();
        let named = named
            .is_some_and(|(title, icon)| (title, icon) == (&appearance.title, &appearance.icon));
        if !self.window.is_main() && !named {
            self.name(appearance);
            self.described = Some((appearance.title.clone(), appearance.icon.clone()));
        }
    }

    fn name(&self, appearance: &Appearance) {
        let Some(view) = &self.view else {
            return;
        };
        let (side, coverage) = match &appearance.icon {
            Some(icon) => (icon.side, &*icon.coverage),
            None => (0, &[][..]),
        };
        let plate = argb(appearance.clear_color);
        let glyph = match appearance.system_bars {
            SystemBars::Light => 0xFF00_0000_u32,
            SystemBars::Dark => 0xFFFF_FFFF,
        };
        tell_java(|env| {
            let title = env.new_string(appearance.title.as_deref().unwrap_or_default())?;
            let coverage = env.byte_array_from_slice(coverage)?;
            env.call_method(
                view.as_obj(),
                jni_str!("describe"),
                jni_sig!("(Ljava/lang/String;I[BII)V"),
                &[
                    JValue::Object(&title),
                    JValue::Int(jint::try_from(side).unwrap_or(0)),
                    JValue::Object(&coverage),
                    JValue::Int(plate),
                    JValue::Int(glyph.cast_signed()),
                ],
            )?;
            Ok(())
        });
    }

    fn sync_ime(&mut self, ime: Option<&ImeArea>) {
        let sent = (ime.and_then(|area| area.text.clone()), self.ime_serial);
        if self.sent_ime.as_ref() != Some(&sent) {
            self.set_ime_text(sent.0.as_ref(), sent.1);
            self.sent_ime = Some(sent);
        }
    }

    /// Tells Android the surface has a frame on it, or that none is coming.
    pub(crate) fn drawn(&mut self) {
        if self.redraws.is_empty() {
            return;
        }
        let redraws = std::mem::take(&mut self.redraws);
        finished(&redraws);
    }

    /// Lets the activity's window be drawn, over the system's splash screen, now that there is
    /// something in it (`BeuiActivity.keepUnseen`).
    pub(crate) fn reveal(&mut self) {
        if self.revealed {
            return;
        }
        let Some(view) = &self.view else {
            return;
        };
        self.revealed = tell_java(|env| {
            env.call_method(view.as_obj(), jni_str!("reveal"), jni_sig!("()V"), &[])?;
            Ok(())
        });
    }

    /// Draws into another surface than before.
    pub(crate) fn take_surface(&mut self, handed: HandedSurface) {
        self.surface = Some(handed);
        self.said_ready = false;
    }

    /// Logs, once for each surface, that a frame of the window is on it, whole rather than saying
    /// that it loads: scripts/android-emulator waits for it where the app is brought back.
    pub(crate) fn say_ready(&mut self) {
        if !std::mem::replace(&mut self.said_ready, true) {
            eprintln!("beui: window {} shows on a new surface", self.window.raw());
        }
    }

    /// Shows the keyboard for what has the focus of `window`, or puts it away. It offers images
    /// (stickers, screenshots) where they can be pasted.
    fn set_keyboard(&mut self, shown: bool, window: &WindowState) {
        let ime = window.requests.ime.as_ref();
        self.keyboard_shown = shown;
        let Some(view) = &self.view else {
            return;
        };
        tell_java(|env| {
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
        tell_java(|env| {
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
        tell_java(|env| {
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
        tell_java(|env| {
            env.call_method(
                view.as_obj(),
                jni_str!("setBackHandled"),
                jni_sig!("(Z)V"),
                &[JValue::Bool(handled)],
            )?;
            Ok(())
        });
    }

    pub(crate) fn share(&self, clip: &Clip) {
        let (Some(view), Some(text)) = (&self.view, clip.plain_text()) else {
            return;
        };
        tell_java(|env| {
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

    pub(crate) fn open_link(&self, url: &str) -> Result<(), Unopened> {
        let failed = |why: &str| Unopened::Failed(format!("Could not open a browser: {why}."));
        let view = self.view.as_ref().ok_or_else(|| failed("no window"))?;
        in_java(|env| {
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

    pub(crate) fn finish_activity(&self) {
        let Some(view) = &self.view else {
            return;
        };
        tell_java(|env| {
            env.call_method(
                view.as_obj(),
                jni_str!("finishActivity"),
                jni_sig!("()V"),
                &[],
            )?;
            Ok(())
        });
    }

    pub(crate) fn pick_file(&self, request: FilePickRequest, answer: FilePickAnswer) {
        let Some(view) = &self.view else {
            answer.send(Err("Choosing a file is unavailable right now".into()));
            return;
        };
        let id = request.id;
        PICKS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(answer);
        let started = in_java(|env| {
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

    pub(crate) fn save_file(&self, request: FileSaveRequest, answer: FileSaveAnswer) {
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
        let started = in_java(|env| {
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

    // unsafe(ffi)
    fn attach_accessibility(&mut self) {
        let Some(view) = &self.view else {
            return;
        };
        let window = self.window;
        let adapter = JavaVM::singleton().and_then(|vm| {
            vm.attach_current_thread(|env| -> Result<_, JniError> {
                let mut env =
                    unsafe { accesskit_android::jni::JNIEnv::from_raw(env.get_raw().cast()) }
                        .map_err(|_| JniError::NullPtr("JNIEnv"))?;
                let host = unsafe {
                    accesskit_android::jni::objects::JObject::from_raw(view.as_raw().cast())
                };
                Ok(InjectingAdapter::new(
                    &mut env,
                    &host,
                    Reader(window),
                    Reader(window),
                ))
            })
        });
        match adapter {
            Ok(adapter) => self.accessibility = Some(adapter),
            Err(error) => eprintln!("beui: accessibility is unavailable: {error}"),
        }
    }

    /// Asks to hear as the display next refreshes (`Message::Refresh`), and says whether Java could
    /// be asked.
    pub(crate) fn ask_refresh(&self) -> bool {
        let Some(view) = &self.view else {
            return false;
        };
        tell_java(|env| {
            env.call_method(view.as_obj(), jni_str!("askRefresh"), jni_sig!("()V"), &[])?;
            Ok(())
        })
    }
}

/// What reads a window to the person, and acts in it for them.
struct Reader(WindowId);

impl Reader {
    fn tell(&self, happened: Happened) {
        let _ = shared().sender.send(Message::In(self.0, happened));
    }
}

impl ActivationHandler for Reader {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.tell(Happened::InitialTreeRequested);
        None
    }
}

impl ActionHandler for Reader {
    fn do_action(&mut self, request: ActionRequest) {
        self.tell(Happened::Action(request));
    }
}
