pub use crate::types::{
    CanvasTouch, GlassUse, MainPointer, Motion, PreferenceLayer, Preferences, ThemeKind,
};

use crate::text_scale::TextScale;

impl ThemeKind {
    pub const ALL: [Self; 4] = [Self::Light, Self::Dark, Self::OledDark, Self::EPaper];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::OledDark => "OLED dark",
            Self::Light => "Light",
            Self::EPaper => "E-paper",
        }
    }
}

impl Motion {
    pub const ALL: [Self; 2] = [Self::Animated, Self::Instant];

    pub fn animates(self) -> bool {
        self == Self::Animated
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Animated => "Animated",
            Self::Instant => "Reduced",
        }
    }
}

impl GlassUse {
    pub const ALL: [Self; 3] = [Self::Automatic, Self::On, Self::Off];

    pub fn name(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::On => "On",
            Self::Off => "Off",
        }
    }
}

impl CanvasTouch {
    pub const ALL: [Self; 2] = [Self::On, Self::Off];

    pub fn reaches(self) -> bool {
        self == Self::On
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::On => "On",
            Self::Off => "Off",
        }
    }
}

impl PreferenceLayer {
    pub const EMPTY: Self = Self {
        theme: None,
        motion: None,
        canvas_touch: None,
        text_scale: None,
        pointer: None,
        text_size: None,
    };

    pub fn over(self, lower: Self) -> Self {
        Self {
            theme: self.theme.or(lower.theme),
            motion: self.motion.or(lower.motion),
            canvas_touch: self.canvas_touch.or(lower.canvas_touch),
            text_scale: self.text_scale.or(lower.text_scale),
            pointer: self.pointer.or(lower.pointer),
            text_size: self.text_size.or(lower.text_size),
        }
    }

    pub fn resolve(self) -> Preferences {
        let pointer = self.pointer.unwrap_or_default();
        Preferences {
            theme: self.theme.unwrap_or_default(),
            motion: self.motion.unwrap_or_default(),
            canvas_touch: self.canvas_touch.unwrap_or_default(),
            text_scale: TextScale::resolve(self.text_size, self.text_scale, pointer),
            pointer,
        }
    }
}

impl From<Preferences> for PreferenceLayer {
    fn from(preferences: Preferences) -> Self {
        Self {
            theme: Some(preferences.theme),
            motion: Some(preferences.motion),
            canvas_touch: Some(preferences.canvas_touch),
            // Resolved already, so it is not to be scaled again.
            text_size: Some(preferences.text_scale),
            text_scale: None,
            pointer: Some(preferences.pointer),
        }
    }
}

#[cfg(test)]
mod tests;
