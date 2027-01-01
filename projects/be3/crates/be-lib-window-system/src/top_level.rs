//! A platform that opens top-level windows as its app asks for them (several activities on
//! Android, the dummy platform when told to): handed to the app through `Setup`.

use be_lib_ui_types::window::{HostPlacement, WindowPlacement};

/// Says that the platform opens a top-level window beside the main one for each window the app
/// opens at `placement()`: one the system lists, names, puts beside another and lets the person
/// close, as the main one. One placed anywhere else is an overlay in the window it was opened in.
#[derive(Clone, Copy, Debug)]
pub struct TopLevels;

impl TopLevels {
    /// The place a top-level window opens at, wherever the system puts it.
    pub fn placement() -> WindowPlacement {
        WindowPlacement::Host(HostPlacement("top level".to_owned()))
    }
}
