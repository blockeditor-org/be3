extern crate self as beui;

pub use beui_documents::*;

pub use be_lib_datetime as datetime;
pub use beui_components_styled as styled;
pub use beui_components_unstyled as unstyled;
/// unstyled's layer policy, at the root where every program names it (`beui::LayerPolicy`).
pub use beui_components_unstyled::LayerPolicy;

pub use beui_dock as dock;
pub use beui_dock_host as dock_host;
pub use beui_keyboard as keyboard;

#[cfg(beui_html)]
mod html_paintings;
