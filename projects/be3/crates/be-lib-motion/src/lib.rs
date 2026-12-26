//! Motion with no UI framework under it: the spring things settle on, the rubber band a dragged
//! thing is pulled past its limit on, how fast a finger moves, and how a camera zooms. beui animates with them, and a root
//! moving its cameras and the windows it floats does too.

pub mod rubber_band;
mod spring;
mod velocity;
pub mod zoom;

pub use spring::{Spring, SpringMotion};
pub use velocity::{Moment, Velocity};
