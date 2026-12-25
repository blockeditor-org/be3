pub use be_lib_ui_types::glass::{GlassLook, GlassPane, GlassStain};

use crate::layout::Sides;

/// What a frame is as a piece of glass, in a window whose host draws glass (`Frame`'s `glass`).
/// One whose look has a plate shows the frame's fill for it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Glass {
    pub look: GlassLook,
    /// How far past the frame's own edges the piece goes, to be one with the piece it meets there:
    /// two pieces that only touch each have an edge of their own.
    pub reach: Sides,
}

impl From<GlassLook> for Glass {
    fn from(look: GlassLook) -> Self {
        Self {
            look,
            reach: Sides::ZERO,
        }
    }
}
