//! An e-paper display's handle, which a platform showing its windows on one (beui-platform-drm on
//! the PineNote, the dummy platform standing in for it) hands the app through `Setup`.

use std::rc::Rc;

use be_lib_ui_types::{Motion, PreferenceLayer, ThemeKind};

#[derive(Clone)]
pub struct Epaper {
    refresh: Rc<dyn Fn()>,
}

impl Epaper {
    /// One that `refresh` redraws in full.
    pub fn new(refresh: impl Fn() + 'static) -> Self {
        Self {
            refresh: Rc::new(refresh),
        }
    }

    /// Redraws the whole display in its slow waveform, which flashes and clears the ghosts that
    /// fast ones leave.
    pub fn refresh(&self) {
        (self.refresh)();
    }

    /// What the system prefers on one (`WindowReports::system_preferences`).
    pub fn preferences() -> PreferenceLayer {
        PreferenceLayer {
            theme: Some(ThemeKind::EPaper),
            motion: Some(Motion::Instant),
            canvas_touch: None,
            text_scale: None,
            pointer: None,
        }
    }
}
