//! What a platform hands an app: input in a window, with when it happened and the scale its
//! pixels are at, file drags, what happened to a window, what the program is opened with, and a
//! headset's controllers.

use std::time::Instant;

use be_lib_ui_types::Input;
use be_lib_ui_types::files::DroppedFile;
use be_lib_ui_types::window::{WindowId, WindowReport};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FileDrag {
    Hovered,
    Cancelled,
    Dropped(DroppedFile),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// `input` in `window`, its positions and pixel scrolls in physical pixels at `scale`
    /// (physical pixels per logical pixel, as the window was when it happened), and the wheel's
    /// lines and pages as such (`ScrollDelta`).
    Input {
        window: WindowId,
        input: Input,
        /// When it happened, which drives a fling's velocity.
        at: Instant,
        scale: f32,
    },
    /// Files dragged over `window` from outside the windows, where the pointer last was in it.
    FileDrag {
        window: WindowId,
        drag: FileDrag,
    },
    Window(WindowReport),
    Opened(crate::opened::Opened),
    /// A headset's controller moved or was pulled (`controller`).
    Controller(crate::controller::Controller),
}

impl From<WindowReport> for Event {
    fn from(report: WindowReport) -> Self {
        Self::Window(report)
    }
}
