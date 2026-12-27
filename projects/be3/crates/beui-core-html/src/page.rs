use beui_reactive::{Get, Memo, ReadSignal, Signal, Trigger, create_memo};
use beui_types::Vec2;
use beui_types::{
    MainPointer, Motion, PreferenceLayer, PreferenceLayers, PreferenceSource, Preferences,
    TextScale, ThemeKind,
};

#[derive(Clone, Copy)]
struct PageSignals {
    /// What the browser prefers.
    browser: Signal<PreferenceLayer>,
    layers: Signal<PreferenceLayers>,
    text_scale: Signal<TextScale>,
    pointer: Signal<MainPointer>,
    viewport: Signal<Vec2>,
    pixels_per_point: Signal<f32>,
    share_sheet: Signal<bool>,
    fonts_loaded: Trigger,
}

thread_local! {
    static HELD: std::cell::RefCell<be_lib_window_system::clip::HeldClip> = std::cell::RefCell::default();
    static SIGNALS: PageSignals = PageSignals {
        browser: crate::global_signal(PreferenceLayer::EMPTY),
        layers: crate::global_signal(PreferenceLayers::default()),
        text_scale: crate::global_signal(TextScale::default()),
        pointer: crate::global_signal(MainPointer::default()),
        viewport: crate::global_signal(Vec2::ZERO),
        pixels_per_point: crate::global_signal(1.0),
        share_sheet: crate::global_signal(false),
        fonts_loaded: crate::global_trigger(),
    };
}

thread_local! {
    static PRESSED: std::cell::Cell<Pressed> = const { std::cell::Cell::new(Pressed::Nothing) };
}

/// What was last pressed.
#[derive(Clone, Copy, PartialEq)]
pub enum Pressed {
    Nothing,
    Key,
    Mouse,
    Pen,
    Finger,
}

pub fn note_pressed(pressed: Pressed) {
    PRESSED.with(|last| last.set(pressed));
}

pub fn keys_at_hand() -> bool {
    matches!(
        PRESSED.with(std::cell::Cell::get),
        Pressed::Key | Pressed::Mouse
    )
}

pub fn keyed() -> bool {
    PRESSED.with(std::cell::Cell::get) == Pressed::Key
}

pub fn touched_by_finger() -> bool {
    PRESSED.with(std::cell::Cell::get) == Pressed::Finger
}

fn signals() -> PageSignals {
    SIGNALS.with(|signals| *signals)
}

pub fn choose_theme(theme: Option<ThemeKind>) {
    let layers = signals().layers.get_untracked();
    set_preference_layer(
        PreferenceSource::Program,
        PreferenceLayer {
            theme,
            ..layers.layer(PreferenceSource::Program)
        },
    );
}

pub fn set_preference_layer(source: PreferenceSource, layer: PreferenceLayer) {
    use beui_reactive::Set;

    let layers = signals().layers;
    let mut changed = layers.get_untracked();
    *changed.layer_mut(source) = layer;
    layers.set(changed);
    settled();
}

/// Hands on what the preferences now resolve to.
fn settled() {
    use beui_reactive::Set;

    let preferences = beui_reactive::untrack(resolved);
    signals().text_scale.set(preferences.text_scale);
    signals().pointer.set(preferences.pointer);
}

pub fn watch_text_scale() -> ReadSignal<TextScale> {
    signals().text_scale.read_only()
}

pub fn watch_main_pointer() -> ReadSignal<MainPointer> {
    signals().pointer.read_only()
}

pub fn chosen_theme() -> Memo<Option<ThemeKind>> {
    let layers = signals().layers;
    create_memo(move || {
        let layers = layers.get();
        layers
            .layer(PreferenceSource::Developer)
            .over(layers.layer(PreferenceSource::Program))
            .theme
    })
}

pub fn use_preference_layers() -> Memo<PreferenceLayers> {
    create_memo(layers)
}

/// The layers, what the browser prefers under what else the system does.
fn layers() -> PreferenceLayers {
    let signals = signals();
    let mut layers = signals.layers.get();
    let system = layers
        .layer(PreferenceSource::System)
        .over(signals.browser.get());
    *layers.layer_mut(PreferenceSource::System) = system;
    layers
}

fn resolved() -> Preferences {
    layers().resolve()
}

pub fn color_scheme() -> beui_types::ColorScheme {
    resolved().theme.into()
}

pub fn use_preferences() -> Memo<Preferences> {
    let layers = use_preference_layers();
    create_memo(move || layers.get().resolve())
}

pub fn motion() -> Motion {
    beui_reactive::untrack(resolved).motion
}

pub fn watch_motion() -> Memo<Motion> {
    let preferences = use_preferences();
    create_memo(move || preferences.get().motion)
}

pub fn use_viewport_size() -> ReadSignal<Vec2> {
    signals().viewport.read_only()
}

pub fn pixels_per_point() -> ReadSignal<f32> {
    signals().pixels_per_point.read_only()
}

pub fn use_font_changes() -> Trigger {
    signals().fonts_loaded
}

/// Writes the clip's plain text to the system clipboard (empty when it has
/// none, so another program's text does not stay to drop it) and keeps the
/// clip, so a paste in this page answers its other representations (be3
/// formats, lazy ones) from it while the clipboard's text is still what it
/// wrote.
pub fn copy(clip: &be_lib_window_system::clip::Clip) {
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = crate::dom::window() {
        let text = clip.plain_text().unwrap_or_default();
        let _ = window.navigator().clipboard().write_text(&text);
    }
    HELD.with(|held| held.borrow_mut().copy(clip.clone()));
}

/// Hands `clip` to the browser's share sheet, from the press that asks for it.
pub fn share(clip: &be_lib_window_system::clip::Clip) {
    #[cfg(target_arch = "wasm32")]
    beui_web_input::share::share(clip);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = clip;
}

/// Whether the browser has a share sheet for `share`.
pub fn use_share_sheet() -> ReadSignal<bool> {
    signals().share_sheet.read_only()
}

/// The clip this page copied, while `text`, the plain text a paste carries,
/// is still what it wrote; dropped once another program has copied.
pub fn held(text: Option<&str>) -> Option<be_lib_window_system::clip::Clip> {
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        let ours = held.wrote(text);
        held.current(ours).cloned()
    })
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn watch(window: &web_sys::Window) -> Vec<crate::dom::Listener> {
    use beui_reactive::Set;

    let signals = signals();
    let mut listeners = Vec::new();
    // How many pointers are down. What the browser prefers waits for them all to lift, so nothing
    // is laid out anew under a finger.
    let pressing = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let report = {
        let window = window.clone();
        let pressing = pressing.clone();
        move || {
            let query = |media: &str| {
                window
                    .match_media(media)
                    .ok()
                    .flatten()
                    .is_some_and(|list| list.matches())
            };
            if pressing.get() == 0 {
                signals.browser.set(PreferenceLayer {
                    theme: match (
                        query("(prefers-color-scheme: dark)"),
                        query("(prefers-color-scheme: light)"),
                    ) {
                        (true, _) => Some(ThemeKind::Dark),
                        (false, true) => Some(ThemeKind::Light),
                        (false, false) => None,
                    },
                    motion: query("(prefers-reduced-motion: reduce)").then_some(Motion::Instant),
                    canvas_touch: None,
                    text_scale: None,
                    pointer: query("(pointer: coarse)").then_some(MainPointer::Coarse),
                });
                settled();
            }
            let size = Vec2::new(
                window
                    .inner_width()
                    .ok()
                    .and_then(|width| width.as_f64())
                    .unwrap_or_default() as f32,
                window
                    .inner_height()
                    .ok()
                    .and_then(|height| height.as_f64())
                    .unwrap_or_default() as f32,
            );
            let scale = window.device_pixel_ratio() as f32;
            signals.viewport.set(size);
            signals.pixels_per_point.set(scale);
            crate::frame::request_frame();
        }
    };
    report();
    // The browser's preferences changed while a pointer was down.
    let waits = std::rc::Rc::new(std::cell::Cell::new(false));
    signals
        .share_sheet
        .set(beui_web_input::share::has_share_sheet());
    for media in [
        "(prefers-color-scheme: dark)",
        "(prefers-color-scheme: light)",
        "(prefers-reduced-motion: reduce)",
        "(pointer: coarse)",
    ] {
        if let Some(list) = window.match_media(media).ok().flatten() {
            let (report, pressing, waits) = (report.clone(), pressing.clone(), waits.clone());
            listeners.push(crate::dom::listen(
                list.as_ref(),
                "change",
                false,
                move |_: web_sys::Event| {
                    waits.set(pressing.get() > 0);
                    report();
                },
            ));
        }
    }
    let pressed = pressing.clone();
    listeners.push(crate::dom::listen(
        window.as_ref(),
        "pointerdown",
        true,
        move |_: web_sys::PointerEvent| pressed.set(pressed.get() + 1),
    ));
    for ended in ["pointerup", "pointercancel"] {
        let (report, pressing, waits) = (report.clone(), pressing.clone(), waits.clone());
        listeners.push(crate::dom::listen(
            window.as_ref(),
            ended,
            true,
            move |_: web_sys::PointerEvent| {
                pressing.set(pressing.get().saturating_sub(1));
                if pressing.get() == 0 && waits.take() {
                    report();
                }
            },
        ));
    }
    let resized = report.clone();
    listeners.push(crate::dom::listen(
        window.as_ref(),
        "resize",
        false,
        move |_: web_sys::Event| resized(),
    ));
    listeners.push(crate::dom::listen(
        window.as_ref(),
        "scroll",
        true,
        |_: web_sys::Event| crate::frame::request_frame(),
    ));
    if let Some(fonts) = window.document().map(|document| document.fonts()) {
        listeners.push(crate::dom::listen(
            fonts.as_ref(),
            "loadingdone",
            false,
            move |_: web_sys::Event| {
                signals.fonts_loaded.notify();
                crate::frame::request_frame();
            },
        ));
    }
    listeners
}

pub fn set_title(title: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(document) = crate::dom::document() {
        document.set_title(title);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = title;
}

pub fn set_background(color: beui_types::Color32) {
    #[cfg(target_arch = "wasm32")]
    if let Some(document) = crate::dom::document() {
        let css = crate::css::literal_color(color);
        if let Some(body) = document.body() {
            let _ = body.style().set_property("background-color", &css);
        }
        let meta = document
            .query_selector("meta[name=\"theme-color\"]")
            .ok()
            .flatten()
            .or_else(|| {
                let meta = document.create_element("meta").ok()?;
                meta.set_attribute("name", "theme-color").ok()?;
                document.head()?.append_child(&meta).ok()?;
                Some(meta)
            });
        if let Some(meta) = meta {
            let _ = meta.set_attribute("content", &css);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = color;
}

#[cfg(test)]
mod tests;
