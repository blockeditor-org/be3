//! Back on the HTML core: the browser's back and Android's back are reported to the page's
//! layer listener as one `BackGesture::Invoked` (the web has no gesture in progress), which
//! decides what they reach (projects/be3/guides/beui/overlays.md). The core decides nothing.
//!
//! While the listener says back is taken (`set_wants`), the page holds one history entry of its
//! own, marked `beuiBack`, which the back button and Android's back pop; when it is no longer
//! taken the entry is taken back, brought in step once a frame. Browsers skip an entry made
//! without a user activation, so a page may get only one back per activation before back
//! leaves it.
//!
//! Not a `CloseWatcher`: Esc is a close request too, so a watcher would take Esc from the
//! layers' own Escape reports.

use std::cell::Cell;

use beui_tree::reactive::Callback;
use beui_types::LayerReport;

thread_local! {
    /// Hears back, and Escape with the focus in no layer (`set_listener`).
    static LISTENER: Cell<Callback<LayerReport, bool>> = Cell::new(Callback::empty());
    /// Whether the listener takes back now (`set_wants`).
    static WANTS: Cell<bool> = const { Cell::new(false) };
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// Whether what back reaches changed since history was last brought in step, so a frame
    /// with nothing changed does no work.
    static DIRTY: Cell<bool> = const { Cell::new(false) };
}

/// Hands the page's layer listener what its layers hear as a whole.
pub fn set_listener(listener: Callback<LayerReport, bool>) {
    LISTENER.with(|held| held.set(listener));
    changed();
}

/// Whether the layer listener takes back now: while it does, the page holds its history entry.
pub fn set_wants(wants: bool) {
    if WANTS.with(|held| held.replace(wants)) != wants {
        changed();
    }
}

/// `report` handed to the layer listener; `None` while there is none.
pub fn report(report: LayerReport) -> Option<bool> {
    let listener = LISTENER.with(Cell::get);
    (!listener.is_empty()).then(|| listener.call(report))
}

/// What back reaches changes many times a flush; history is brought in step once, on the next
/// frame.
fn changed() {
    #[cfg(target_arch = "wasm32")]
    {
        web::watch();
        web::mark();
    }
    crate::frame::request_frame();
}

/// A layer opened, closed or rose. Only history is touched here; the layer's own change asks
/// for its frame.
pub(crate) fn layers_changed() {
    #[cfg(target_arch = "wasm32")]
    {
        web::watch();
        web::mark();
    }
}

/// The page starts: a reload may have left it on its own entry, which is taken over before
/// anything asks for back.
#[cfg(target_arch = "wasm32")]
pub(crate) fn start() {
    web::watch();
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use beui_types::{BackGesture, LayerReport};
    use wasm_bindgen::JsValue;

    use super::{DIRTY, WANTS};
    use crate::dom::{Listener, call};

    const MARKER: &str = "beuiBack";

    #[derive(Default)]
    struct Held {
        /// The pass that brings history in step each frame, and the popstate listener.
        pass: Option<(Rc<dyn Fn() -> bool>, Listener)>,
    }

    thread_local! {
        static HELD: RefCell<Held> = RefCell::default();
        /// Whether the page's own entry is current.
        static PUSHED: Cell<bool> = const { Cell::new(false) };
        /// `history.length` when the entry was pushed: a popstate that finds it changed
        /// was a navigation forward (a `#` link), not back.
        static LENGTH: Cell<f64> = const { Cell::new(0.0) };
        /// The page took its entry back and the popstate has not come: the next popstate
        /// is that retraction, whatever else it might have been.
        static RETRACTING: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn mark() {
        DIRTY.with(|dirty| dirty.set(true));
        crate::frame::request_frame();
    }

    pub(super) fn watch() {
        let installed = HELD.with(|held| {
            let mut held = held.borrow_mut();
            if held.pass.is_some() {
                return false;
            }
            let Some(window) = crate::dom::window() else {
                return false;
            };
            let pass: Rc<dyn Fn() -> bool> = Rc::new(|| {
                if DIRTY.with(|dirty| dirty.replace(false)) {
                    sync();
                }
                false
            });
            crate::frame::hold_layout(&pass);
            let listener =
                crate::dom::listen(window.as_ref(), "popstate", false, |_: web_sys::Event| {
                    popped()
                });
            held.pass = Some((pass, listener));
            true
        });
        if installed {
            adopt_entry();
        }
    }

    /// A reload, or a return without the back-forward cache, may land on the page's own
    /// entry from before. The entry below it belongs to a document that is gone, so
    /// stepping off with `history.back()` would load the page again: the marker is
    /// cleared in place instead, and a fresh entry is pushed if something wants one.
    fn adopt_entry() {
        let Some(history) = history() else {
            return;
        };
        if on_own_entry(&history) {
            call(&history, "replaceState", &[JsValue::NULL, "".into()]);
            mark();
        }
    }

    fn history() -> Option<JsValue> {
        let window = crate::dom::window()?;
        js_sys::Reflect::get(&window, &"history".into()).ok()
    }

    fn length(history: &JsValue) -> f64 {
        js_sys::Reflect::get(history, &"length".into())
            .ok()
            .and_then(|length| length.as_f64())
            .unwrap_or(0.0)
    }

    fn on_own_entry(history: &JsValue) -> bool {
        js_sys::Reflect::get(history, &"state".into())
            .ok()
            .filter(JsValue::is_object)
            .and_then(|state| js_sys::Reflect::get(&state, &MARKER.into()).ok())
            .is_some_and(|marked| marked.is_truthy())
    }

    fn invoke() {
        super::report(LayerReport::Back(BackGesture::Invoked));
        beui_reactive::flush();
        mark();
    }

    fn sync() {
        let wanted = WANTS.with(Cell::get);
        let Some(history) = history() else {
            return;
        };
        let pushed = PUSHED.with(Cell::get);
        if wanted && !pushed {
            if on_own_entry(&history) {
                // While the entry's retraction is on its way, popped() marks again once
                // it comes. If it never does (a `back` that did nothing, a dropped
                // popstate) nothing pushes and back leaves the page, rather than this
                // polling every frame.
                if !RETRACTING.with(Cell::get) {
                    PUSHED.with(|pushed| pushed.set(true));
                    LENGTH.with(|held| held.set(length(&history)));
                }
                return;
            }
            let marker = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&marker, &MARKER.into(), &true.into());
            if call(&history, "pushState", &[marker.into(), "".into()]).is_some() {
                PUSHED.with(|pushed| pushed.set(true));
                LENGTH.with(|held| held.set(length(&history)));
            }
        } else if !wanted && pushed {
            PUSHED.with(|pushed| pushed.set(false));
            if on_own_entry(&history) {
                RETRACTING.with(|retracting| retracting.set(true));
                call(&history, "back", &[]);
            }
        }
    }

    fn popped() {
        let Some(history) = history() else {
            return;
        };
        if RETRACTING.with(|retracting| retracting.replace(false)) {
            // Whatever this popstate was, it ends the retraction. If it landed on the
            // page's own entry (a forward) that entry holds again.
            PUSHED.with(|pushed| pushed.set(on_own_entry(&history)));
            mark();
            return;
        }
        if on_own_entry(&history) {
            // Forward onto the page's own entry: it holds again, and nothing went back.
            PUSHED.with(|pushed| pushed.set(true));
            mark();
            return;
        }
        if !PUSHED.with(|pushed| pushed.replace(false)) {
            return;
        }
        if length(&history) != LENGTH.with(Cell::get) {
            // A navigation forward (a `#` link) left the entry behind; it was no back.
            mark();
            return;
        }
        invoke();
    }
}
