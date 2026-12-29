//! A document's preferences as resolved from their layers (theme, motion, canvas touch, text
//! scale, main pointer), and the colour definitions it resolves named colours in.

use crate::document::Document;
use beui_reactive::{Get, Set};
use beui_types::color::ColorScheme;
use beui_types::{
    CanvasTouch, Color, Color32, ColorSheet, MainPointer, Motion, Palette, PreferenceLayers,
    Preferences, TextScale, ThemeKind,
};
use std::rc::Rc;

/// A document's preferences (`Document::preferences`): the layers they resolve from, and
/// the signals views follow as they change.
pub struct DocumentPreferences {
    motion: ::beui_reactive::OwnedSignal<Motion>,
    theme: ::beui_reactive::OwnedSignal<ThemeKind>,
    canvas_touch: ::beui_reactive::OwnedSignal<CanvasTouch>,
    text_scale: ::beui_reactive::OwnedSignal<TextScale>,
    pointer: ::beui_reactive::OwnedSignal<MainPointer>,
    layers: ::beui_reactive::OwnedSignal<PreferenceLayers>,
    colors: Rc<ColorSheet>,
}

impl DocumentPreferences {
    pub(crate) fn new() -> Self {
        Self {
            motion: ::beui_reactive::OwnedSignal::new(Motion::default()),
            theme: ::beui_reactive::OwnedSignal::new(ThemeKind::default()),
            canvas_touch: ::beui_reactive::OwnedSignal::new(Default::default()),
            text_scale: ::beui_reactive::OwnedSignal::new(Default::default()),
            pointer: ::beui_reactive::OwnedSignal::new(Default::default()),
            layers: ::beui_reactive::OwnedSignal::new(Default::default()),
            colors: Rc::default(),
        }
    }

    /// The motion the preferences ask for now.
    pub fn motion(&self) -> Motion {
        self.motion.get_untracked()
    }

    /// The motion the preferences ask for, as it changes.
    pub fn watch_motion(&self) -> ::beui_reactive::ReadSignal<Motion> {
        self.motion.read_only()
    }

    /// What the preferences resolve to now.
    pub fn current(&self) -> Preferences {
        Preferences {
            theme: self.theme.get_untracked(),
            motion: self.motion.get_untracked(),
            canvas_touch: self.canvas_touch.get_untracked(),
            text_scale: self.text_scale.get_untracked(),
            pointer: self.pointer.get_untracked(),
        }
    }

    /// What a touch on a canvas does (draw or pan), as it changes.
    pub fn watch_canvas_touch(&self) -> ::beui_reactive::ReadSignal<CanvasTouch> {
        self.canvas_touch.read_only()
    }

    /// How much larger than drawn the person has text shown, as it changes.
    pub fn watch_text_scale(&self) -> ::beui_reactive::ReadSignal<TextScale> {
        self.text_scale.read_only()
    }

    pub(crate) fn color_scheme(&self) -> ColorScheme {
        self.theme.get_untracked().into()
    }

    /// What `color` is on a surface that has `palette`, or on one of none.
    pub(crate) fn resolve_color(&self, color: Color, palette: Option<Palette>) -> Color32 {
        self.colors.resolve(color, palette, self.color_scheme())
    }

    pub(crate) fn has(&self, palette: Palette) -> bool {
        self.colors.has(palette)
    }

    pub(crate) fn colors(&self) -> Rc<ColorSheet> {
        Rc::clone(&self.colors)
    }

    /// Takes `colors`; whether what is drawn changes with them.
    pub(crate) fn set_colors(&mut self, colors: ColorSheet) -> bool {
        if *self.colors == colors {
            return false;
        }
        let repaints = self.colors.redraws(&colors);
        self.colors = Rc::new(colors);
        repaints
    }

    /// The theme the preferences resolve to, as it changes.
    pub fn watch_theme(&self) -> ::beui_reactive::ReadSignal<ThemeKind> {
        self.theme.read_only()
    }

    /// How finely the device's main pointer points, as it changes.
    pub fn watch_main_pointer(&self) -> ::beui_reactive::ReadSignal<MainPointer> {
        self.pointer.read_only()
    }

    /// The layers the preferences resolve from, as they change.
    pub fn watch_layers(&self) -> ::beui_reactive::ReadSignal<PreferenceLayers> {
        self.layers.read_only()
    }

    pub(crate) fn holds(&self, layers: &PreferenceLayers) -> bool {
        self.layers.get_untracked() == *layers
    }

    /// Follows `layers`, resolved; whether what is drawn changes with them (the motion, or the
    /// colour scheme).
    pub(crate) fn apply(document: &mut Document, layers: PreferenceLayers) -> bool {
        let held = &document.preferences;
        let (motion, theme) = (held.motion.handle(), held.theme.handle());
        let (canvas_touch, held_layers) = (held.canvas_touch.handle(), held.layers.handle());
        let (text_scale, pointer) = (held.text_scale.handle(), held.pointer.handle());
        let preferences = layers.resolve();
        document.lend(|| {
            held_layers.set(layers);
            let mut repaints = false;
            if motion.get_untracked() != preferences.motion {
                repaints = true;
                motion.set(preferences.motion);
            }
            let before = theme.get_untracked();
            if before != preferences.theme {
                repaints |= ColorScheme::from(before) != ColorScheme::from(preferences.theme);
                theme.set(preferences.theme);
            }
            canvas_touch.set(preferences.canvas_touch);
            text_scale.set(preferences.text_scale);
            pointer.set(preferences.pointer);
            repaints
        })
    }
}
