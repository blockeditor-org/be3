pub use beui::*;

pub mod native;

#[cfg(all(feature = "web", target_arch = "wasm32"))]
mod web;

mod keyboard_host;

#[cfg(test)]
#[allow(hidden_glob_reexports)]
use beui_core::{
    base, context, draw, drawing, filter, input, node, painter, screen_simulation, sight,
};
#[cfg(test)]
use beui_devtools::flash;
#[cfg(test)]
use beui_inspector::{self as inspector, mouse_simulation};

#[cfg(test)]
mod tests;
