use std::rc::Rc;

pub use be_lib_ui_types::effect::{EffectPane, EffectSlab};

use crate::layout::Sides;

/// What a frame is in an effect its window's host draws under it (`Frame`'s `effect`). beui knows
/// nothing of any effect but its name.
#[derive(Clone, PartialEq, Debug)]
pub struct Effect {
    pub name: &'static str,
    pub part: EffectPart,
}

#[derive(Clone, PartialEq, Debug)]
pub enum EffectPart {
    /// A pane the host draws.
    Pane {
        /// What the effect's renderer goes by.
        params: Rc<[u8]>,
        /// How far past the frame's own edges the pane goes, to be one with the pane it meets
        /// there.
        reach: Sides,
        /// How far in from each of the frame's edges the host draws it, if that is all it draws of
        /// it: what the frame's window drew further in stays.
        rim: Option<Sides>,
    },
    /// What shows between the panes the frame holds: what is behind them all, where its fill shows
    /// without the effect.
    Gap,
}
