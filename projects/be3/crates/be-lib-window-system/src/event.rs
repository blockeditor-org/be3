//! What a platform hands an app: input in a window, file drags, the time an event happened and
//! what happened to a window.

use std::time::Instant;

use be_lib_ui_types::Input;
use be_lib_ui_types::files::DroppedFile;
use be_lib_ui_types::window::{WindowId, WindowReport};

/// The units an event's input is in. Logical input is converted with the scale
/// the frame lays out at, so no platform reads its scale at event time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Units {
    Physical,
    Logical,
    Points,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FileDrag {
    Hovered,
    Cancelled,
    Dropped(DroppedFile),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Input {
        units: Units,
        window: WindowId,
        input: Input,
    },
    FileDrag(FileDrag),
    /// Pushed just after the event it stamps: when it happened.
    Time(Instant),
    Window(WindowReport),
}

/// Input in the main window, in physical pixels.
impl From<Input> for Event {
    fn from(input: Input) -> Self {
        Self::Input {
            units: Units::Physical,
            window: WindowId::MAIN,
            input,
        }
    }
}

impl From<FileDrag> for Event {
    fn from(drag: FileDrag) -> Self {
        Self::FileDrag(drag)
    }
}

impl From<WindowReport> for Event {
    fn from(report: WindowReport) -> Self {
        Self::Window(report)
    }
}
