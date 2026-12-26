//! A window system with no screen (projects/be3/plans/beui_platforms_stand_alone.md): a
//! `Dummy` platform runs an `App` on one offscreen window, paced as a display would, and its
//! `Simulation` is the window's `PlatformHandle`, with a clipboard and a share sheet a test reads.

mod platform;
mod simulation;

pub use platform::{Dummy, side_by_side};
pub use simulation::Simulation;

#[cfg(test)]
mod tests;
