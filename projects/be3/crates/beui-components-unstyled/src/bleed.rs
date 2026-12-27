use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::{InsetSides, Sides};

/// What reaches out over the insets it is offered, to the edges they were cut from: a canvas that
/// draws on beneath the bars over it. Around it, a frame that takes none is the part they leave
/// clear. `on_insets` hears how far it reaches on each side.
#[component]
pub fn Bleed(on_insets: Callback<Sides>, children: Child) -> NodeId {
    view! {
        <Frame takes_insets={InsetSides::ALL} on_insets>{children}</Frame>
    }
}
