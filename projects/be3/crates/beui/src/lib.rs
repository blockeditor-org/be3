extern crate self as beui;

pub use beui_documents::*;

pub use be_lib_datetime as datetime;
pub use beui_components_unstyled as unstyled;
pub use beui_components_unstyled::clock;

pub use beui_dock as dock;
pub use beui_dock_host as dock_host;
pub use beui_keyboard as keyboard;

pub mod canvas;

/// What an app builds its views from.
#[allow(hidden_glob_reexports)]
pub mod styled {
    pub use beui_components_styled::*;

    // Hides the shades of a control's states, which only beui's own crates draw, and the places
    // that decide how a button looks, which only what holds controls says.
    mod place {}
    mod state_shade {}
}

#[cfg(beui_html)]
mod html_paintings;
