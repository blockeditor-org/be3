use crate::layer_policy::LayerPolicy;
use crate::layer_stack::Overlay;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Placement;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Edge {
    Top,
    TopStart,
    TopEnd,
    #[default]
    Bottom,
    BottomStart,
    BottomEnd,
}

#[component]
pub fn Floating(
    anchor: Prop<OverlayAnchor>,
    #[prop(default = Edge::Bottom)] edge: Prop<Edge>,
    #[prop(default = true)] open: Prop<bool>,
    #[prop(default = true)] interactive: Prop<bool>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    let placement = edge.map(|edge| match edge {
        Edge::Top => Placement::InsideTop,
        Edge::TopStart => Placement::InsideTopStart,
        Edge::TopEnd => Placement::InsideTopEnd,
        Edge::Bottom => Placement::InsideBottom,
        Edge::BottomStart => Placement::InsideBottomStart,
        Edge::BottomEnd => Placement::InsideBottomEnd,
    });

    view! {
        <Overlay
            anchor
            placement={placement}
            policy={move || match interactive.get() {
                true => LayerPolicy::Pass,
                false => LayerPolicy::Inert,
            }}
            contains_focus=false
            open={open}
            content={move || content.call()}
        />
    }
}
