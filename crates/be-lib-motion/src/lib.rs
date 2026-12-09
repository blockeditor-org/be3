//! Motion with no UI framework under it: the spring things settle on, and the rubber band a
//! dragged thing is pulled past its limit on. beui animates with them, and a root moving the
//! windows it floats does too.

pub mod rubber_band;
mod spring;

pub use spring::{Spring, SpringMotion};
