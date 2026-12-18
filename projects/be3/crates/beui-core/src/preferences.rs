//! A document's preferences as resolved from their layers (theme, motion, canvas touch), and the
//! colour definitions it resolves named colours in.

use beui_reactive::{Get, Set};
use beui_types::color::ColorScheme;
use beui_types::{
    CanvasTouch, Color, Color32, ColorDefinitions, Motion, PreferenceLayers, Preferences, ThemeKind,
};
use std::rc::Rc;

/// A document's preferences (`Document::preference_state`): the layers they resolve from, and
/// the signals views follow as they change.
pub struct DocumentPreferences {
    motion: ::beui_reactive::OwnedSignal<Motion>,
    theme: ::beui_reactive::OwnedSignal<ThemeKind>,
    canvas_touch: ::beui_reactive::OwnedSignal<CanvasTouch>,
    layers: ::beui_reactive::OwnedSignal<PreferenceLayers>,
    colors: Rc<ColorDefinitions>,
}

impl DocumentPreferences {
    pub(crate) fn new() -> Self {
        Self {
            motion: ::beui_reactive::OwnedSignal::new(Motion::default()),
            theme: ::beui_reactive::OwnedSignal::new(ThemeKind::default()),
            canvas_touch: ::beui_reactive::OwnedSignal::new(Default::default()),
            layers: ::beui_reactive::OwnedSignal::new(Default::default()),
            colors: Rc::default(),
        }
    }

    pub(crate) fn motion(&self) -> Motion {
        self.motion.get_untracked()
    }

    /// The motion the preferences ask for, as it changes; `Document::motion` reads it once. A
    /// component that animates follows this, while one that reads the motion as it starts something
    /// reads `Document::motion`.
    pub fn watch_motion(&self) -> ::beui_reactive::ReadSignal<Motion> {
        self.motion.read_only()
    }

    pub(crate) fn preferences(&self) -> Preferences {
        Preferences {
            theme: self.theme.get_untracked(),
            motion: self.motion.get_untracked(),
            canvas_touch: self.canvas_touch.get_untracked(),
        }
    }

    /// What a touch on a canvas does (draw or pan), as it changes.
    pub fn watch_canvas_touch(&self) -> ::beui_reactive::ReadSignal<CanvasTouch> {
        self.canvas_touch.read_only()
    }

    pub(crate) fn color_scheme(&self) -> ColorScheme {
        self.theme.get_untracked().into()
    }

    pub(crate) fn resolve_color(&self, color: Color) -> Color32 {
        color.resolve_in(&self.colors, self.color_scheme())
    }

    pub(crate) fn colors(&self) -> Rc<ColorDefinitions> {
        Rc::clone(&self.colors)
    }

    /// Takes `colors`; whether what is drawn changes with them.
    pub(crate) fn set_colors(&mut self, colors: ColorDefinitions) -> bool {
        if *self.colors == colors {
            return false;
        }
        let repaints = self
            .colors
            .iter()
            .any(|(var, held)| colors.get(var) != Some(held));
        self.colors = Rc::new(colors);
        repaints
    }

    /// The theme the preferences resolve to, as it changes.
    pub fn watch_theme(&self) -> ::beui_reactive::ReadSignal<ThemeKind> {
        self.theme.read_only()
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
    pub(crate) fn apply(&self, layers: PreferenceLayers) -> bool {
        let preferences = layers.resolve();
        self.layers.set(layers);
        let mut repaints = false;
        if self.motion.get_untracked() != preferences.motion {
            repaints = true;
            self.motion.set(preferences.motion);
        }
        let theme = self.theme.get_untracked();
        if theme != preferences.theme {
            repaints |= ColorScheme::from(theme) != ColorScheme::from(preferences.theme);
            self.theme.set(preferences.theme);
        }
        self.canvas_touch.set(preferences.canvas_touch);
        repaints
    }
}
