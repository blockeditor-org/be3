use crate::contract::{Active, Backend};
use crate::reactive::Draw;
use crate::reactive::NodeId;
use crate::reactive::Prop;
use crate::reactive::component;
use crate::types::Vec2;

#[component]
pub fn Drawing(draw: Prop<Draw>, #[prop(default = None)] size: Prop<Option<Vec2>>) -> NodeId {
    Active::drawing(DrawingProps { draw, size })
}

/// What a core is handed to build a [`Drawing`].
pub(crate) struct DrawingProps {
    pub(crate) draw: Prop<Draw>,
    pub(crate) size: Prop<Option<Vec2>>,
}
