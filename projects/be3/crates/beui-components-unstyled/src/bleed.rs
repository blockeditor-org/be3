use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::InsetSides;

/// What reaches out over the insets it is offered, to the edges they were cut from: a canvas that
/// draws on beneath the bars over it. Around it, a frame that takes none is the part they leave clear.
#[component]
pub fn Bleed(children: Child) -> NodeId {
    view! {
        <Frame takes_insets={InsetSides::ALL}>{children}</Frame>
    }
}
